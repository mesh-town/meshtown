//! One UDP gateway connection per source socket.
//!
//! Every datagram flow of an application socket (`src`) used to get its own gateway connection and its own
//! `conn_id`, so the exit side opened one UDP socket per destination and a peer saw a different source port
//! for each. A hub owns one gateway connection for all the flows of one `src`: frames of every destination go
//! out with the hub's `conn_id`, and a reply is handed to the flow whose destination it came from.
//! A reply from an address the application never wrote to is dropped.

use crate::{
    ProxyHandler, SocketQueue, open_gateway_stream,
    udpgw::{UdpGwClient, UdpGwResponse},
};
use ipstack::IpStackUdpStream;
use socks5_impl::{Address, UserKey};
use std::{collections::HashMap, future::Future, net::SocketAddr, sync::Arc};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    sync::{
        Mutex,
        mpsc::{self, Receiver, Sender, WeakSender},
    },
};

const CHANNEL_CAPACITY: usize = 64;

enum Msg {
    /// A flow towards `dst` started; replies from `dst` go to `reply`.
    Open {
        dst: SocketAddr,
        reply: Sender<Vec<u8>>,
    },
    Data {
        dst: SocketAddr,
        data: Vec<u8>,
    },
}

type HubKey = (SocketAddr, Option<UserKey>);

/// The live hubs, owned by the accept loop.
#[derive(Default)]
pub(crate) struct UdpGwHubs {
    hubs: HashMap<HubKey, WeakSender<Msg>>,
}

struct HubEnv {
    src: SocketAddr,
    client: Arc<UdpGwClient>,
    proxy_handler: Arc<Mutex<dyn ProxyHandler>>,
    socket_queue: Option<Arc<SocketQueue>>,
    ipv6_enabled: bool,
}

impl UdpGwHubs {
    /// The future of one UDP flow; the hub of its source socket is started if there is none alive.
    pub(crate) fn flow(
        &mut self,
        udp: IpStackUdpStream,
        key: Option<UserKey>,
        client: Arc<UdpGwClient>,
        proxy_handler: Arc<Mutex<dyn ProxyHandler>>,
        socket_queue: Option<Arc<SocketQueue>>,
        ipv6_enabled: bool,
    ) -> impl Future<Output = ()> + Send + 'static {
        let src = udp.local_addr();
        let hub_key = (src, key);
        let alive = self.hubs.get(&hub_key).and_then(WeakSender::upgrade);
        let to_hub = alive.unwrap_or_else(|| {
            self.hubs.retain(|_, weak| weak.strong_count() > 0);
            let (tx, rx) = mpsc::channel(CHANNEL_CAPACITY);
            let env = HubEnv {
                src,
                client,
                proxy_handler,
                socket_queue,
                ipv6_enabled,
            };
            // The node's task-label rule is for its own layers; this crate is a copy of an upstream one.
            #[allow(clippy::disallowed_methods)]
            tokio::spawn(run_hub(env, rx));
            self.hubs.insert(hub_key, tx.downgrade());
            tx
        });
        run_flow(udp, to_hub)
    }
}

async fn run_flow(mut udp: IpStackUdpStream, to_hub: Sender<Msg>) {
    let started = std::time::Instant::now();
    let dst = udp.peer_addr();
    let why = flow_loop(&mut udp, &to_hub, dst).await;
    log::debug!(
        "[UdpGw] flow to {dst} of {} ended: {why}, age {} ms",
        udp.local_addr(),
        started.elapsed().as_millis()
    );
}

async fn flow_loop(udp: &mut IpStackUdpStream, to_hub: &Sender<Msg>, dst: SocketAddr) -> &'static str {
    let (reply, mut replies) = mpsc::channel::<Vec<u8>>(CHANNEL_CAPACITY);
    if to_hub.send(Msg::Open { dst, reply }).await.is_err() {
        return "hub closed at open";
    }
    let mut buf = vec![0u8; 65536];
    loop {
        tokio::select! {
            read = udp.read(&mut buf) => match read {
                Ok(n) if n > 0 => {
                    if to_hub.send(Msg::Data { dst, data: buf[..n].to_vec() }).await.is_err() {
                        return "hub closed at data";
                    }
                }
                Ok(_) => return "input ended (read 0 bytes)",
                Err(_) => return "input read error",
            },
            reply = replies.recv() => match reply {
                Some(data) if udp.write_all(&data).await.is_ok() => {}
                Some(_) => return "write to device failed",
                None => return "reply channel closed",
            },
        }
    }
}

