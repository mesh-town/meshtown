use super::*;

fn contains(der: &[u8], name: &str) -> bool {
    der.windows(name.len()).any(|w| w == name.as_bytes())
}

#[test]
fn cert_names_the_sni_host() {
    // given
    let name = name_for(Some("Drew-Chat.meshtown"), "x.meshtown");

    // when
    let cert = CertCache::default().get(&name).unwrap();

    // then
    assert_eq!(name, "drew-chat.meshtown");
    assert!(contains(cert.der.as_ref(), "drew-chat.meshtown"));
}

fn count(der: &[u8], name: &str) -> usize {
    der.windows(name.len())
        .filter(|w| *w == name.as_bytes())
        .count()
}

#[test]
fn cert_subject_is_the_host_name() {
    // given
    let name = name_for(Some("drew-chat.meshtown"), "x.meshtown");

    // when
    let cert = CertCache::default().get(&name).unwrap();

    // then: the name is in the subject, the issuer (self-signed) and the alt names; the rcgen default is gone
    assert_eq!(count(cert.der.as_ref(), "drew-chat.meshtown"), 3);
    assert!(!contains(cert.der.as_ref(), "rcgen self signed cert"));
}

#[test]
fn no_sni_uses_the_page_host() {
    // given
    let name = name_for(None, "x.meshtown");

    // when
    let cert = CertCache::default().get(&name).unwrap();

    // then
    assert!(contains(cert.der.as_ref(), "x.meshtown"));
}

#[test]
fn foreign_sni_uses_the_page_host() {
    // given
    let name = name_for(Some("example.com"), "x.meshtown");

    // when
    let cert = CertCache::default().get(&name).unwrap();

    // then
    assert_eq!(name, "x.meshtown");
    assert!(!contains(cert.der.as_ref(), "example.com"));
}

#[test]
fn same_name_gets_the_same_cert() {
    // given
    let cache = CertCache::default();

    // when
    let first = cache.get("x.meshtown").unwrap();
    let second = cache.get("x.meshtown").unwrap();

    // then
    assert_eq!(first.der, second.der);
    assert_eq!(cache.len(), 1);
}

#[test]
fn cache_is_cleared_past_256_names() {
    // given
    let cache = CertCache::default();
    for i in 0..MAX_CACHED_NAMES {
        cache.get(&format!("n{i}.meshtown")).unwrap();
    }
    assert_eq!(cache.len(), MAX_CACHED_NAMES);

    // when
    cache.get("one-more.meshtown").unwrap();

    // then
    assert_eq!(cache.len(), 1);
}
