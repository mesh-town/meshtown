//! Tests of the server with a clock that moves: the salt memory covers a slow connection.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use portable_atomic::AtomicU64;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use super::Clock;
use crate::shadowsocks::server_test_util::*;
use crate::shadowsocks::test_util::*;
use crate::shadowsocks::*;

const PSK: [u8; KEY_LEN] = [7u8; KEY_LEN];

/// The time of the test and the number of times the server asked for it.
#[derive(Default)]
struct TestClock {
    now: AtomicU64,
    calls: AtomicUsize,
}

impl TestClock {
    fn clock(self: &Arc<Self>) -> Clock {
        let this = self.clone();
        Arc::new(move || {
            let now = this.now.load(Ordering::SeqCst);
            this.calls.fetch_add(1, Ordering::SeqCst);
            now
        })
    }

    fn set(&self, now: u64) {
        self.now.store(now, Ordering::SeqCst);
    }

    async fn wait_for_calls(&self, calls: usize) {
        let wait = async {
            while self.calls.load(Ordering::SeqCst) < calls {
                tokio::time::sleep(Duration::from_millis(10)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(5), wait)
            .await
            .expect("the server asked for the time");
    }
}

/// A request with the payload `ping`, made at `time`.
fn request_at(salt: u8, time: u64) -> Vec<u8> {
    let header = encode_request_header(&domain("example.test"), 80, 0, b"ping").unwrap();
    build_request(&PSK, &[salt; SALT_LEN], time, &header)
}

/// Send the request and assert that the server accepts it: the echo comes back.
async fn expect_echo(stream: &mut TcpStream, salt: u8, request: &[u8]) {
    stream.write_all(request).await.unwrap();
    let mut bytes = vec![0u8; SALT_LEN + SEALED_FIXED_RESPONSE + 4 + TAG_LEN];
    let read = tokio::time::timeout(Duration::from_secs(5), stream.read_exact(&mut bytes));
    read.await.expect("an answer in time").expect("an answer");
    let (_, data) = open_response(&PSK, &bytes, &[salt; SALT_LEN]).unwrap();
    assert_eq!(data, b"ping");
}

#[tokio::test]
async fn repeated_request_on_a_slow_connection_refused() {
    // given: request A is accepted when the server clock is 30 s behind the phone
    let dir = temp_dir("slow");
    write_keys(&dir, &[("phone", PSK)]);
    let (socks, _rx) = fake_socks(true).await;
    let time = Arc::new(TestClock::default());
    time.set(NOW - MAX_TIME_DIFF);
    let server = start_clocked(&dir, Some(socks), time.clock(), 64);
    let first = request_at(1, NOW);
    let mut one = TcpStream::connect(server.addr).await.unwrap();
    expect_echo(&mut one, 1, &first).await;
    // a second connection opens and stays silent
    time.set(NOW + MAX_TIME_DIFF);
    let mut slow = TcpStream::connect(server.addr).await.unwrap();
    time.wait_for_calls(2).await;
    // another request comes later and cleans the salt memory
    time.set(NOW + 40);
    let mut other = TcpStream::connect(server.addr).await.unwrap();
    expect_echo(&mut other, 2, &request_at(2, NOW + 40)).await;

    // when: the silent connection sends request A again
    slow.write_all(&first).await.unwrap();

    // then
    expect_no_bytes(&mut slow).await;
}
