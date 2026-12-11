use super::demo_ifaces;

#[test]
fn demo_ifaces_are_made_up() {
    let ifaces = demo_ifaces();
    let names: Vec<&str> = ifaces.iter().map(|i| i.0.as_str()).collect();
    assert_eq!(names, ["eth0", "wlan0"]);
    for (name, ip, _, _) in &ifaces {
        let o = ip.octets();
        let made_up = o[..3] == [192, 168, 1] || o[..3] == [10, 20, 30];
        assert!(made_up, "{name} {ip}");
    }
}
