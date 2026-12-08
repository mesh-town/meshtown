//! A flow that waits for its route longer than `udp_timeout` must still get both frames and both replies.

use super::*;
use std::collections::BTreeMap;
use tokio::sync::mpsc::unbounded_channel as channel;

const FLOWS: u8 = 12;
const ROUTE_DELAY: Duration = Duration::from_millis(150);

struct BlockingRouter;

impl SessionRouter for BlockingRouter {
    fn credentials(&self, _src: SocketAddr, _proto: Proto) -> Option<UserKey> {
        std::thread::sleep(ROUTE_DELAY);
        None
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn flow_waiting_for_its_route_keeps_both_frames() {
    let _ = env_logger::Builder::new()
        .filter_module("tun2proxy", log::LevelFilter::Debug)
        .is_test(true)
        .try_init();
    let mut rig = Rig::start(|args| args.udp_timeout = 1, Arc::new(BlockingRouter)).await;
    for i in 1..=FLOWS {
        rig.send(5000, [192, 0, 2, i], 7, b"first");
    }
    let conn = rig.accept().await;
    let (mut read, mut write) = conn.into_split();
    let (out, mut queue) = channel::<Vec<u8>>();
    let (seen, mut frames) = channel::<(u16, Option<Address>)>();
    #[allow(clippy::disallowed_methods)]
    tokio::spawn(async move {
        while let Some(bytes) = queue.recv().await {
            if write.write_all(&bytes).await.is_err() {
                break;
            }
        }
    });
    #[allow(clippy::disallowed_methods)]
    tokio::spawn(async move {
        while let Ok(Ok(packet)) = timeout(Duration::from_secs(8), Packet::retrieve_from_async_stream(&mut read)).await {
            let id = packet.header.conn_id;
            let _ = seen.send((id, packet.address.clone()));
            let answer = Packet::new(UdpgwHeader::new(UdpFlag::DATA, id), packet.address, b"pong");
            let _ = out.send(Vec::<u8>::from(answer));
        }
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    for i in 1..=FLOWS {
        rig.send(5000, [192, 0, 2, i], 7, b"second");
    }
    let mut at_gateway: BTreeMap<u8, usize> = BTreeMap::new();
    let mut ids = Vec::new();
    while let Ok(Some((id, address))) = timeout(Duration::from_secs(4), frames.recv()).await {
        ids.push(id);
        if let Some(Address::SocketAddress(SocketAddr::V4(a))) = address {
            *at_gateway.entry(a.ip().octets()[3]).or_default() += 1;
        }
    }
    let mut at_device: BTreeMap<u8, usize> = BTreeMap::new();
    while let Ok(Some(bytes)) = timeout(Duration::from_millis(500), rig.from_device.recv()).await {
        let sliced = SlicedPacket::from_ip(&bytes).unwrap();
        if let Some(NetSlice::Ipv4(ip)) = &sliced.net {
            *at_device.entry(ip.header().source_addr().octets()[3]).or_default() += 1;
        }
    }
    for i in 1..=FLOWS {
        eprintln!(
            "flow {i}: gateway frames {}, device replies {}",
            at_gateway.get(&i).unwrap_or(&0),
            at_device.get(&i).unwrap_or(&0)
        );
    }
    let bad: Vec<u8> = (1..=FLOWS)
        .filter(|i| at_gateway.get(i) != Some(&2) || at_device.get(i) != Some(&2))
        .collect();
    assert!(
        bad.is_empty(),
        "flows without both frames and both replies: {bad:?}; conn_ids {ids:?}"
    );
}
