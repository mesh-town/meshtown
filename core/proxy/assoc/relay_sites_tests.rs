//! The relay drops a datagram to a name that is answered over TCP only: a mesh host or a name the guest uses.
//! The first tests run the pump alone with a recording upstream; the last ones run a whole association.

use super::*;
use crate::config::config_file::NetSlotId;
use crate::ports_sharing::sites::UsedSite;
use crate::transport::net::facade::test_support::pid;

mod mesh_host_target {
    use super::*;

    /// given a datagram for a mesh host, when it passes the pump, then it is counted as unroutable and never sent.
    #[tokio::test]
    async fn is_counted_unroutable_and_not_sent() {
        let target = Target::Domain("box.meshtown".to_string());

        let pumped = when_pumped_then_a_sentinel(&target).await;

        assert_eq!(
            pumped.stats.unroutable, 1,
            "the mesh datagram is dropped as unroutable"
        );
        let payloads: Vec<&[u8]> = pumped.sent.iter().map(|p| p.data.as_slice()).collect();
        assert_eq!(
            payloads,
            vec![SENTINEL],
            "only the sentinel reaches the upstream"
        );
    }

    /// given a datagram for a mesh host from one client port, when a datagram follows from another port of the same
    /// client, then the second is accepted: the dropped one did not pin the client port.
    #[tokio::test]
    async fn does_not_pin_the_client_port() {
        let target = Target::Domain("box.meshtown".to_string());

        let pumped = when_pumped_then_a_sentinel(&target).await;

        assert_eq!(pumped.stats.foreign, 0, "the second port is not foreign");
        assert_eq!(
            pumped.pinned,
            Some(pumped.sentinel_sender),
            "the pinned port is the one of the sentinel, not the one of the mesh datagram"
        );
    }
}

/// The directory where `names` are used in the main network.
fn using(names: &[&str]) -> NetDirectory {
    let nets = NetDirectory::default();
    use_names(&nets, names);
    nets
}

fn use_names(nets: &NetDirectory, names: &[&str]) {
    let node = pid(2);
    let list: Vec<UsedSite> = names
        .iter()
        .map(|name| UsedSite {
            name: name.to_string(),
            node,
        })
        .collect();
    nets.set_used_sites(&NetSlotId::main(), &list);
}

/// The data of the packets that reached the upstream.
fn payloads(pumped: &Pumped) -> Vec<&[u8]> {
    pumped.sent.iter().map(|p| p.data.as_slice()).collect()
}

mod used_site_target {
    use super::*;

    /// given a name the guest uses, when its datagram passes the pump, then it is counted as unroutable and only the
    /// sentinel reaches the upstream.
    #[tokio::test]
    async fn assoc_drops_used_name() {
        let target = Target::Domain("stand".to_string());

        let pumped = when_pumped(&target, &using(&["stand"])).await;

        assert_eq!(pumped.stats.unroutable, 1, "dropped as unroutable");
        assert_eq!(payloads(&pumped), vec![SENTINEL]);
    }

    /// given a used name written with capitals or extra dots, then the datagram is dropped as well.
    #[tokio::test]
    async fn name_case_and_extra_dots_are_dropped() {
        for written in ["STAND", "Stand.", "stand.", "stand..", ".stand"] {
            let target = Target::Domain(written.to_string());

            let pumped = when_pumped(&target, &using(&["stand"])).await;

            assert_eq!(pumped.stats.unroutable, 1, "{written} is dropped");
            assert_eq!(payloads(&pumped), vec![SENTINEL], "{written} is not sent");
        }
    }

    /// given a name used in two networks, so that no host is known for it, then its datagram is dropped too.
    #[tokio::test]
    async fn name_used_in_two_networks_is_dropped() {
        let nets = using(&["stand"]);
        let other = UsedSite {
            name: "stand".to_string(),
            node: pid(5),
        };
        nets.set_used_sites(&NetSlotId::parse("abcdef").unwrap(), &[other]);
        let target = Target::Domain("stand".to_string());

        let pumped = when_pumped(&target, &nets).await;

        assert_eq!(pumped.stats.unroutable, 1, "dropped as unroutable");
        assert_eq!(payloads(&pumped), vec![SENTINEL]);
    }
}

mod association {
    use super::*;

    async fn no_frame(rig: &mut Rig) {
        let frame = codec::read_frame(&mut rig.exit_read);
        assert!(timeout(Duration::from_millis(300), frame).await.is_err());
    }

    async fn rig_using(nets: &NetDirectory) -> Rig {
        rig_with_nets(
            "127.0.0.1",
            Duration::from_secs(60),
            pending(),
            nets.clone(),
        )
        .await
    }

