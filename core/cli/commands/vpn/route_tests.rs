use super::*;

fn out(text: &str) -> Result<String, String> {
    Ok(text.to_string())
}

/// A `/sys` folder with the devices `eth0` (type 1), `wg0` (type 65534) and `tap0` (type 1 with `tun_flags`).
struct Sys(std::path::PathBuf);

impl Sys {
    fn new() -> Sys {
        let root = std::env::temp_dir().join(format!(
            "route-sys-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = std::fs::remove_dir_all(&root);
        let sys = Sys(root);
        sys.device("eth0", "1\n", false);
        sys.device("wg0", "65534\n", false);
        sys.device("tap0", "1\n", true);
        sys.device("lo", "772\n", false);
        std::fs::create_dir_all(sys.0.join("class/eth0")).unwrap();
        std::fs::write(sys.0.join("class/eth0/type"), "1\n").unwrap();
        sys
    }

    fn device(&self, name: &str, kind: &str, flags: bool) {
        let folder = self.0.join("class/net").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("type"), kind).unwrap();
        if flags {
            std::fs::write(folder.join("tun_flags"), "0x1002\n").unwrap();
        }
    }

    fn outside(&self, text: &str) -> bool {
        stays_outside(out(text), &self.0)
    }
}

impl Drop for Sys {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn default_route_refused() {
    let sys = Sys::new();
    assert!(!sys.outside("default via 192.168.1.1 dev eth0 src 192.168.1.5\n"));
    assert!(!sys.outside("0.0.0.0/0 via 10.0.0.1 dev eth0\n"));
}

#[test]
fn half_route_refused() {
    let sys = Sys::new();
    assert!(!sys.outside("0.0.0.0/1 dev eth0\n"));
    assert!(!sys.outside("128.0.0.0/1 dev eth0\n"));
}

#[test]
fn lan_route_allowed() {
    let sys = Sys::new();
    assert!(sys.outside("192.168.1.0/24 dev eth0 proto kernel scope link src 192.168.1.5\n"));
    assert!(sys.outside("10.1.2.3 via 10.0.0.1 dev eth0\n"));
}

#[test]
fn local_address_refused() {
    let sys = Sys::new();
    assert!(!sys.outside("local 127.0.0.1 dev lo src 127.0.0.1\n"));
    assert!(!sys.outside("local 192.168.1.5 dev eth0 src 192.168.1.5\n"));
}

#[test]
fn tunnel_device_refused() {
    let sys = Sys::new();
    assert!(!sys.outside("10.8.0.0/24 dev wg0 proto kernel scope link\n"));
}

#[test]
fn tap_device_refused() {
    let sys = Sys::new();
    assert!(!sys.outside("10.9.0.0/24 dev tap0 proto kernel scope link\n"));
}

#[test]
fn route_without_device_refused() {
    let sys = Sys::new();
    assert!(!sys.outside("192.168.1.0/24 proto kernel\n"));
    assert!(!sys.outside("192.168.1.0/24 dev\n"));
    assert!(!sys.outside("192.168.1.0/24 dev nothing0\n"));
    assert!(!sys.outside("192.168.1.0/24 dev ../eth0\n"));
    assert!(!sys.outside("192.168.1.0/24 dev eth0/../eth0\n"));
}

#[test]
fn ip_failure_refused() {
    let sys = Sys::new();
    let failure = Err("RTNETLINK answers: Network is unreachable".to_string());
    assert!(!stays_outside(failure, &sys.0));
}

#[test]
fn empty_output_refused() {
    let sys = Sys::new();
    assert!(!sys.outside(""));
    assert!(!sys.outside("\n"));
    assert!(!sys.outside("unreachable 10.0.0.1\n"));
}

#[test]
fn mapped_and_zoned_address_cleaned() {
    assert_eq!(
        clean_address("::ffff:192.168.1.7"),
        Some("192.168.1.7".parse().unwrap())
    );
    assert_eq!(
        clean_address("fe80::1%eth0"),
        Some("fe80::1".parse().unwrap())
    );
    assert_eq!(clean_address("not an address"), None);
}

#[test]
fn ipv6_default_refused() {
    let sys = Sys::new();
    assert!(!sys.outside("::/0 via fe80::1 dev eth0\n"));
    assert!(!sys.outside("::/1 dev eth0\n"));
    assert!(!sys.outside("8000::/1 dev eth0\n"));
    assert!(sys.outside("fd00::/64 dev eth0\n"));
}

#[test]
fn route_asks_ip_with_the_client() {
    let client: IpAddr = "192.168.1.9".parse().unwrap();
    let mut seen = Vec::new();
    let sys = Sys::new();
    let outside = route_is_outside(client, &sys.0, |args| {
        seen = args.to_vec();
        Ok("192.168.1.0/24 dev eth0\n".to_string())
    });
    assert!(outside);
    assert_eq!(seen, ["route", "get", "fibmatch", "192.168.1.9"]);
}