async fn run_hub(env: HubEnv, mut from_flows: Receiver<Msg>) {
    let src = env.src;
    let udp_mtu = env.client.get_udp_mtu();
    let udp_timeout = env.client.get_udp_timeout();
    let mut stream = match open_gateway_stream(&env.client, env.proxy_handler, &env.socket_queue).await {
        Ok(stream) => stream,
        Err(e) => return log::info!("[UdpGw] hub for {src}: {e}"),
    };
    let (Some(mut reader), Some(mut writer)) = (stream.get_reader(), stream.get_writer()) else {
        return log::info!("[UdpGw] hub for {src}: get reader/writer failed");
    };
    let (sn, local) = (stream.serial_number(), stream.local_addr());
    log::info!("[UdpGw] Beginning stream {sn} {local} for {src}");

    let born = std::time::Instant::now();
    let mut flows: HashMap<SocketAddr, Sender<Vec<u8>>> = HashMap::new();
    let mut recv_acc: Vec<u8> = Vec::with_capacity(4096);
    let mut reusable = false;
    loop {
        tokio::select! {
            msg = from_flows.recv() => match msg {
                None => {
                    let live = flows.values().filter(|f| !f.is_closed()).count();
                    log::info!(
                        "[UdpGw] Ending stream {sn} {local} for {src}, live flows {live}, hub age {} ms",
                        born.elapsed().as_millis()
                    );
                    reusable = true;
                    break;
                }
                Some(Msg::Open { dst, reply }) => {
                    flows.insert(dst, reply);
                }
                Some(Msg::Data { dst, data }) => {
                    let len = data.len();
                    if crate::traffic_status::traffic_status_update(len, 0).is_err() {
                        break;
                    }
                    if let Err(e) = UdpGwClient::send_udpgw_packet(env.ipv6_enabled, &data, &Address::from(dst), sn, &mut writer).await {
                        log::info!("[UdpGw] Ending stream {sn} {local} for {src} with send_udpgw_packet {e}");
                        break;
                    }
                    log::debug!("[UdpGw] stream {sn} {local} -> {dst} send len {len}");
                    stream.update_activity();
                }
            },
            ret = UdpGwClient::recv_udpgw_packet_csafe(udp_mtu, udp_timeout, &mut reader, &mut recv_acc) => {
                match ret {
                    Err(e) => {
                        log::warn!("[UdpGw] Ending stream {sn} {local} for {src} with recv_udpgw_packet {e}");
                        break;
                    }
                    Ok((len, response)) => {
                        if crate::traffic_status::traffic_status_update(0, len).is_err() {
                            break;
                        }
                        if !on_response(response, &mut flows, sn, src) {
                            break;
                        }
                    }
                }
                stream.update_activity();
            }
        }
    }
    drop(flows);
    if reusable && recv_acc.is_empty() {
        env.client.store_server_connection_full(stream, reader, writer).await;
    } else {
        stream.close();
    }
}

/// Handles one frame from the gateway; `false` ends the hub.
fn on_response(response: UdpGwResponse, flows: &mut HashMap<SocketAddr, Sender<Vec<u8>>>, sn: u16, src: SocketAddr) -> bool {
    match response {
        UdpGwResponse::KeepAlive => {
            log::error!("[UdpGw] Ending stream {sn} for {src} with recv keepalive");
            false
        }
        UdpGwResponse::TcpClose => {
            log::error!("[UdpGw] Ending stream {sn} for {src} with tcp closed");
            false
        }
        UdpGwResponse::Error => {
            log::info!("[UdpGw] stream {sn} for {src} recv udp error");
            true
        }
        UdpGwResponse::Data(packet) => {
            if packet.header.conn_id != sn {
                log::debug!(
                    "[UdpGw] stream {sn} for {src} ignoring late packet for retired conn_id {}",
                    packet.header.conn_id
                );
                return true;
            }
            deliver(packet.address, packet.data, flows, src);
            true
        }
    }
}

/// Hands a reply to the flow that wrote to its sender; any other sender's reply is dropped.
fn deliver(from: Option<Address>, data: Vec<u8>, flows: &mut HashMap<SocketAddr, Sender<Vec<u8>>>, src: SocketAddr) {
    let Some(Address::SocketAddress(from)) = from else {
        return log::debug!("[UdpGw] dropping reply for {src} without a socket address: {from:?}");
    };
    let Some(flow) = flows.get(&from) else {
        return log::debug!("[UdpGw] dropping reply for {src} from {from}: no flow wrote to it");
    };
    match flow.try_send(data) {
        Err(mpsc::error::TrySendError::Closed(_)) => {
            flows.remove(&from);
        }
        Err(mpsc::error::TrySendError::Full(_)) => log::debug!("[UdpGw] reply for {src} from {from} dropped: flow is full"),
        Ok(()) => {}
    }
}

#[cfg(test)]
#[path = "udpgw_hub_tests.rs"]
mod tests;
