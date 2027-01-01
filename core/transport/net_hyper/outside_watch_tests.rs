use super::follow_outside;
use crate::transport::net::beat_wait::BeatWait;
use crate::transport::net::idle::IdleSwitch;
use crate::transport::net::outside_addr::OutsideAddr;
use std::collections::VecDeque;
use std::future::{pending, Future};
use std::net::Ipv4Addr;
use std::pin::Pin;
use std::time::Duration;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::{timeout, Instant};

type Answer = Result<Option<Ipv4Addr>, ()>;

const FIRST: Ipv4Addr = Ipv4Addr::new(45, 67, 89, 10);
const SECOND: Ipv4Addr = Ipv4Addr::new(45, 67, 89, 11);

struct Watch {
    store: &'static OutsideAddr,
    /// The time of each question.
    asked: mpsc::UnboundedReceiver<Instant>,
    close: watch::Sender<bool>,
    task: JoinHandle<()>,
}

impl Watch {
    /// A watch that gets `answers` in turn; a question after the last one gets no end.
    fn start(idle: &IdleSwitch, answers: Vec<Answer>) -> Watch {
        let store: &'static OutsideAddr = Box::leak(Box::new(OutsideAddr::new()));
        let (tell, asked) = mpsc::unbounded_channel();
        let (close, closed) = watch::channel(false);
        let mut answers = VecDeque::from(answers);
        let read = move || {
            tell.send(Instant::now()).expect("the test listens");
            let next = answers.pop_front();
            let answer: Pin<Box<dyn Future<Output = Answer> + Send>> = Box::pin(async move {
                match next {
                    Some(answer) => answer,
                    None => pending().await,
                }
            });
            answer
        };
        let task =
            crate::node::output::spawn(follow_outside(read, store, BeatWait::new(idle), closed));
        Watch {
            store,
            asked,
            close,
            task,
        }
    }

    async fn next_question(&mut self) -> Instant {
        timeout(Duration::from_secs(600), self.asked.recv())
            .await
            .expect("no next question")
            .expect("the watch ended")
    }

    async fn ends_with_the_close(self) {
        self.close.send(true).expect("the watch listens");
        timeout(Duration::from_secs(1), self.task)
            .await
            .expect("the watch did not end")
            .expect("the watch failed");
    }
}

#[tokio::test(start_paused = true)]
async fn follows_the_address_until_the_close() {
    let idle = IdleSwitch::new();
    let answers = vec![Ok(None), Ok(Some(FIRST)), Err(()), Ok(Some(SECOND))];
    let mut watch = Watch::start(&idle, answers);
    for known in [None, Some(FIRST), Some(FIRST), Some(SECOND)] {
        watch.next_question().await;
        assert_eq!(watch.store.current(), known);
    }
    watch.ends_with_the_close().await;
}

#[tokio::test(start_paused = true)]
async fn asks_often_until_the_address_is_known() {
    let idle = IdleSwitch::new();
    let answers = vec![Ok(None), Ok(Some(FIRST)), Ok(None)];
    let mut watch = Watch::start(&idle, answers);
    let first = watch.next_question().await;
    let second = watch.next_question().await;
    let third = watch.next_question().await;
    assert_eq!((second - first).as_secs(), 5);
    assert_eq!((third - second).as_secs(), 60);
    watch.ends_with_the_close().await;
}

/// While the node is idle, a question goes out on the common beat and not when its own wait ends.
#[tokio::test(start_paused = true)]
async fn the_question_waits_for_the_beat_of_an_idle_node() {
    let idle = IdleSwitch::new();
    idle.set(true);
    let mut watch = Watch::start(&idle, vec![Ok(None), Ok(None)]);
    let first = watch.next_question().await;
    let second = watch.next_question().await;
    assert_eq!((second - first).as_secs(), 20);
    watch.ends_with_the_close().await;
    idle.set(false);
}

#[tokio::test(start_paused = true)]
async fn a_stuck_read_ends_with_the_close() {
    let idle = IdleSwitch::new();
    let mut watch = Watch::start(&idle, Vec::new());
    watch.next_question().await;
    watch.ends_with_the_close().await;
}
