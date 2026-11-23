use crate::error::Result;
use hashlink::{LruCache, linked_hash_map::RawEntryMut};
use std::{
    collections::HashMap,
    convert::TryInto,
    hash::{BuildHasher, Hasher},
    net::{IpAddr, Ipv4Addr, Ipv6Addr},
    sync::{Arc, Mutex as StdMutex},
    time::{Duration, Instant},
};
use tokio::sync::Mutex;
use tproxy_config::IpCidr;

// mesh town: 300 s instead of 60. Applications keep a virtual address longer than the 5 s TTL of the answer, and while
// the tunnel is off nobody touches the entries, so a short life would drop them before the application asks again.
const MAPPING_TIMEOUT: u64 = 300; // Mapping timeout in seconds

struct NameCacheEntry {
    name: String,
    expiry: Instant,
}

/// A virtual DNS server which allocates IP addresses to clients.
/// The IP addresses are in the range of private IP addresses.
/// The DNS server is implemented as a LRU cache.
pub struct VirtualDns {
    trailing_dot: bool,
    lru_cache: LruCache<IpAddr, NameCacheEntry>,
    name_to_ip: HashMap<String, IpAddr>,
    network_addr: IpAddr,
    broadcast_addr: IpAddr,
    next_addr: IpAddr,
}

// mesh town: the table of one pool lives as long as the process, so a restart of the tunnel hands out the same
// addresses for the same names (an application may keep an address from before the restart).
static SHARED: StdMutex<Option<(IpAddr, IpAddr, Arc<Mutex<VirtualDns>>)>> = StdMutex::new(None);

/// The table of this process for `pool`: made by the first call, the same one for every later call with that pool;
/// another pool makes a new table.
pub fn shared(pool: IpCidr) -> Arc<Mutex<VirtualDns>> {
    let (first, last) = (pool.first_address(), pool.last_address());
    let mut held = SHARED.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((f, l, table)) = held.as_ref()
        && (*f, *l) == (first, last)
    {
        return table.clone();
    }
    let table = Arc::new(Mutex::new(VirtualDns::new(pool)));
    *held = Some((first, last, table.clone()));
    table
}

fn to_number(addr: IpAddr) -> u128 {
    match addr {
        IpAddr::V4(ip) => u32::from(ip) as u128,
        IpAddr::V6(ip) => u128::from(ip),
    }
}

fn from_number(like: IpAddr, n: u128) -> IpAddr {
    match like {
        IpAddr::V4(_) => IpAddr::V4(Ipv4Addr::from(n as u32)),
        IpAddr::V6(_) => IpAddr::V6(Ipv6Addr::from(n)),
    }
}

/// The address `offset` places after the first one of the pool, taken modulo the addresses between the network
/// address and the broadcast one (neither is handed out first).
fn start_in(pool: &IpCidr, offset: u128) -> IpAddr {
    let (first, last) = (pool.first_address(), pool.last_address());
    let inside = to_number(last).saturating_sub(to_number(first)).saturating_sub(1);
    if inside == 0 {
        return first;
    }
    from_number(first, to_number(first) + 1 + offset % inside)
}

fn random_offset() -> u128 {
    // The standard library seeds every `RandomState` from the system: no new dependency for a random number.
    std::collections::hash_map::RandomState::new().build_hasher().finish() as u128
}

impl VirtualDns {
    pub fn new(ip_pool: IpCidr) -> Self {
        // mesh town: a random start inside the pool, so after a restart of the process the addresses of
        // before almost surely do not meet other names.
        Self::starting_at(ip_pool, random_offset())
    }

    /// The table that hands out addresses from the `offset`-th inside the pool.
    fn starting_at(ip_pool: IpCidr, offset: u128) -> Self {
        Self {
            trailing_dot: false,
            next_addr: start_in(&ip_pool, offset),
            name_to_ip: HashMap::default(),
            network_addr: ip_pool.first_address(),
            broadcast_addr: ip_pool.last_address(),
            lru_cache: LruCache::new_unbounded(),
        }
    }

