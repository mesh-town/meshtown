use std::cell::RefCell;

use super::*;

fn v(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| s.to_string()).collect()
}

#[test]
fn plan_keeps_foreign_servers() {
    assert_eq!(plan(&v(&["192.168.1.1"]), &v(&["192.0.2.1"])), Heal::Keep);
}

#[test]
fn plan_sets_lease_servers() {
    let got = plan(&v(&["10.0.0.1"]), &v(&["192.0.2.1"]));
    assert_eq!(got, Heal::Set(v(&["192.0.2.1"])));
}

#[test]
fn plan_removes_without_lease() {
    assert_eq!(plan(&v(&["10.0.0.1"]), &[]), Heal::Remove);
}

#[test]
fn plan_keeps_gateway_given_by_lease() {
    assert_eq!(plan(&v(&["10.0.0.1"]), &v(&["10.0.0.1"])), Heal::Keep);
}

#[test]
fn parses_list_output() {
    let text = "  subKey [0] = State:/Network/Service/ADF8FA63-9644-40DF-BCD7-6ACC4F3EAE36/DNS\n  subKey [1] = State:/Network/Service/x;y/DNS\n  subKey [2] = State:/Other/DNS\n";
    let want = v(&["State:/Network/Service/ADF8FA63-9644-40DF-BCD7-6ACC4F3EAE36/DNS"]);
    assert_eq!(parse_keys(text), want);
}

#[test]
fn parses_show_dns_output() {
    let text = "<dictionary> {\n  ServerAddresses : <array> {\n    0 : 10.0.0.1\n    1 : 192.0.2.7\n  }\n}\n";
    assert_eq!(parse_servers(text), v(&["10.0.0.1", "192.0.2.7"]));
}

#[test]
fn parses_show_ipv4_output() {
    let text = "<dictionary> {\n  Addresses : <array> {\n    0 : 192.0.2.5\n  }\n  InterfaceName : en0\n}\n";
    assert_eq!(parse_iface(text), Some("en0".to_string()));
    assert_eq!(parse_iface("  InterfaceName : en0;x\n"), None);
}

#[test]
fn parses_getpacket_output() {
    let text = "options:\nsubnet_mask (ip): 255.255.255.0\ndomain_name_server (ip_mult): {192.0.2.1, 192.0.2.2}\nlease_time (uint32): 0x1c20\n";
    assert_eq!(parse_lease(text), v(&["192.0.2.1", "192.0.2.2"]));
    assert!(parse_lease("options:\n").is_empty());
}

type Log = RefCell<Vec<&'static str>>;

fn noting<'a>(log: &'a Log, what: &'static str) -> impl FnOnce() -> std::io::Result<()> + 'a {
    move || {
        log.borrow_mut().push(what);
        Ok(())
    }
}

#[test]
fn stale_start_heals_without_file() {
    let log = Log::default();
    stale_start(false, &AtomicBool::new(false), noting(&log, "heal"), || {
        log.borrow_mut().push("stale")
    });
    assert_eq!(*log.borrow(), ["heal"]);
}

#[test]
fn stale_start_skips_heal_after_tunnel_started() {
    let log = Log::default();
    stale_start(false, &AtomicBool::new(true), noting(&log, "heal"), || {
        log.borrow_mut().push("stale")
    });
    assert_eq!(*log.borrow(), ["stale"]);
}

#[test]
fn stale_start_heals_after_stale_file() {
    let log = Log::default();
    stale_start(true, &AtomicBool::new(false), noting(&log, "heal"), || {
        log.borrow_mut().push("stale")
    });
    assert_eq!(*log.borrow(), ["stale", "heal"]);
}

#[test]
fn stale_start_skips_heal_when_tunnel_starts_during_stale() {
    let (log, started) = (Log::default(), AtomicBool::new(false));
    stale_start(true, &started, noting(&log, "heal"), || {
        started.store(true, Ordering::SeqCst)
    });
    assert!(log.borrow().is_empty());
}

fn failing<'a>(
    log: &'a Log,
    what: &'static str,
) -> impl FnOnce(&DnsBackup) -> std::io::Result<()> + 'a {
    move |_| {
        log.borrow_mut().push(what);
        Err(std::io::Error::other("no"))
    }
}

fn passing<'a>(
    log: &'a Log,
    what: &'static str,
) -> impl FnOnce(&DnsBackup) -> std::io::Result<()> + 'a {
    move |_| {
        log.borrow_mut().push(what);
        Ok(())
    }
}

fn heal_fails(log: &Log) -> impl FnOnce() -> std::io::Result<()> + '_ {
    || {
        log.borrow_mut().push("heal");
        Err(std::io::Error::other("no"))
    }
}

