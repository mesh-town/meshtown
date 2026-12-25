use super::*;

const LIFT_REFUSED: &str = "cannot lift the protection of the VPN apps:";

fn old_record() -> Hold {
    Hold {
        apps: vec!["old.exe".to_string()],
        paths: Vec::new(),
    }
}

fn old_is_refused(fake: &Fake) {
    *fake.saved.lock().unwrap() = Some(old_record());
    fake.refuse.store(1, Ordering::SeqCst);
}

fn no_old_after(holds: &[Option<Hold>], last: &Option<Hold>) {
    let at = holds.iter().rposition(|h| h == last).expect("the call");
    assert!(!holds[at..].contains(&Some(old_record())));
}

#[tokio::test]
async fn resume_gives_way_to_newer_decision() {
    let (s, fake) = sessions(&[10]);
    old_is_refused(&fake);
    s.resume();
    let new = r#"start {"socks":1080,"apps":["new.exe"],"hold":true}"#;
    s.handle(10, new).await;
    until_state(&s, "running").await;
    tokio::time::sleep(Duration::from_millis(30)).await;
    let want = Hold {
        apps: vec!["new.exe".to_string()],
        paths: Vec::new(),
    };
    let holds = fake.holds();
    assert_eq!(holds.last(), Some(&Some(want.clone())));
    no_old_after(&holds, &Some(want));

    let (s, fake) = sessions(&[]);
    old_is_refused(&fake);
    s.resume();
    s.handle(99, "release").await;
    tokio::time::sleep(Duration::from_millis(30)).await;
    let holds = fake.holds();
    assert_eq!(holds.last(), Some(&None));
    no_old_after(&holds, &None);
}

#[tokio::test]
async fn release_refused_lift_is_an_error() {
    let (s, fake) = sessions(&[]);
    fake.refuse.store(1, Ordering::SeqCst);
    let said = field(&s.handle(99, "release").await, "error");
    assert!(said.starts_with(LIFT_REFUSED), "{said}");
}

