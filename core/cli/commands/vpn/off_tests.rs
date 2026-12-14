use super::*;

#[test]
fn no_service_asks_nothing() {
    let asked = release_after(false, || panic!("asked"));
    assert!(asked.is_ok());
}

#[test]
fn installed_service_is_asked() {
    let mut count = 0;
    release_after(true, || {
        count += 1;
        Ok(())
    })
    .unwrap();
    assert_eq!(count, 1);
}

#[test]
fn refusal_of_service_fails_with_its_text() {
    let why = release_after(true, || anyhow::bail!("not allowed")).unwrap_err();
    assert!(why.to_string().contains("not allowed"), "{why}");
}
