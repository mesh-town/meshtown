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

#[test]
fn block_rules_cover_both_families() {
    for record in [hold(&[], &[]), hold(&[r"c:\a\one.exe"], &[])] {
        for rule in rules(&record, OWN, TUN) {
            let want = match rule.conds.as_slice() {
                [Cond::Local(_)] | [Cond::Remote(IpAddr::V4(_), _)] => (true, false),
                [Cond::Remote(IpAddr::V6(_), _)] => (false, true),
                _ => (true, true),
            };
            assert_eq!(rule.families(), want, "{rule:?}");
        }
    }
}

#[test]
fn permits_are_exactly_the_plan() {
    let v4 = |a, b, c, d, len| Cond::Remote(IpAddr::V4(Ipv4Addr::new(a, b, c, d)), len);
    let v6 = |first, len| Cond::Remote(IpAddr::V6(Ipv6Addr::new(first, 0, 0, 0, 0, 0, 0, 0)), len);
    let mut want = vec![
        v4(127, 0, 0, 0, 8),
        v4(10, 0, 0, 0, 8),
        v4(172, 16, 0, 0, 12),
        v4(192, 168, 0, 0, 16),
        v4(169, 254, 0, 0, 16),
        v4(224, 0, 0, 0, 4),
        v4(255, 255, 255, 255, 32),
        Cond::Remote(IpAddr::V6(Ipv6Addr::LOCALHOST), 128),
        v6(0xfe80, 10),
        v6(0xfc00, 7),
        v6(0xff00, 8),
        Cond::Local(TUN),
    ]
    .into_iter()
    .map(|c| vec![c])
    .collect::<Vec<_>>();
    let exact = |rules: &[Rule], want: &[Vec<Cond>]| {
        let got: Vec<&Vec<Cond>> = permits(rules).iter().map(|r| &r.conds).collect();
        assert_eq!(got.len(), want.len(), "{got:?}");
        assert!(want.iter().all(|w| got.contains(&w)), "{got:?}");
    };
    exact(&rules(&hold(&[r"c:\a\one.exe"], &[]), OWN, TUN), &want);
    want.push(vec![Cond::App(OWN.to_string())]);
    want.push(vec![Cond::Udp, Cond::LocalPort(68), Cond::RemotePort(67)]);
    want.push(vec![Cond::RemotePort(53)]);
    exact(&rules(&hold(&[], &[]), OWN, TUN), &want);
}

#[test]
fn chosen_paths_skips_network_and_device_paths() {
    let far = [r"\\srv\s\a.exe", r"\\.\pipe\x"];
    let local = r"c:\a\one.exe";
    let record = hold(&[far[0], far[1], local], &far);
    let rules = rules(&record, OWN, TUN);
    let blocked: Vec<Vec<Cond>> = blocks(&rules).iter().map(|r| r.conds.clone()).collect();
    assert_eq!(blocked, vec![vec![Cond::App(local.to_string())]]);
}
