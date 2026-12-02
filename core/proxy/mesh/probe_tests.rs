use super::*;

const ID: &str = "0123456789abcdef0123456789abcdef";

fn id_n(n: usize) -> String {
    format!("{n:032x}")
}

#[test]
fn note_then_seen() {
    // given
    let board = ProbeBoard::default();
    let now = Instant::now();

    // when
    board.note_at(ID, now);

    // then
    assert!(board.seen_at(ID, now));
}

#[test]
fn unknown_id_not_seen() {
    // given
    let board = ProbeBoard::default();
    let now = Instant::now();
    board.note_at(ID, now);

    // when / then
    assert!(!board.seen_at(&id_n(7), now));
}

#[test]
fn expires_after_ttl() {
    // given
    let board = ProbeBoard::default();
    let now = Instant::now();
    board.note_at(ID, now);

    // when / then
    assert!(board.seen_at(ID, now + MARK_TTL - Duration::from_secs(1)));
    assert!(!board.seen_at(ID, now + MARK_TTL));
}

#[test]
fn oldest_dropped_over_limit() {
    // given
    let board = ProbeBoard::default();
    let now = Instant::now();

    // when
    for n in 0..=MAX_MARKS {
        board.note_at(&id_n(n), now);
    }

    // then
    assert!(!board.seen_at(&id_n(0), now));
    assert!(board.seen_at(&id_n(1), now));
    assert!(board.seen_at(&id_n(MAX_MARKS), now));
}

#[test]
fn id_of_accepts_only_get_with_32_lower_hex() {
    let good = format!("GET /_probe/{ID} HTTP/1.1\r\nHost: meshtown\r\n\r\n");
    let upper = format!("GET /_probe/{} HTTP/1.1\r\n\r\n", ID.to_uppercase());
    let short = format!("GET /_probe/{} HTTP/1.1\r\n\r\n", &ID[..31]);
    let long = format!("GET /_probe/{ID}0 HTTP/1.1\r\n\r\n");
    let query = format!("GET /_probe/{ID}?x HTTP/1.1\r\n\r\n");
    let post = format!("POST /_probe/{ID} HTTP/1.1\r\n\r\n");
    let other = format!("GET /x/_probe/{ID} HTTP/1.1\r\n\r\n");
    let extra = format!("GET /_probe/{ID} HTTP/1.1 x\r\n\r\n");
    let v20 = format!("GET /_probe/{ID} HTTP/2.0\r\n\r\n");
    let v10 = format!("GET /_probe/{ID} HTTP/1.0\r\n\r\n");
    let table: [(&str, Option<&str>); 11] = [
        (&good, Some(ID)),
        (&v10, Some(ID)),
        (&upper, None),
        (&short, None),
        (&long, None),
        (&query, None),
        (&post, None),
        ("GET /_probe/ HTTP/1.1\r\n\r\n", None),
        (&other, None),
        (&extra, None),
        (&v20, None),
    ];
    for (head, want) in table {
        assert_eq!(probe_id_of(head.as_bytes()), want, "{head:?}");
    }
}
