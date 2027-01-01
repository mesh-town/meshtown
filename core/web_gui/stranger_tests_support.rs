//! A program on the page port that does not know the token. It records all bytes that it receives.

use std::io::{Read, Write};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// A proof of the wrong value, and the replies of a server that is not the node.
pub(crate) const STRANGER_ANSWERS: [&str; 4] = [
    "HTTP/1.1 200 OK\r\nContent-Length: 76\r\n\r\n{\"proof\":\"0000000000000000000000000000000000000000000000000000000000000000\"}",
    "HTTP/1.1 401 Unauthorized\r\nContent-Length: 2\r\n\r\n{}",
    "HTTP/1.1 404 Not Found\r\nContent-Length: 2\r\n\r\n{}",
    "HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}",
];

pub(crate) struct Stranger {
    pub(crate) port: u16,
    seen: Arc<Mutex<Vec<u8>>>,
    ended: Arc<Mutex<usize>>,
    accepted: Arc<Mutex<usize>>,
}

impl Stranger {
    pub(crate) fn start(answer: &'static str) -> Stranger {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let stranger = Stranger {
            port,
            seen: Arc::default(),
            ended: Arc::default(),
            accepted: Arc::default(),
        };
        let (seen, ended, accepted) = (
            stranger.seen.clone(),
            stranger.ended.clone(),
            stranger.accepted.clone(),
        );
        std::thread::spawn(move || {
            for mut conn in listener.incoming().map_while(Result::ok) {
                *accepted.lock().unwrap() += 1;
                let (seen, ended) = (seen.clone(), ended.clone());
                std::thread::spawn(move || {
                    serve(&mut conn, answer, &seen);
                    *ended.lock().unwrap() += 1;
                });
            }
        });
        stranger
    }

    /// The number of connections that it has accepted.
    #[cfg_attr(not(feature = "gui"), allow(dead_code))]
    pub(crate) fn connections(&self) -> usize {
        *self.accepted.lock().unwrap()
    }

    /// Whether the text arrived. Waits until the caller has closed every connection.
    pub(crate) fn saw(&self, text: &str) -> bool {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while *self.ended.lock().unwrap() < *self.accepted.lock().unwrap() {
            assert!(
                std::time::Instant::now() < deadline,
                "a connection stays open"
            );
            std::thread::sleep(Duration::from_millis(5));
        }
        let seen = self.seen.lock().unwrap();
        String::from_utf8_lossy(&seen).contains(text)
    }
}

/// Answers the first bytes, then reads until the caller closes the connection.
fn serve(conn: &mut std::net::TcpStream, answer: &str, seen: &Mutex<Vec<u8>>) {
    let _ = conn.set_read_timeout(Some(Duration::from_secs(3)));
    let mut part = [0u8; 4096];
    let mut answered = false;
    while let Ok(n @ 1..) = conn.read(&mut part) {
        seen.lock().unwrap().extend_from_slice(&part[..n]);
        if !answered {
            let _ = conn.write_all(answer.as_bytes());
            let _ = conn.shutdown(std::net::Shutdown::Write);
            answered = true;
        }
    }
}
