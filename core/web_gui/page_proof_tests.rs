use super::*;

const TOKEN: &str = "0123456789ABCDEFGHJKMNPQRSTVWXYZ0123456789ABCDEFGHJK";
const OTHER_TOKEN: &str = "ZYXWVTSRQPNMKJHGFEDCBA9876543210ZYXWVTSRQPNMKJHGFEDC";
const NONCE: &str = "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f";

fn at(port: u16) -> SocketAddr {
    SocketAddr::from(([127, 0, 0, 1], port))
}

fn challenge() -> Challenge {
    Challenge {
        address: at(7777),
        nonce: NONCE.to_string(),
    }
}

fn body(token: &str, address: SocketAddr, nonce: &str) -> Vec<u8> {
    format!(r#"{{"proof":"{}"}}"#, proof(token, address, nonce)).into_bytes()
}

/// The value comes from `openssl dgst -sha256 -hmac`.
#[test]
fn proof_matches_the_documented_example() {
    let expected = "3eaca27c51d337c548b6dfb4496e895443195f05bcd1d3575ba22041a3c1920e";
    assert_eq!(proof(TOKEN, at(7777), NONCE), expected);
    let body = format!(r#"{{"proof":"{expected}"}}"#);
    assert!(challenge().accepts(TOKEN, 200, body.as_bytes()));
}

#[test]
fn proof_for_another_port_is_refused() {
    assert!(!challenge().accepts(TOKEN, 200, &body(TOKEN, at(7778), NONCE)));
}

#[test]
fn proof_for_another_address_is_refused() {
    let other = SocketAddr::from(([192, 0, 2, 7], 7777));
    assert!(!challenge().accepts(TOKEN, 200, &body(TOKEN, other, NONCE)));
}

#[test]
fn proof_for_another_nonce_is_refused() {
    let other = NONCE.replace('1', "2");
    assert!(!challenge().accepts(TOKEN, 200, &body(TOKEN, at(7777), &other)));
}

#[test]
fn proof_of_another_token_is_refused() {
    assert!(!challenge().accepts(TOKEN, 200, &body(OTHER_TOKEN, at(7777), NONCE)));
}

#[test]
fn challenge_is_new_each_time() {
    let one = Challenge::new(7777).unwrap();
    let two = Challenge::new(7777).unwrap();
    assert!(is_nonce(&one.nonce), "{}", one.nonce);
    assert_ne!(one.nonce, two.nonce);
    assert_ne!(one.request(), two.request());
}

#[test]
fn reply_other_than_200_is_refused() {
    let good = body(TOKEN, at(7777), NONCE);
    assert!(challenge().accepts(TOKEN, 200, &good));
    for status in [201, 204, 401, 404, 500] {
        assert!(!challenge().accepts(TOKEN, status, &good), "{status}");
    }
}

#[test]
fn empty_token_is_never_proven() {
    for token in ["", "a b", "a-b"] {
        let good = body(token, at(7777), NONCE);
        assert!(!challenge().accepts(token, 200, &good), "{token:?}");
    }
}

fn reply(head: &str, body: &[u8]) -> Vec<u8> {
    [head.as_bytes(), b"\r\n\r\n", body].concat()
}

#[test]
fn the_verdict_waits_for_the_whole_reply() {
    let good = body(TOKEN, at(7777), NONCE);
    let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}", good.len());
    let whole = reply(&head, &good);
    for end in [0, 10, whole.len() - 1] {
        assert_eq!(challenge().verdict(TOKEN, &whole[..end]), Verdict::More);
    }
    assert_eq!(challenge().verdict(TOKEN, &whole), Verdict::Proven);
}

#[test]
fn the_verdict_on_bad_replies() {
    let good = body(TOKEN, at(7777), NONCE);
    let length = format!("Content-Length: {}", good.len());
    let cases = [
        ("HTTP/1.1 200 OK\r\nA: b".to_string(), Verdict::NotProven),
        (format!("HTTP/1.1 404 No\r\n{length}"), Verdict::NotProven),
        (
            "HTTP/1.1 200 OK\r\nContent-Length: 9000".to_string(),
            Verdict::NotProven,
        ),
        (format!("SSH-2.0 x\r\n{length}"), Verdict::NotHttp),
        ("HTTP/1.1".to_string(), Verdict::NotHttp),
    ];
    for (head, wanted) in cases {
        let got = challenge().verdict(TOKEN, &reply(&head, &good));
        assert_eq!(got, wanted, "{head}");
    }
    let endless = [b"HTTP/1.1 200 OK\r\nA: ".to_vec(), vec![b'a'; 9000]].concat();
    assert_eq!(challenge().verdict(TOKEN, &endless), Verdict::NotProven);
}

#[test]
fn proof_request_on_port_80_has_no_port_in_host() {
    let challenge = Challenge::new(80).unwrap();
    let request = challenge.request();
    assert!(request.contains("\r\nHost: 127.0.0.1\r\n"), "{request}");
    let good = body(TOKEN, at(80), &challenge.nonce);
    assert!(challenge.accepts(TOKEN, 200, &good));
}
