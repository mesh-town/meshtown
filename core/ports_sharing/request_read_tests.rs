//! Tests of reading a request frame: the three versions, cut and long frames, one deadline for the whole frame.

use std::time::Duration;

use tokio::io::{duplex, AsyncWriteExt, DuplexStream};

use super::*;
use crate::ports_sharing::frame::{encode_port_request, encode_site_request};
use crate::ports_sharing::types::Proto;

fn pipe() -> (DuplexStream, BoxRecv) {
    let (writer, reader) = duplex(1024);
    (writer, Box::new(reader))
}

fn site_frame() -> Vec<u8> {
    encode_site_request(&SiteRequest {
        name: "stand".into(),
        port: 80,
    })
}

#[tokio::test]
async fn the_three_versions_are_read() {
    let tcp = PortRequest {
        proto: Proto::Tcp,
        port: 80,
    };
    let udp = PortRequest {
        proto: Proto::Udp,
        port: 53,
    };
    let site = SiteRequest {
        name: "stand".into(),
        port: 80,
    };
    let cases = [
        (encode_port_request(tcp), Request::Port(tcp)),
        (encode_port_request(udp), Request::Port(udp)),
        (site_frame(), Request::Site(site)),
    ];
    for (bytes, want) in cases {
        let (mut writer, mut recv) = pipe();
        writer.write_all(&bytes).await.unwrap();
        assert_eq!(read_request(&mut recv).await, Some(want));
    }
}

#[tokio::test(start_paused = true)]
async fn bad_site_frames_end_at_once() {
    let long = [&[3, 0, 80, 254][..], &[b'a'; 254]].concat();
    let cases: [&[u8]; 3] = [&[3, 0, 80, 0], &long, &[3, 0, 80, 3, b'a']];
    for bytes in cases {
        let (mut writer, mut recv) = pipe();
        writer.write_all(bytes).await.unwrap();
        let start = tokio::time::Instant::now();
        writer.shutdown().await.unwrap();
        assert_eq!(read_request(&mut recv).await, None, "{bytes:?}");
        assert!(start.elapsed() < Duration::from_secs(1));
    }
}

#[tokio::test(start_paused = true)]
async fn a_stalled_site_frame_ends_at_the_deadline() {
    let (mut writer, mut recv) = pipe();
    writer.write_all(&[3, 0, 80, 5, b's']).await.unwrap();
    let start = tokio::time::Instant::now();
    assert_eq!(read_request(&mut recv).await, None);
    assert_eq!(start.elapsed(), REQUEST_TIMEOUT);
}

#[tokio::test(start_paused = true)]
async fn whole_frame_has_one_deadline() {
    // given: a frame whose bytes come one at a time, each before the deadline of its own read
    let (mut writer, mut recv) = pipe();
    let frame = site_frame();
    let start = tokio::time::Instant::now();
    let feeder = crate::node::output::spawn(async move {
        for byte in frame {
            writer.write_all(&[byte]).await.unwrap();
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
        writer
    });
    // when: the frame is read
    let got = read_request(&mut recv).await;
    // then: the read ends at the deadline of the whole frame, not after the last byte
    assert_eq!(got, None);
    assert_eq!(start.elapsed(), REQUEST_TIMEOUT);
    feeder.abort();
}
