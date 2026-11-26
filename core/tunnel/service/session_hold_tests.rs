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
