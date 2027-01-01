//! The first input line decides the start: only `open` with a loopback address starts the window.

use std::io::Write;
use std::process::{Command, Stdio};

#[test]
fn bad_first_line_exits_2() {
    let inputs = [
        "",
        "show\n",
        "proven\n",
        "open https://example.org/?token=SECRET\n",
        "open http://127.0.0.1:7777@evil.example/\n",
    ];
    for input in inputs {
        let mut child = Command::new(env!("CARGO_BIN_EXE_meshtown-window"))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(2), "input {input:?}");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !stderr.contains("SECRET"),
            "stderr leaks the token: {stderr}"
        );
    }
}
