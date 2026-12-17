use super::*;

#[test]
fn debug_hides_key() {
    let key = [0xABu8; KEY_LEN];
    let text = format!("{:?}", SessionCipher::new(&key));
    assert!(!text.to_lowercase().contains("ab"));
    assert!(!text.contains("171"));
}
