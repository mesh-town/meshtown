use std::cell::RefCell;

use super::start_up;

#[test]
fn protection_is_armed_before_the_pipe() {
    let steps = RefCell::new(Vec::new());
    let opened = start_up(
        || steps.borrow_mut().push("arm"),
        || {
            steps.borrow_mut().push("open");
            Ok(7)
        },
        || steps.borrow_mut().push("running"),
    );
    assert_eq!(opened.ok(), Some(7));
    assert_eq!(*steps.borrow(), ["arm", "open", "running"]);
}

#[test]
fn a_pipe_that_fails_is_not_reported_running() {
    let steps = RefCell::new(Vec::new());
    let opened: anyhow::Result<()> = start_up(
        || steps.borrow_mut().push("arm"),
        || Err(anyhow::anyhow!("no pipe")),
        || steps.borrow_mut().push("running"),
    );
    assert_eq!(
        opened.map_err(|e| e.to_string()),
        Err("no pipe".to_string())
    );
    assert_eq!(*steps.borrow(), ["arm"]);
}
