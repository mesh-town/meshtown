//! Tests of `run_swarm_events`: counting peers by topic events, the report of `hello` authors,
//! subscriber lag and the end of the event stream. No network — a `broadcast` channel and the task itself; waits are up to `STEP`, no blind pauses.

use super::{run_swarm_events, shown_message, MAX_SHOWN_CHARS};
use crate::members::hello::hello_text;
use crate::node::output::{log_page, short_peer_id};
use crate::transport::net::contract::{pid, STEP};
use crate::transport::net::SwarmEvent;
use bytes::Bytes;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::{broadcast, mpsc};
use tokio::task::JoinHandle;

/// Polling period of the counter in waits.
const POLL: Duration = Duration::from_millis(5);

mod neighbor_counter {
    use super::*;

    mod up_and_down {
        use super::*;

        #[tokio::test]
        async fn counts_neighbors_up_and_down() {
            // given: the task is started, no peers
            let swarm = setup(Opts::default());
            // when: node a came up, node b came up, node a went down
            swarm.when_events([up(1), up(2), down(1)]);
            // then: one peer remains
            assert_eq!(
                swarm.then_final_neighbors().await,
                1,
                "after Up a, Up b, Down a one peer must remain"
            );
        }
    }

    mod repeated_up {
        use super::*;

        #[tokio::test]
        async fn repeated_up_counts_once() {
            // given: the task is started, no peers
            let swarm = setup(Opts::default());
            // when: Up of the same node came twice
            swarm.when_events([up(1), up(1)]);
            // then: one peer — counted by the set of nodes, not by the number of events
            assert_eq!(
                swarm.then_final_neighbors().await,
                1,
                "a repeated Up of the same node must not increase the count"
            );
        }
    }
}

mod hello_authors {
    use super::*;

    #[tokio::test]
    async fn hello_is_reported_with_its_author_not_the_carrier() {
        // given: the task is started
        let mut swarm = setup(Opts::default());
        // when: node 2 carries the hello of node 1
        swarm.when_events([received(2, hello_text(pid(1), 4))]);
        // then: the author is reported
        let heard = tokio::time::timeout(STEP, swarm.heard.recv()).await;
        assert_eq!(heard.expect("in time"), Some(short_peer_id(&pid(1))));
    }

    #[tokio::test]
    async fn long_hello_is_still_read_in_full() {
        // given: a hello that the log cuts
        let mut swarm = setup(Opts::default());
        let hello = format!("{}{}", hello_text(pid(1), 4), "0".repeat(MAX_SHOWN_CHARS));
        // when
        swarm.when_events([received(2, hello)]);
        // then
        let heard = tokio::time::timeout(STEP, swarm.heard.recv()).await;
        assert_eq!(heard.expect("in time"), Some(short_peer_id(&pid(1))));
    }

    #[test]
    fn long_message_is_cut_for_the_log() {
        let exact = "\u{e9}".repeat(MAX_SHOWN_CHARS);
        assert_eq!(shown_message(exact.as_bytes()), exact);
        let long = format!("{exact}tail");
        assert_eq!(shown_message(long.as_bytes()), format!("{exact}\u{2026}"));
    }

    #[tokio::test]
    async fn a_long_topic_message_is_cut_in_the_log() {
        // given: the task is started
        let mut swarm = setup(Opts::default());
        // when: a message one character over the limit comes, then the stream ends
        swarm.when_events([received(2, "x".repeat(MAX_SHOWN_CHARS + 1))]);
        swarm.when_sender_dropped();
        swarm.then_task_ends().await;
        // then: the log has the cut text
        let cut = "x".repeat(MAX_SHOWN_CHARS);
        let want = format!("message from {}: {cut}\u{2026}", short_peer_id(&pid(2)));
        let lines = log_page(0, 2000).lines;
        assert!(lines.iter().any(|l| l.text == want), "no cut line");
    }

    #[tokio::test]
    async fn other_message_is_not_reported() {
        // given: the task is started
        let mut swarm = setup(Opts::default());
        // when: a message that is no hello comes, then the stream ends
        swarm.when_events([received(2, "something else".to_string())]);
        swarm.when_sender_dropped();
        swarm.then_task_ends().await;
        // then: nothing was reported
        assert_eq!(swarm.heard.recv().await, None);
    }

    #[tokio::test]
    async fn full_channel_does_not_stop_the_task() {
        // given: a channel for one id that nobody reads
        let swarm = setup(Opts {
            heard_capacity: 1,
            ..Opts::default()
        });
        // when: two hellos and then a new neighbor arrive
        swarm.when_events([
            received(2, hello_text(pid(1), 1)),
            received(2, hello_text(pid(3), 1)),
            up(4),
        ]);
        // then: the task passed both hellos and handled the neighbor
        assert_eq!(swarm.then_final_neighbors().await, 1);
    }
}

mod lagged_receiver {
    use super::*;

