use super::*;

/// Gives the text in pieces of `step` bytes, then an end or a failure.
struct Pieces {
    text: Vec<u8>,
    at: usize,
    step: usize,
    fails: bool,
}

impl Read for Pieces {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let rest = &self.text[self.at..];
        if rest.is_empty() && self.fails {
            return Err(ErrorKind::ConnectionReset.into());
        }
        let n = rest.len().min(self.step).min(buf.len());
        buf[..n].copy_from_slice(&rest[..n]);
        self.at += n;
        Ok(n)
    }
}

fn pieces(text: &[u8], step: usize, fails: bool) -> Pieces {
    Pieces {
        text: text.to_vec(),
        at: 0,
        step,
        fails,
    }
}

fn printed(text: &[u8], step: usize, fails: bool) -> (String, End) {
    let mut out = Vec::new();
    let end = print_log(pieces(text, step, fails), &mut out).expect("print");
    (String::from_utf8(out).expect("UTF-8 on stdout"), end)
}

#[test]
fn control_characters_are_removed() {
    let text = "a\x1b[2Jb\rc\x07d\u{80}e\u{9f}f\x7fg\x00h\n\t\u{43a}\u{438}\u{440} \u{e9}\n";
    let (out, _) = printed(text.as_bytes(), 8192, false);
    assert_eq!(out, "a[2Jbcdefgh\n\t\u{43a}\u{438}\u{440} \u{e9}\n");
}

#[test]
fn bytes_that_are_not_utf8_are_replaced() {
    let (out, _) = printed(b"a\xffb\n", 8192, false);
    assert_eq!(out, "a\u{fffd}b\n");
}

#[test]
fn a_character_split_between_reads_stays_whole() {
    let short = "\u{43f}\u{440}\u{438} \u{1f642}\n";
    assert_eq!(printed(short.as_bytes(), 1, false).0, short);
    // A long line is printed in parts: the cut falls inside a character.
    for head in (0..9).map(|n| "a".repeat(n)) {
        let long = format!("{head}{}\n", "\u{1f642}\u{44f}\u{20ac}".repeat(20_000));
        assert_eq!(printed(long.as_bytes(), 8191, false).0, long, "{head:?}");
    }
}

/// The length of the longest single write.
#[derive(Default)]
struct Longest(usize);

impl Write for Longest {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0 = self.0.max(buf.len());
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_long_line_is_printed_in_parts() {
    let long = vec![b'x'; 300_000];
    let mut out = Longest::default();
    print_log(pieces(&long, 8192, false), &mut out).expect("print");
    assert!(out.0 > 0 && out.0 <= LONG_LINE + 8192, "{}", out.0);
}

#[test]
fn a_part_of_a_long_line_is_not_the_end_line() {
    // The first part ends after the read that passes the limit: the tail then equals the end line.
    let text = format!("{}{END_LINE}\n", "x".repeat(LONG_LINE + 8192));
    assert_eq!(printed(text.as_bytes(), 8192, false).1, End::Cut);
    let mut lines = Lines {
        last_is_end: true,
        ..Lines::default()
    };
    lines
        .take(&vec![b'x'; LONG_LINE + 1], &mut Vec::new())
        .expect("print");
    assert!(!lines.last_is_end);
}

#[test]
fn a_whole_log_is_whole() {
    let text = format!("a\n{END_LINE}\n");
    assert_eq!(
        printed(text.as_bytes(), 3, false),
        (text.clone(), End::Whole)
    );
    // A failure after the last line changes nothing.
    assert_eq!(printed(text.as_bytes(), 3, true).1, End::Whole);
}

#[test]
fn an_end_line_in_the_middle_is_not_the_end() {
    let text = format!("a\n{END_LINE}\nb\n");
    assert_eq!(printed(text.as_bytes(), 8192, false).1, End::Cut);
    let tail = format!("a\n{END_LINE}\nb");
    assert_eq!(printed(tail.as_bytes(), 8192, false).1, End::Cut);
}

#[test]
fn a_log_without_the_end_line_is_not_complete() {
    for text in ["", "a\n", "== End of report =", "x== End of report ==\n"] {
        assert_eq!(
            printed(text.as_bytes(), 8192, false).1,
            End::Cut,
            "{text:?}"
        );
    }
    assert_eq!(printed(b"a\nb", 8192, true), ("a\nb".to_string(), End::Cut));
}

#[test]
fn a_last_line_without_newline_counts() {
    let text = format!("a\n{END_LINE}");
    assert_eq!(
        printed(text.as_bytes(), 8192, false),
        (text.clone(), End::Whole)
    );
    // After a failure the same line can be a part of a longer one.
    assert_eq!(printed(text.as_bytes(), 8192, true).1, End::Cut);
}

struct Fails(ErrorKind);

impl Write for Fails {
    fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
        Err(self.0.into())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_closed_stdout_is_a_quiet_end() {
    let end = print_log(pieces(b"a\n", 8192, false), Fails(ErrorKind::BrokenPipe));
    assert_eq!(end.expect("quiet"), End::ReaderGone);
    let full = print_log(pieces(b"a\n", 8192, false), Fails(ErrorKind::StorageFull));
    assert!(full.is_err());
}
