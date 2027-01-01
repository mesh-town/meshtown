use super::*;
use crate::tunnel::service::caller::Caller;

const HOLD_NEW: &str = r#"hold {"apps":["new.exe"],"hold":true}"#;

fn of(pid: u32, user: Option<&str>) -> Caller {
    Caller {
        pid,
        user: user.map(str::to_string),
    }
}

/// A tunnel of the process 10 of the user "501", up.
async fn running() -> (Sessions<Fake>, Fake) {
    let (s, fake) = sessions(&[10]);
    s.handle(of(10, Some("501")), HELD).await;
    until("running", || fake.runs.load(Ordering::SeqCst) == 1).await;
    (s, fake)
}

fn live_list(fake: &Fake) -> AppList {
    apps::snapshot(fake.lists.lock().unwrap().last().expect("a run"))
}

#[tokio::test]
async fn hold_from_another_user_while_running_is_not_owner() {
    let (s, fake) = running().await;
    let saved = fake.saved_hold();
    let said = s.handle(of(99, Some("502")), HOLD_NEW).await;
    assert_eq!(field(&said, "error"), NOT_OWNER);
    assert_eq!(live_list(&fake), AppList::parse(""));
    assert_eq!(fake.saved_hold(), saved);
}

#[tokio::test]
async fn hold_from_same_user_other_process_is_taken() {
    let (s, fake) = running().await;
    let said = s.handle(of(99, Some("501")), HOLD_NEW).await;
    assert_eq!(field(&said, "state"), "running");
    assert_eq!(live_list(&fake), AppList::parse("new.exe"));
    assert_eq!(fake.saved_hold().expect("a record").apps, ["new.exe"]);
}

#[test]
fn who_may_change_a_tunnel() {
    let owner = of(10, Some("501"));
    let table = [
        (of(10, Some("502")), true),
        (of(10, None), true),
        (of(99, Some("501")), true),
        (of(99, Some("0")), true),
        (of(99, Some("S-1-5-18")), true),
        (of(99, Some("502")), false),
        (of(99, None), false),
    ];
    for (caller, may) in table {
        assert_eq!(caller.may_change(&owner), may, "{caller:?}");
    }
    let unknown = of(10, None);
    assert!(of(10, None).may_change(&unknown));
    assert!(!of(99, None).may_change(&unknown));
    assert!(!of(99, Some("501")).may_change(&unknown));
}

#[tokio::test]
async fn hold_from_another_user_is_taken_without_a_live_owner() {
    // given: a tunnel whose owner has died and that is not yet down
    let fake = Fake::default();
    fake.live.lock().unwrap().insert(10);
    let s = Sessions::with_period(fake.clone(), Duration::from_secs(3600));
    s.handle(of(10, Some("501")), HELD).await;
    until("running", || fake.runs.load(Ordering::SeqCst) == 1).await;
    // The first tick of the watch is at once; let it pass while the owner is alive.
    tokio::time::sleep(Duration::from_millis(50)).await;
    fake.live.lock().unwrap().remove(&10);
    let said = s.handle(of(99, Some("502")), HOLD_NEW).await;
    assert_eq!(field(&said, "state"), "running");
    assert_eq!(live_list(&fake), AppList::parse("new.exe"));

    // given: no tunnel, a record
    let (s, fake) = sessions(&[]);
    *fake.saved.lock().unwrap() = Some(armed());
    let said = s.handle(of(99, Some("502")), HOLD_NEW).await;
    assert_eq!(field(&said, "state"), "off");
    assert_eq!(fake.saved_hold().expect("a record").apps, ["new.exe"]);
}