    /// Returns the DNS response to send back to the client.
    pub fn generate_query(&mut self, data: &[u8]) -> Result<(Vec<u8>, String, IpAddr)> {
        use crate::dns;
        let message = dns::parse_data_to_dns_message(data, false)?;
        let qname = dns::extract_domain_from_dns_message(&message)?;
        let ip = self.find_or_allocate_ip(qname.clone())?;
        let message = dns::build_dns_response(message, &qname, ip, 5)?;
        Ok((message.to_vec()?, qname, ip))
    }

    fn increment_ip(addr: IpAddr) -> Result<IpAddr> {
        let mut ip_bytes = match addr as IpAddr {
            IpAddr::V4(ip) => Vec::<u8>::from(ip.octets()),
            IpAddr::V6(ip) => Vec::<u8>::from(ip.octets()),
        };

        // Traverse bytes from right to left and stop when we can add one.
        for j in 0..ip_bytes.len() {
            let i = ip_bytes.len() - 1 - j;
            if ip_bytes[i] != 255 {
                // We can add 1 without carry and are done.
                ip_bytes[i] += 1;
                break;
            } else {
                // Zero this byte and carry over to the next one.
                ip_bytes[i] = 0;
            }
        }
        let addr = if addr.is_ipv4() {
            let bytes: [u8; 4] = ip_bytes.as_slice().try_into()?;
            IpAddr::V4(Ipv4Addr::from(bytes))
        } else {
            let bytes: [u8; 16] = ip_bytes.as_slice().try_into()?;
            IpAddr::V6(Ipv6Addr::from(bytes))
        };
        Ok(addr)
    }

    // This is to be called whenever we receive or send a packet on the socket
    // which connects the tun interface to the client, so existing IP address to name
    // mappings to not expire as long as the connection is active.
    pub fn touch_ip(&mut self, addr: &IpAddr) {
        _ = self.lru_cache.get_mut(addr).map(|entry| {
            entry.expiry = Instant::now() + Duration::from_secs(MAPPING_TIMEOUT);
        });
    }

    pub fn resolve_ip(&mut self, addr: &IpAddr) -> Option<&String> {
        self.lru_cache.get(addr).map(|entry| &entry.name)
    }

    fn find_or_allocate_ip(&mut self, name: String) -> Result<IpAddr> {
        // This function is a search and creation function.
        // Thus, it is sufficient to canonicalize the name here.
        let insert_name = if name.ends_with('.') && !self.trailing_dot {
            String::from(name.trim_end_matches('.'))
        } else {
            name
        };

        let now = Instant::now();

        // Iterate through all entries of the LRU cache and remove those that have expired.
        loop {
            let (ip, entry) = match self.lru_cache.iter().next() {
                None => break,
                Some((ip, entry)) => (ip, entry),
            };

            // The entry has expired.
            if now > entry.expiry {
                let name = entry.name.clone();
                self.lru_cache.remove(&ip.clone());
                self.name_to_ip.remove(&name);
                continue; // There might be another expired entry after this one.
            }

            break; // The entry has not expired and all following entries are newer.
        }

        // Return the IP if it is stored inside our LRU cache.
        if let Some(ip) = self.name_to_ip.get(&insert_name) {
            let ip = *ip;
            self.touch_ip(&ip);
            return Ok(ip);
        }

        // Otherwise, store name and IP pair inside the LRU cache.
        let started_at = self.next_addr;

        loop {
            if let RawEntryMut::Vacant(vacant) = self.lru_cache.raw_entry_mut().from_key(&self.next_addr) {
                let expiry = Instant::now() + Duration::from_secs(MAPPING_TIMEOUT);
                let name0 = insert_name.clone();
                vacant.insert(self.next_addr, NameCacheEntry { name: insert_name, expiry });
                self.name_to_ip.insert(name0, self.next_addr);
                return Ok(self.next_addr);
            }
            self.next_addr = Self::increment_ip(self.next_addr)?;
            if self.next_addr == self.broadcast_addr {
                // Wrap around. mesh town: past the network address, which is never handed out.
                self.next_addr = Self::increment_ip(self.network_addr)?;
            }
            if self.next_addr == started_at {
                return Err("Virtual IP space for DNS exhausted".into());
            }
        }
    }
}

#[cfg(test)]
#[path = "virtual_dns_tests.rs"]
mod tests;
