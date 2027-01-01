//! Tests of `request_read.rs`: the request frame is read whole or the result is `Err(())`, and the whole frame
//! has one deadline. The stream is ready-made bytes and an end (`Cursor`) or a pipe that stays open (`duplex`);
//! the handler on the mem stack is in `server_service_tests.rs`.

use tokio::io::{duplex, AsyncWriteExt, DuplexStream};
use tokio::time::Instant;

use super::*;
use crate::exit::frame::{encode_exit_request, EXIT_PROTOCOL_VERSION};
use crate::transport::net::facade::test_support::pid;

mod read_request_raw_frame {
    use super::*;

    #[tokio::test]
    async fn empty_stream_is_err() {
        assert_eq!(raw_of(&[]).await, Err(()));
    }

    #[tokio::test]
    async fn cut_inside_head_is_err() {
        assert_eq!(
            raw_of(&[EXIT_PROTOCOL_VERSION]).await,
            Err(()),
            "truncated at 1 byte"
        );
    }

    #[tokio::test]
    async fn cut_after_head_is_err() {
        assert_eq!(
            raw_of(&[EXIT_PROTOCOL_VERSION, 5]).await,
            Err(()),
            "the header is there, the name and port are not"
        );
    }

    #[tokio::test]
    async fn full_frame_is_returned_as_is() {
        let frame = request("example.com", 443);

        assert_eq!(raw_of(&frame).await, Ok(frame));
    }
}

mod read_request_deadline {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_stalled_request_ends_at_the_deadline() {
        // given: half a frame in a stream that stays open
        let (mut writer, mut recv) = pipe();
        let frame = request("example.com", 443);
        writer.write_all(&frame[..frame.len() / 2]).await.unwrap();
        let start = Instant::now();

        // when: the frame is read
        let got = read_within_limit(&mut recv).await;

        // then: the read ends at the deadline
        assert_eq!(got, None);
        assert_eq!(start.elapsed(), REQUEST_TIMEOUT);
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_request_has_one_deadline() {
        // given: a frame whose bytes come one per second, each before a deadline of its own
        let (mut writer, mut recv) = pipe();
        let frame = request("example.com", 443);
        let start = Instant::now();
        let feeder = crate::node::output::spawn(async move {
            for byte in frame {
                writer.write_all(&[byte]).await.unwrap();
                tokio::time::sleep(Duration::from_secs(1)).await;
            }
            writer
        });

        // when: the frame is read
        let got = read_within_limit(&mut recv).await;

        // then: the read ends at the deadline of the whole frame, not after the last byte
        assert_eq!(got, None);
        assert_eq!(start.elapsed(), REQUEST_TIMEOUT);
        feeder.abort();
    }

    #[tokio::test(start_paused = true)]
    async fn a_request_finished_before_the_deadline_is_read() {
        // given: the first half of a frame now and the second half 4 s later
        let (mut writer, mut recv) = pipe();
        let frame = request("example.com", 443);
        let feeder = crate::node::output::spawn(async move {
            let (head, tail) = frame.split_at(frame.len() / 2);
            writer.write_all(head).await.unwrap();
            tokio::time::sleep(Duration::from_secs(4)).await;
            writer.write_all(tail).await.unwrap();
            writer
        });

        // when: the frame is read
        let got = read_within_limit(&mut recv).await;

        // then: the whole request
        assert_eq!(got, Some(("example.com".to_string(), 443)));
        feeder.abort();
    }

    /// `read_request` under a limit far above its own deadline, so a read without a deadline fails the test.
    async fn read_within_limit(recv: &mut BoxRecv) -> Option<(String, u16)> {
        timeout(Duration::from_secs(60), read_request(&pid(1), recv))
            .await
            .expect("the read ends by itself")
    }

    fn pipe() -> (DuplexStream, BoxRecv) {
        let (writer, reader) = duplex(1024);
        (writer, Box::new(reader))
    }
}

/// Frame bytes as `read_request_raw` parses them: the stream is ready-made bytes and an end.
async fn raw_of(bytes: &[u8]) -> std::result::Result<Vec<u8>, ()> {
    let mut recv: BoxRecv = Box::new(std::io::Cursor::new(bytes.to_vec()));
    read_request_raw(&mut recv).await
}

/// A request frame `[EXIT_PROTOCOL_VERSION, name length, name, port]` — the same one `ask_exit_to_connect` sends.
fn request(domain: &str, port: u16) -> Vec<u8> {
    encode_exit_request(domain, port).expect("the frame encodes")
}
