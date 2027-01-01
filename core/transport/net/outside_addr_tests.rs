use super::OutsideAddr;
use std::net::Ipv4Addr;

#[test]
fn the_last_known_address_stays() {
    let (first, second) = (Ipv4Addr::new(45, 67, 89, 10), Ipv4Addr::new(45, 67, 89, 11));
    let store = OutsideAddr::new();
    assert_eq!(store.current(), None);
    store.note(Some(first));
    store.note(None);
    assert_eq!(store.current(), Some(first));
    store.note(Some(second));
    assert_eq!(store.current(), Some(second));
}