#[tokio::test]
async fn start_refused_lift_refuses_start() {
    let (s, fake) = sessions(&[10]);
    fake.refuse.store(1, Ordering::SeqCst);
    let said = field(&s.handle(10, START).await, "error");
    assert!(said.starts_with(LIFT_REFUSED), "{said}");
    tokio::time::sleep(Duration::from_millis(30)).await;
    assert_eq!(fake.runs.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn failed_start_keeps_resume_retrying() {
    let (s, fake) = sessions(&[10]);
    *fake.saved.lock().unwrap() = Some(old_record());
    fake.refuse.store(2, Ordering::SeqCst);
    s.resume();
    let said = field(&s.handle(10, HELD).await, "error");
    assert!(
        said.starts_with("cannot keep the VPN apps offline:"),
        "{said}"
    );
    tokio::time::sleep(Duration::from_millis(50)).await;
    let holds = fake.holds();
    assert!(holds.len() >= 3, "{holds:?}");
    assert_eq!(holds.last(), Some(&Some(old_record())));
}

const HOLD_NEW: &str = r#"hold {"apps":["new.exe"],"hold":true}"#;

#[tokio::test]
async fn hold_updates_saved_record() {
    let (s, fake) = sessions(&[]);
    // given: no record, so the command does not turn the protection on
    assert_eq!(field(&s.handle(99, HOLD_NEW).await, "state"), "off");
    assert!(fake.holds().is_empty());
    // when: a record is there
    *fake.saved.lock().unwrap() = Some(old_record());
    s.handle(99, HOLD_NEW).await;
    // then: it carries the new list
    let want = Hold {
        apps: vec!["new.exe".to_string()],
        paths: Vec::new(),
    };
    assert_eq!(fake.holds(), vec![Some(want)]);
}

#[tokio::test]
async fn hold_false_lifts() {
    let (s, fake) = sessions(&[]);
    *fake.saved.lock().unwrap() = Some(old_record());
    let said = s
        .handle(99, r#"hold {"apps":["new.exe"],"hold":false}"#)
        .await;
    assert_eq!(field(&said, "state"), "off");
    assert_eq!(fake.holds(), vec![None]);
}

#[tokio::test]
async fn hold_while_tunnel_runs_changes_live_list() {
    let (s, fake) = sessions(&[10]);
    s.handle(10, HELD).await;
    until_state(&s, "running").await;
    let said = s
        .handle(99, r#"hold {"apps":["new.exe"],"hold":true}"#)
        .await;
    assert_eq!(field(&said, "state"), "running");
    let list = fake.lists.lock().unwrap()[0].clone();
    assert_eq!(apps::snapshot(&list), AppList::parse("new.exe"));
}

#[tokio::test]
async fn hold_while_running_saves_record_without_wall() {
    let (s, fake) = sessions(&[10]);
    s.handle(10, HELD).await;
    until_state(&s, "running").await;
    let before = fake.holds().len();
    *fake.saved.lock().unwrap() = Some(old_record());
    s.handle(99, r#"hold {"apps":["new.exe"],"hold":true}"#)
        .await;
    let want = Hold {
        apps: vec!["new.exe".to_string()],
        paths: Vec::new(),
    };
    assert_eq!(fake.saves(), vec![want]);
    assert_eq!(fake.holds().len(), before);
}

#[tokio::test]
async fn hold_while_running_without_record_saves_fresh_record() {
    let (s, fake) = sessions(&[10]);
    s.handle(10, START).await;
    until_state(&s, "running").await;
    let before = fake.holds().len();
    assert!(fake.saved_hold().is_none());
    s.handle(99, r#"hold {"apps":["new.exe"],"hold":true}"#)
        .await;
    let want = Hold {
        apps: vec!["new.exe".to_string()],
        paths: Vec::new(),
    };
    assert_eq!(fake.saves(), vec![want]);
    assert_eq!(fake.holds().len(), before);
    let list = fake.lists.lock().unwrap()[0].clone();
    assert_eq!(apps::snapshot(&list), AppList::parse("new.exe"));
}

#[tokio::test]
async fn hold_false_while_running_without_record_saves_nothing() {
    let (s, fake) = sessions(&[10]);
    s.handle(10, START).await;
    until_state(&s, "running").await;
    s.handle(99, r#"hold {"apps":["new.exe"],"hold":false}"#)
        .await;
    assert!(fake.saves().is_empty());
}

#[tokio::test]
async fn hold_while_running_saves_before_list() {
    let (s, fake) = sessions(&[10]);
    s.handle(10, HELD).await;
    until_state(&s, "running").await;
    *fake.saved.lock().unwrap() = Some(old_record());
    s.handle(99, r#"hold {"apps":["new.exe"],"hold":true}"#)
        .await;
    let seen = fake.list_at_save.lock().unwrap().clone();
    assert_eq!(seen.len(), 1);
    assert_ne!(seen[0], AppList::parse("new.exe"));
    let list = fake.lists.lock().unwrap()[0].clone();
    assert_eq!(apps::snapshot(&list), AppList::parse("new.exe"));
}

#[tokio::test]
async fn hold_while_running_keeps_old_paths() {
    let (s, fake) = sessions(&[10]);
    s.handle(10, HELD).await;
    until_state(&s, "running").await;
    *fake.saved.lock().unwrap() = Some(Hold {
        apps: vec!["new.exe".to_string()],
        paths: vec!["/a/new.exe".to_string(), "/b/gone.exe".to_string()],
    });
    s.handle(99, r#"hold {"apps":["new.exe"],"hold":true}"#)
        .await;
    let want = Hold {
        apps: vec!["new.exe".to_string()],
        paths: vec!["/a/new.exe".to_string()],
    };
    assert_eq!(fake.saves(), vec![want]);
}

#[tokio::test]
async fn hold_false_while_running_keeps_record() {
    let (s, fake) = sessions(&[10]);
    s.handle(10, HELD).await;
    until_state(&s, "running").await;
    let before = fake.holds().len();
    *fake.saved.lock().unwrap() = Some(old_record());
    let said = s.handle(99, r#"hold {"apps":[],"hold":false}"#).await;
    assert_eq!(field(&said, "state"), "running");
    assert_eq!(fake.holds().len(), before);
    assert!(fake.saved_hold().is_some());
}

#[tokio::test]
async fn hold_false_while_running_follows_old_record() {
    let (s, fake) = sessions(&[10]);
    s.handle(10, HELD).await;
    until_state(&s, "running").await;
    let before = fake.holds().len();
    *fake.saved.lock().unwrap() = Some(old_record());
    let said = s
        .handle(99, r#"hold {"apps":["new.exe"],"hold":false}"#)
        .await;
    assert_eq!(field(&said, "state"), "running");
    let want = Hold {
        apps: vec!["new.exe".to_string()],
        paths: Vec::new(),
    };
    assert_eq!(fake.saves(), vec![want]);
    assert_eq!(fake.holds().len(), before);
}

#[tokio::test]
async fn hold_while_running_save_failure_is_error() {
    let (s, fake) = sessions(&[10]);
    s.handle(10, HELD).await;
    until_state(&s, "running").await;
    *fake.saved.lock().unwrap() = Some(old_record());
    fake.refuse_save.store(true, Ordering::SeqCst);
    let before = fake.holds().len();
    let said = s
        .handle(99, r#"hold {"apps":["new.exe"],"hold":true}"#)
        .await;
    assert!(said.contains("cannot save the VPN apps"), "{said}");
    let list = fake.lists.lock().unwrap()[0].clone();
    assert_eq!(apps::snapshot(&list), AppList::parse("new.exe"));
    assert_eq!(fake.saved_hold(), Some(old_record()));
    assert_eq!(fake.holds().len(), before);
}

#[tokio::test]
async fn hold_stops_pending_rearm() {
    // given: the first arming from the record is refused, so `resume` leaves a retry behind
    let (s, fake) = sessions(&[]);
    *fake.saved.lock().unwrap() = Some(old_record());
    fake.refuse.store(1, Ordering::SeqCst);
    s.resume();
    // when: a `hold` lifts the protection before the retry comes
    let lifted = s
        .handle(99, r#"hold {"apps":["new.exe"],"hold":false}"#)
        .await;
    assert_eq!(field(&lifted, "state"), "off");
    tokio::time::sleep(Duration::from_millis(50)).await;
    // then: the retry gave way, the old record did not come back
    let holds = fake.holds();
    assert_eq!(holds.last(), Some(&None), "{holds:?}");
    no_old_after(&holds, &None);
}
