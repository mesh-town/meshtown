use super::*;

const OWN: &str = r"C:\Program Files\Mesh Town\meshtown.exe";
const TUN: Ipv4Addr = Ipv4Addr::new(10, 0, 0, 33);

fn hold(apps: &[&str], paths: &[&str]) -> Hold {
    let owned = |items: &[&str]| items.iter().map(|s| s.to_string()).collect();
    Hold {
        apps: owned(apps),
        paths: owned(paths),
    }
}

fn permits(rules: &[Rule]) -> Vec<&Rule> {
    rules.iter().filter(|r| r.permit).collect()
}

fn blocks(rules: &[Rule]) -> Vec<&Rule> {
    rules.iter().filter(|r| !r.permit).collect()
}

fn has_permit(rules: &[Rule], conds: &[Cond]) -> bool {
    permits(rules).iter().any(|r| r.conds == conds)
}

#[test]
fn all_apps_blocks_all_but_permits() {
    let rules = rules(&hold(&[], &[]), OWN, TUN);
    let blocked = blocks(&rules);
    assert_eq!(blocked.len(), 1);
    assert!(blocked[0].conds.is_empty());
    assert!(has_permit(&rules, &[Cond::App(OWN.to_string())]));
    let dhcp = [Cond::Udp, Cond::LocalPort(68), Cond::RemotePort(67)];
    assert!(has_permit(&rules, &dhcp));
    assert!(has_permit(&rules, &[Cond::RemotePort(53)]));
    assert!(has_permit(&rules, &[Cond::Local(TUN)]));
    let loopback = Cond::Remote(IpAddr::V4(Ipv4Addr::new(127, 0, 0, 0)), 8);
    assert!(has_permit(&rules, &[loopback]));
    let lan = Cond::Remote(IpAddr::V4(Ipv4Addr::new(192, 168, 0, 0)), 16);
    assert!(has_permit(&rules, &[lan]));
    let link_local = Cond::Remote(IpAddr::V6(Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 0)), 10);
    assert!(has_permit(&rules, &[link_local]));
}

#[test]
fn selected_blocks_only_paths() {
    let record = hold(&[r"c:\a\one.exe", "name.exe"], &[r"C:\B\Two.exe"]);
    let rules = rules(&record, OWN, TUN);
    let want = [r"c:\a\one.exe", r"c:\b\two.exe"];
    let blocked: Vec<Vec<Cond>> = blocks(&rules).iter().map(|r| r.conds.clone()).collect();
    let apps: Vec<Vec<Cond>> = want
        .iter()
        .map(|p| vec![Cond::App(p.to_string())])
        .collect();
    assert_eq!(blocked, apps);
    assert!(!has_permit(&rules, &[Cond::RemotePort(53)]));
    let dhcp = [Cond::Udp, Cond::LocalPort(68), Cond::RemotePort(67)];
    assert!(!has_permit(&rules, &dhcp));
}

#[test]
fn own_exe_never_blocked() {
    let own_upper = OWN.to_uppercase();
    let record = hold(&[OWN, "meshtown.exe"], &[&own_upper]);
    let rules = rules(&record, OWN, TUN);
    assert!(blocks(&rules).is_empty());
}

#[test]
fn permits_outrank_blocks() {
    for record in [hold(&[], &[]), hold(&[r"c:\a\one.exe"], &[r"c:\b\two.exe"])] {
        let rules = rules(&record, OWN, TUN);
        let lowest = permits(&rules).iter().map(|r| r.weight).min().unwrap();
        let highest = blocks(&rules).iter().map(|r| r.weight).max().unwrap();
        assert!(lowest > highest, "{lowest} <= {highest}");
    }
}
