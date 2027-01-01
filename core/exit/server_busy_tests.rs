//! Tests of the refusal of a stream that got no place (`refuse_busy` in `server.rs`): the log line, and the
//! short reply followed by the read of the request frame. The streams are two pipes (`duplex`).

use super::*;
use crate::exit::frame::encode_exit_request;
use crate::exit::request_read::DISCARD_TIMEOUT;
use crate::exit::ExitLimits;
use crate::transport::net::facade::test_support::pid;
use std::time::Duration;
use tokio::io::{duplex, AsyncReadExt, DuplexStream};
use tokio::time::{timeout, Instant};

mod refuse_busy_stream {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn a_refused_request_is_read_to_its_end() {
        // given: a refusal under way and a client that has not written its request yet
        let (mut client_send, mut client_recv, refusal) = refused();
        let start = Instant::now();

        // when: the client reads the reply, then writes its frame 500 ms later
        let reply = read_to_end_within_limit(&mut client_recv).await;
        let reply_at = start.elapsed();
        tokio::time::sleep(Duration::from_millis(500)).await;
        let frame = encode_exit_request("site.test", 80).expect("the frame encodes");
        let written = client_send.write_all(&frame).await;

        // then: the reply came at once, the frame was taken, and the refusal ends with it
        assert_eq!(reply, [EXIT_PROTOCOL_VERSION]);
        assert_eq!(reply_at, Duration::ZERO);
        written.expect("the frame is written");
        ended_within_limit(refusal).await;
        assert_eq!(start.elapsed(), Duration::from_millis(500));
    }

    #[tokio::test(start_paused = true)]
    async fn a_refused_silent_stream_ends_at_the_discard_deadline() {
        // given: a refusal under way and a client that never writes
        let (_client_send, _client_recv, refusal) = refused();
        let start = Instant::now();

        // when: the refusal runs to its end
        ended_within_limit(refusal).await;

        // then: it ended at the deadline
        assert_eq!(start.elapsed(), DISCARD_TIMEOUT);
    }

    /// `refuse_busy` running in its own task, with the client ends of its two streams.
    fn refused() -> (
        DuplexStream,
        DuplexStream,
        tokio::task::JoinHandle<Result<()>>,
    ) {
        let limits = ExitLimits::fixed(1);
        let now = std::time::Instant::now();
        let _only_place = limits.try_admit(pid(9), now).expect("the only place");
        let Err(busy) = limits.try_admit(pid(1), now) else {
            panic!("no place left");
        };
        let (client_send, exit_recv) = duplex(1024);
        let (exit_send, client_recv) = duplex(1024);
        let refusal = crate::node::output::spawn(async move {
            let mut send: BoxSend = Box::new(exit_send);
            let mut recv: BoxRecv = Box::new(exit_recv);
            refuse_busy(&mut send, &mut recv, &pid(1), &limits, busy).await
        });
        (client_send, client_recv, refusal)
    }

    async fn read_to_end_within_limit(recv: &mut DuplexStream) -> Vec<u8> {
        let mut reply = Vec::new();
        timeout(Duration::from_secs(60), recv.read_to_end(&mut reply))
            .await
            .expect("the end of the stream")
            .expect("the reply");
        reply
    }

    async fn ended_within_limit(refusal: tokio::task::JoinHandle<Result<()>>) {
        timeout(Duration::from_secs(60), refusal)
            .await
            .expect("the refusal ends by itself")
            .expect("the task did not panic")
            .expect("the reply was sent");
    }
}

mod busy_text {
    use super::*;

    #[test]
    fn busy_line_text_has_no_tail_when_nothing_was_held() {
        let text = busy_line_text(&pid(1), "busy: 1 streams open, limit 1", 0);
        assert!(text.ends_with(": busy: 1 streams open, limit 1"), "{text}");
    }

    #[test]
    fn busy_line_text_names_the_count() {
        let text = busy_line_text(&pid(1), "busy: 1 streams open, limit 1", 3);
        assert!(text.ends_with("limit 1 (+3 refused, not logged)"), "{text}");
    }
}
