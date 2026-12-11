//! Tests for `latest_release.rs`: the tag parser, the request over a stream and the cache terms.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::*;

fn body_with(tag: &str) -> String {
    format!(r#"{{"tag_name":{tag},"assets":[]}}"#)
}

#[test]
fn parse_tag_reads_tag_name() {
    let good = body_with(r#""v0.3.612""#);
    assert_eq!(parse_tag(good.as_bytes()), Some("v0.3.612".to_string()));
    let long = format!("\"{}\"", "1".repeat(33));
    let bad = [
        r#"{"assets":[]}"#.to_string(),
        body_with("612"),
        body_with(r#""""#),
        body_with(&long),
        body_with(r#""v1.2.3; x""#),
        body_with(r#""latest""#),
    ];
    for body in bad {
        assert_eq!(parse_tag(body.as_bytes()), None, "{body}");
    }
}

/// Plays GitHub on the other end of a stream: reads the request, sends `status` and `body`.
async fn serve(
    status: u16,
    body: String,
) -> (tokio::io::DuplexStream, tokio::task::JoinHandle<String>) {
    let (client, mut server) = tokio::io::duplex(4096);
    let task = crate::node::output::spawn(async move {
        let mut head = Vec::new();
        let mut buf = [0u8; 512];
        while !head.windows(4).any(|w| w == b"\r\n\r\n") {
            let n = server.read(&mut buf).await.unwrap();
            head.extend_from_slice(&buf[..n]);
        }
        let reply = format!(
            "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        server.write_all(reply.as_bytes()).await.unwrap();
        server.shutdown().await.unwrap();
        String::from_utf8(head).unwrap()
    });
    (client, task)
}

#[tokio::test]
async fn fetch_over_a_stream_sends_the_request_and_reads_a_long_body() {
    let pad = "x".repeat(120 * 1024);
    let body = format!(r#"{{"tag_name":"v0.3.612","pad":"{pad}"}}"#);
    let (mut client, task) = serve(200, body).await;
    assert_eq!(fetch_over(&mut client).await, Some("v0.3.612".to_string()));
    let head = task.await.unwrap();
    assert!(head.starts_with("GET /repos/mesh-town/meshtown-dist/releases/latest "));
    assert!(head.contains("Host: api.github.com\r\n"));
    assert!(head.contains("Accept: application/vnd.github+json\r\n"));
    assert!(head.contains("User-Agent: meshtown/"));
}

#[tokio::test]
async fn fetch_over_a_stream_non_200_is_none() {
    for status in [403, 404] {
        let (mut client, _task) = serve(status, body_with(r#""v0.3.612""#)).await;
        assert_eq!(fetch_over(&mut client).await, None, "{status}");
    }
}

#[test]
fn release_url_matches_the_page() {
    let page = include_str!(concat!("ui/vue/src/ho", "me/update-texts.ts"));
    assert!(page.contains(&format!("https://{HOST}{PATH}")));
}

/// A cache whose requests give `results` in turn (`None` when they run out) and are counted.
fn counted(results: Vec<Option<&str>>) -> (ReleaseCache, Arc<AtomicUsize>) {
    let queue: Arc<Mutex<VecDeque<Option<String>>>> = Arc::new(Mutex::new(
        results.into_iter().map(|r| r.map(str::to_string)).collect(),
    ));
    let runs = Arc::new(AtomicUsize::new(0));
    let counter = runs.clone();
    let fetcher: Fetcher = Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
        let next = queue.lock().unwrap().pop_front().flatten();
        Box::pin(async move { next })
    });
    (ReleaseCache::with_fetcher(fetcher), runs)
}

async fn settle() {
    for _ in 0..20 {
        tokio::task::yield_now().await;
    }
}

#[tokio::test]
async fn first_answer_is_empty_and_starts_one_fetch() {
    let (cache, runs) = counted(vec![Some("v9.9.9")]);
    let t0 = Instant::now();
    assert_eq!(cache.answer(t0), None);
    assert_eq!(cache.answer(t0), None);
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    settle().await;
    assert_eq!(cache.answer(t0), Some("v9.9.9".to_string()));
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn fresh_tag_is_kept_for_six_hours() {
    let (cache, runs) = counted(vec![Some("v9.9.9"), Some("v9.9.10")]);
    let t0 = Instant::now();
    cache.answer(t0);
    settle().await;
    let before = t0 + Duration::from_secs(5 * 3600 + 59 * 60);
    assert_eq!(cache.answer(before), Some("v9.9.9".to_string()));
    assert_eq!(runs.load(Ordering::SeqCst), 1);
    let six_hours = t0 + Duration::from_secs(6 * 3600);
    assert_eq!(cache.answer(six_hours), Some("v9.9.9".to_string()));
    assert_eq!(runs.load(Ordering::SeqCst), 2);
    settle().await;
    assert_eq!(cache.answer(six_hours), Some("v9.9.10".to_string()));
}

#[tokio::test]
async fn failure_is_retried_after_ten_minutes() {
    let (cache, runs) = counted(vec![Some("v9.9.9"), None, None]);
    let t0 = Instant::now();
    cache.answer(t0);
    settle().await;
    let t1 = t0 + Duration::from_secs(6 * 3600);
    cache.answer(t1);
    settle().await;
    assert_eq!(runs.load(Ordering::SeqCst), 2);
    let early = t1 + Duration::from_secs(9 * 60);
    assert_eq!(cache.answer(early), Some("v9.9.9".to_string()));
    assert_eq!(runs.load(Ordering::SeqCst), 2);
    assert_eq!(
        cache.answer(t1 + Duration::from_secs(10 * 60)),
        Some("v9.9.9".to_string())
    );
    assert_eq!(runs.load(Ordering::SeqCst), 3);
}

#[tokio::test]
async fn a_hung_fetch_blocks_the_next_one() {
    let runs = Arc::new(AtomicUsize::new(0));
    let counter = runs.clone();
    let fetcher: Fetcher = Arc::new(move || {
        counter.fetch_add(1, Ordering::SeqCst);
        Box::pin(std::future::pending())
    });
    let cache = ReleaseCache::with_fetcher(fetcher);
    let t0 = Instant::now();
    assert_eq!(cache.answer(t0), None);
    settle().await;
    assert_eq!(cache.answer(t0 + Duration::from_secs(11 * 60)), None);
    assert_eq!(cache.answer(t0 + Duration::from_secs(7 * 3600)), None);
    assert_eq!(runs.load(Ordering::SeqCst), 1);
}