    /// given an open association and a used name, when its datagram arrives, then no frame goes to the exit; a
    /// datagram to another name after it still goes.
    #[tokio::test]
    async fn used_name_does_not_reach_the_exit() {
        let nets = using(&["stand"]);
        let mut rig = rig_using(&nets).await;
        let used = Target::Domain("stand".to_string());
        send_datagram(&rig, &used, 443, b"quic").await;
        no_frame(&mut rig).await;
        send_datagram(
            &rig,
            &Target::Domain("plain.example".to_string()),
            443,
            b"ok",
        )
        .await;
        let frame = next_frame(&mut rig).await;
        assert_eq!(frame.data, b"ok");
        assert_eq!(
            frame.target,
            Some(codec::Target::Domain("plain.example".to_string(), 443))
        );
        rig.control.shutdown().await.unwrap();
        assert_eq!(finished(rig).await.unroutable, 1);
    }

    /// given an address, then it is never taken for a used name.
    #[tokio::test]
    async fn address_passes() {
        let mut rig = rig_using(&using(&["192.0.2.7", "stand"])).await;
        send_datagram(&rig, &Target::Ip("192.0.2.7".parse().unwrap()), 53, b"dns").await;
        assert_eq!(next_frame(&mut rig).await.data, b"dns");
    }

    /// given an association that carried a datagram to a name, when the guest starts to use the name, then the next
    /// datagram to it is dropped: the list is read for every datagram, not once at the start.
    #[tokio::test]
    async fn assoc_drops_used_name_after_use() {
        let nets = NetDirectory::default();
        let mut rig = rig_using(&nets).await;
        let name = Target::Domain("stand".to_string());
        send_datagram(&rig, &name, 443, b"before").await;
        assert_eq!(next_frame(&mut rig).await.data, b"before");
        use_names(&nets, &["stand"]);
        send_datagram(&rig, &name, 443, b"after").await;
        no_frame(&mut rig).await;
        use_names(&nets, &[]);
        send_datagram(&rig, &name, 443, b"again").await;
        assert_eq!(next_frame(&mut rig).await.data, b"again");
        rig.control.shutdown().await.unwrap();
        assert_eq!(finished(rig).await.unroutable, 1);
    }
}

const SENTINEL: &[u8] = b"sentinel";

/// What a `pump_up` run left behind.
struct Pumped {
    /// Packets that reached the upstream, in order.
    sent: Vec<crate::proxy::socks5::UdpPacket>,
    stats: RelayStats,
    pinned: Option<SocketAddr>,
    sentinel_sender: SocketAddr,
}

/// An upstream that records what it is given.
struct RecordingTx(tokio::sync::mpsc::UnboundedSender<crate::proxy::socks5::UdpPacket>);

impl UpstreamTx for RecordingTx {
    async fn send(&mut self, packet: crate::proxy::socks5::UdpPacket) -> Result<Delivery, Closed> {
        self.0.send(packet).map_err(|_| Closed)?;
        Ok(Delivery::Sent)
    }
}

/// Runs `pump_up` with a recording upstream. One client socket sends a datagram to `target`, then another socket of
/// the same client sends a sentinel to a plain address; the run ends when the sentinel reaches the upstream.
async fn when_pumped_then_a_sentinel(target: &Target) -> Pumped {
    when_pumped(target, &NetDirectory::default()).await
}

/// Like `when_pumped_then_a_sentinel`, with the names the guest uses given.
async fn when_pumped(target: &Target, nets: &NetDirectory) -> Pumped {
    let udp = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let relay_addr = udp.local_addr().unwrap();
    let first = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let second = UdpSocket::bind("127.0.0.1:0").await.unwrap();
    let plain = Target::Ip("192.0.2.1".parse().unwrap());
    for (socket, target, data) in [(&first, target, &b"mesh"[..]), (&second, &plain, SENTINEL)] {
        let bytes = encode_udp_request(target, 53, data).unwrap();
        socket.send_to(&bytes, relay_addr).await.unwrap();
    }
    let shared = RelayShared::new();
    let (sender, mut received) =
        tokio::sync::mpsc::unbounded_channel::<crate::proxy::socks5::UdpPacket>();
    let ip = "127.0.0.1".parse().unwrap();
    let until_sentinel = async {
        let mut sent = Vec::new();
        while let Some(packet) = received.recv().await {
            let last = packet.data == SENTINEL;
            sent.push(packet);
            if last {
                break;
            }
        }
        sent
    };
    let run = async {
        tokio::select! {
            () = pump_up(&udp, ip, &shared, nets, RecordingTx(sender)) => panic!("pump_up ended before the sentinel"),
            sent = until_sentinel => sent,
        }
    };
    let sent = timeout(WAIT, run).await.expect("the sentinel in time");
    Pumped {
        sent,
        stats: shared.stats(),
        pinned: shared.client(),
        sentinel_sender: second.local_addr().unwrap(),
    }
}
