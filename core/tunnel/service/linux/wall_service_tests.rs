use super::*;

#[test]
fn service_cgroup_gives_rule() {
    let rule = service_rule("0::/system.slice/meshtown-tunnel.service\n");
    assert_eq!(
        rule.as_deref(),
        Some("socket cgroupv2 level 2 \"system.slice/meshtown-tunnel.service\" accept")
    );
}

#[test]
fn nested_slice_counts_levels() {
    let rule = service_rule("0::/a.slice/b.slice/meshtown-tunnel.service\n");
    assert_eq!(
        rule.as_deref(),
        Some("socket cgroupv2 level 3 \"a.slice/b.slice/meshtown-tunnel.service\" accept")
    );
}

#[test]
fn other_cgroup_gives_none() {
    assert_eq!(
        service_rule("0::/user.slice/user-1000.slice/session-2.scope\n"),
        None
    );
}

#[test]
fn cgroup_v1_lines_give_none() {
    assert_eq!(
        service_rule("1:name=systemd:/system.slice/meshtown-tunnel.service\n"),
        None
    );
    assert_eq!(service_rule("0::/\n"), None);
}

#[test]
fn v2_line_is_found_among_v1_lines() {
    let text = "12:cpu:/\n1:name=systemd:/x\n0::/system.slice/meshtown-tunnel.service\n";
    assert_eq!(
        service_rule(text).as_deref(),
        Some("socket cgroupv2 level 2 \"system.slice/meshtown-tunnel.service\" accept")
    );
}

#[test]
fn first_choice_is_stored() {
    let m = Mutex::new(None);
    let r = current(&m);
    assert_eq!(r, ROOT_RULE);
    assert_eq!(m.lock().unwrap().as_deref(), Some(ROOT_RULE));
}