#[test]
fn put_dns_keeps_restore_result_when_heal_fails() {
    let log = Log::default();
    let got = put_dns_with(&DnsBackup::None, passing(&log, "restore"), heal_fails(&log));
    assert!(got.is_ok());
    assert_eq!(*log.borrow(), ["restore", "heal"]);
}

#[test]
fn put_dns_reports_restore_failure() {
    let log = Log::default();
    let got = put_dns_with(
        &DnsBackup::None,
        failing(&log, "restore"),
        noting(&log, "heal"),
    );
    assert!(got.is_err());
    assert_eq!(*log.borrow(), ["restore", "heal"]);
}

#[test]
fn dns_back_puts_saved_file() {
    let log = Log::default();
    let saved = Some(DnsBackup::None);
    dns_back(saved, passing(&log, "put"), noting(&log, "heal")).unwrap();
    assert_eq!(*log.borrow(), ["put"]);
}

#[test]
fn dns_back_heals_without_file() {
    let log = Log::default();
    dns_back(None, passing(&log, "put"), noting(&log, "heal")).unwrap();
    assert_eq!(*log.borrow(), ["heal"]);
}

const KEY: &str = "State:/Network/Service/ABC/DNS";

#[test]
fn heal_command_sets_servers() {
    let got = heal_command(KEY, &Heal::Set(v(&["192.0.2.1", "192.0.2.2"])));
    let want =
        "d.init\nd.add ServerAddresses * 192.0.2.1 192.0.2.2\nset State:/Network/Service/ABC/DNS\n";
    assert_eq!(got.as_deref(), Some(want));
}

#[test]
fn heal_command_removes_key() {
    let got = heal_command(KEY, &Heal::Remove);
    assert_eq!(
        got.as_deref(),
        Some("remove State:/Network/Service/ABC/DNS\n")
    );
}

#[test]
fn heal_command_keeps() {
    assert_eq!(heal_command(KEY, &Heal::Keep), None);
}

fn keys() -> Vec<String> {
    v(&["k1", "k2", "k3"])
}

#[test]
fn heal_guarded_skips_keys_once_a_tunnel_started() {
    let started = AtomicBool::new(false);
    let calls = std::cell::Cell::new(0);
    let one = |_: &str| {
        calls.set(calls.get() + 1);
        started.store(true, Ordering::SeqCst);
        Ok(())
    };
    let got = heal_guarded(&keys(), &started, &Mutex::new(()), one);
    assert!(got.is_ok());
    assert_eq!(calls.get(), 1);
}

#[test]
fn heal_guarded_counts_failures() {
    let one = |key: &str| match key {
        "k2" => Err(std::io::Error::other("refused")),
        _ => Ok(()),
    };
    let got = heal_guarded(&keys(), &AtomicBool::new(false), &Mutex::new(()), one);
    assert_eq!(got.unwrap_err().to_string(), "1 DNS keys not healed");
}

#[test]
fn heal_guarded_waits_for_a_start_in_progress() {
    let started = AtomicBool::new(false);
    let gate = Mutex::new(());
    let calls = std::sync::atomic::AtomicUsize::new(0);
    let held = gate.lock().unwrap();
    std::thread::scope(|scope| {
        let walk = scope.spawn(|| {
            let one = |_: &str| {
                calls.fetch_add(1, Ordering::SeqCst);
                Ok(())
            };
            heal_guarded(&keys(), &started, &gate, one)
        });
        std::thread::sleep(std::time::Duration::from_millis(100));
        started.store(true, Ordering::SeqCst);
        drop(held);
        assert!(walk.join().unwrap().is_ok());
    });
    assert_eq!(calls.load(Ordering::SeqCst), 0);
}

#[test]
fn dns_back_puts_the_copy_without_the_tunnel_address() {
    let log = Log::default();
    let saved = DnsBackup::Services(vec![crate::tunnel::state::ServiceDns {
        service: "Wi-Fi".to_string(),
        servers: v(&["10.0.0.1", "1.1.1.1"]),
    }]);
    let want = DnsBackup::Services(vec![crate::tunnel::state::ServiceDns {
        service: "Wi-Fi".to_string(),
        servers: v(&["1.1.1.1"]),
    }]);
    let put = |got: &DnsBackup| {
        assert_eq!(got, &want);
        log.borrow_mut().push("put");
        Ok(())
    };
    dns_back(Some(saved), put, noting(&log, "heal")).unwrap();
    assert_eq!(*log.borrow(), ["put"]);
}
