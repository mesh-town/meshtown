//! Replies that come 300 ms after the frames: one source writes to 20 destinations, 12 ms apart.

use super::*;
use tokio::sync::mpsc::unbounded_channel as channel;

const FRAMES: usize = 20;
const GATEWAY_DELAY: Duration = Duration::from_millis(300);

struct SlowRouter;

impl SessionRouter for SlowRouter {
    fn credentials(&self, _src: SocketAddr, _proto: Proto) -> Option<UserKey> {
        std::thread::sleep(Duration::from_millis(15));
        None
    }
}

async fn run(router: Arc<dyn SessionRouter>) {
    let _ = env_logger::Builder::new()
        .filter_module("tun2proxy::udpgw_hub", log::LevelFilter::Debug)
        .is_test(true)
        .try_init();
    let mut rig = Rig::start(|_| {}, router).await;
    let (seen, mut frames) = channel::<u16>();
    rig.send(5000, [192, 0, 2, 1], 7, b"x");
    let conn = rig.accept().await;
    let (mut read, mut write) = conn.into_split();
    let (out, mut queue) = channel::<Vec<u8>>();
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
        loop {
            let Ok(Ok(packet)) = timeout(Duration::from_secs(5), Packet::retrieve_from_async_stream(&mut read)).await else {
                break;
            };
            let id = packet.header.conn_id;
            let _ = seen.send(id);
            let answer = Packet::new(UdpgwHeader::new(UdpFlag::DATA, id), packet.address, b"late");
            let out = out.clone();
            #[allow(clippy::disallowed_methods)]
            tokio::spawn(async move {
                tokio::time::sleep(GATEWAY_DELAY).await;
                let _ = out.send(Vec::<u8>::from(answer));
            });
        }
    });
    for i in 1..FRAMES as u8 {
        tokio::time::sleep(Duration::from_millis(12)).await;
        rig.send(5000, [192, 0, 2, i + 1], 7, b"x");
    }
    let mut replies = 0;
    let mut conn_ids = Vec::new();
    while let Ok(Some(id)) = timeout(WAIT, frames.recv()).await {
        conn_ids.push(id);
        if conn_ids.len() == FRAMES {
            break;
        }
    }
    while replies < FRAMES {
        let Ok(Some(_)) = timeout(Duration::from_secs(2), rig.from_device.recv()).await else {
            break;
        };
        replies += 1;
    }
    assert_eq!(conn_ids.len(), FRAMES, "frames seen by the gateway");
    assert!(conn_ids.iter().all(|id| *id == conn_ids[0]), "conn_id changed: {conn_ids:?}");
    assert_eq!(replies, FRAMES, "replies that reached the device");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn slow_replies_to_many_destinations_arrive() {
    run(Arc::new(crate::router::NoRouter)).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn slow_replies_arrive_with_a_slow_router() {
    run(Arc::new(SlowRouter)).await;
}