    #[tokio::test]
    async fn lagged_receiver_keeps_running() {
        // given: a channel of capacity 1, three events in it before the task starts — the first read sees the lag
        let swarm = setup(Opts {
            capacity: 1,
            queued: vec![up(1), up(2), up(3)],
            ..Opts::default()
        });
        // when: the task survived the lag and reached the surviving event (count at least 1)
        let before = swarm.when_neighbors_at_least(1).await;
        // then: the task is alive and keeps reading — a new peer is added to the count
        swarm.then_still_running();
        swarm.when_events([up(4)]);
        assert_eq!(
            swarm.then_final_neighbors().await,
            before + 1,
            "after the lag the task must handle the next Up"
        );
    }
}

mod end_of_stream {
    use super::*;

    mod closed_event {
        use super::*;

        #[tokio::test]
        async fn closed_event_stops_loop() {
            // given: the task is started, the channel sender is alive
            let mut swarm = setup(Opts::default());
            // when: a Closed event came
            swarm.when_events([SwarmEvent::Closed("x".to_string())]);
            // then: the task ended within STEP though the channel is not closed
            swarm.then_task_ends().await;
        }
    }

    mod sender_dropped {
        use super::*;

        #[tokio::test]
        async fn sender_drop_stops_loop() {
            // given: the task is started
            let mut swarm = setup(Opts::default());
            // when: the channel sender was dropped
            swarm.when_sender_dropped();
            // then: the task ended within STEP
            swarm.then_task_ends().await;
        }
    }
}

/// Test preconditions: the channel capacity and the events queued in it before the task starts.
struct Opts {
    capacity: usize,
    queued: Vec<SwarmEvent>,
    heard_capacity: usize,
}

impl Default for Opts {
    fn default() -> Self {
        Opts {
            capacity: 16,
            queued: Vec::new(),
            heard_capacity: 16,
        }
    }
}

/// The `run_swarm_events` task on an event channel and its peer counter.
struct Swarm {
    tx: Option<broadcast::Sender<SwarmEvent>>,
    neighbors: Arc<AtomicUsize>,
    task: JoinHandle<()>,
    heard: mpsc::Receiver<String>,
}

/// A channel of the needed capacity, events from `opts.queued` are sent before the task starts, then the task is started.
fn setup(opts: Opts) -> Swarm {
    let (tx, rx) = broadcast::channel::<SwarmEvent>(opts.capacity);
    for event in opts.queued {
        tx.send(event)
            .expect("receiver is alive until handed to the task");
    }
    let neighbors = Arc::new(AtomicUsize::new(0));
    let (heard_tx, heard) = mpsc::channel(opts.heard_capacity);
    let task = crate::node::output::spawn(run_swarm_events(rx, neighbors.clone(), heard_tx));
    Swarm {
        tx: Some(tx),
        neighbors,
        task,
        heard,
    }
}

impl Swarm {
    fn when_events(&self, events: impl IntoIterator<Item = SwarmEvent>) {
        let tx = self.tx.as_ref().expect("sender already dropped");
        for event in events {
            tx.send(event).expect("the task still holds the receiver");
        }
    }

    fn when_sender_dropped(&mut self) {
        self.tx = None;
    }

    /// Waits up to `STEP` until the counter is at least `n`; returns its value.
    async fn when_neighbors_at_least(&self, n: usize) -> usize {
        let polling = async {
            loop {
                let now = self.neighbors.load(Ordering::Relaxed);
                if now >= n {
                    return now;
                }
                tokio::time::sleep(POLL).await;
            }
        };
        match tokio::time::timeout(STEP, polling).await {
            Ok(now) => now,
            Err(_) => panic!("peer counter did not reach {n} within {STEP:?}"),
        }
    }

    fn then_still_running(&self) {
        assert!(!self.task.is_finished(), "the task ended too early");
    }

    /// The task ends by itself within `STEP` (a task panic is also a failure).
    async fn then_task_ends(&mut self) {
        match tokio::time::timeout(STEP, &mut self.task).await {
            Ok(Ok(())) => {}
            Ok(Err(e)) => panic!("the task panicked: {e}"),
            Err(_) => panic!("the task did not end within {STEP:?}"),
        }
    }

    /// Drops the sender and waits for the task to end: by then all sent events are parsed.
    async fn then_final_neighbors(mut self) -> usize {
        self.when_sender_dropped();
        self.then_task_ends().await;
        self.neighbors.load(Ordering::Relaxed)
    }
}

fn up(seed: u8) -> SwarmEvent {
    SwarmEvent::NeighborUp(pid(seed))
}

fn down(seed: u8) -> SwarmEvent {
    SwarmEvent::NeighborDown(pid(seed))
}

fn received(carrier: u8, text: String) -> SwarmEvent {
    SwarmEvent::Received {
        from: pid(carrier),
        msg: Bytes::from(text),
    }
}
