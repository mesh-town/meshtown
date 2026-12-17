use super::*;

fn key(name: &str) -> SsKey {
    SsKey {
        name: name.to_string(),
        psk: [0xFB; 16],
        created_at: 1,
        member: false,
    }
}

#[test]
fn link_matches_sip002_form() {
    let link = phone_link(&key("phone"), "example.test:8388").unwrap();
    // 16 bytes of 0xFB in base64: "+/v7+/v7+/v7+/v7+/v7+w==".
    let want = "ss://2022-blake3-aes-128-gcm:%2B%2Fv7%2B%2Fv7%2B%2Fv7%2B%2Fv7%2B%2Fv7%2Bw%3D%3D@example.test:8388#phone";
    assert_eq!(link, want);
}

#[test]
fn link_port_from_number() {
    let link = phone_link(&key("p"), "h:0080").unwrap();
    assert!(link.contains("@h:80#"), "{link}");
}

#[test]
fn link_keeps_ipv6_brackets() {
    let link = phone_link(&key("p"), "[2001:db8::1]:8388").unwrap();
    assert!(link.contains("@[2001:db8::1]:8388#"), "{link}");
}

#[test]
fn name_is_percent_encoded() {
    let link = phone_link(&key("\u{43c}\u{43e}\u{439} \u{442}\u{435}\u{43b}"), "h:1").unwrap();
    let name = link.rsplit_once('#').unwrap().1;
    assert_eq!(name, "%D0%BC%D0%BE%D0%B9%20%D1%82%D0%B5%D0%BB");
}

#[test]
fn empty_endpoint_gives_no_link() {
    assert_eq!(phone_link(&key("p"), ""), None);
    assert_eq!(phone_link(&key("p"), "no-port"), None);
    assert_eq!(phone_link(&key("p"), ":8388"), None);
    assert_eq!(phone_link(&key("p"), "h:0"), None);
}
