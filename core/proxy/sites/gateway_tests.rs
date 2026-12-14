//! Tests of the frame filter: bytes in, bytes out, with any cut of the input.

use std::cell::Cell;

use super::*;
use crate::config::config_file::NetSlotId;
use crate::exit::udpgw_codec::{encode, Frame, FLAG_CLOSE, FLAG_DATA, FLAG_ERR, FLAG_KEEPALIVE};
use crate::ports_sharing::sites::{site_name, UsedSite};
use crate::transport::net::facade::test_support::pid;

/// Every cut of the input that a stream may show, the whole input in one piece too.
const CUTS: [usize; 7] = [1, 2, 3, 5, 7, 64, usize::MAX];

fn data_to(target: Target, flags: u8) -> Vec<u8> {
    let frame = Frame {
        flags,
        conn_id: 7,
        target: Some(target),
        data: b"payload".to_vec(),
    };
    encode(&frame).unwrap()
}

fn to_name(name: &str) -> Vec<u8> {
    data_to(Target::Domain(name.to_string(), 443), FLAG_DATA)
}

fn to_ip() -> Vec<u8> {
    data_to(Target::Ip("192.0.2.7:53".parse().unwrap()), FLAG_DATA)
}

fn keepalive() -> Vec<u8> {
    encode(&Frame::keepalive(3)).unwrap()
}

/// Uses `stand` and `x.local`, by the rule of the real list.
fn uses(target: &Target) -> Option<String> {
    let Target::Domain(name, _) = target else {
        return None;
    };
    site_name(name).filter(|name| name == "stand" || name == "x.local")
}

#[derive(Debug, Default)]
struct Out {
    passed: Vec<u8>,
    told: Vec<Option<String>>,
    bad: bool,
}

/// Feeds `input` in pieces of `cut` bytes and gives out what a wrapper would.
fn run(input: &[u8], cut: usize, used: UsedName<'_>) -> Out {
    let mut gate = FrameGate::default();
    let mut out = Out::default();
    for piece in input.chunks(cut) {
        let mut rest = piece;
        while !rest.is_empty() && !out.bad {
            let (taken, step) = gate.feed(rest, used);
            rest = &rest[taken..];
            match step {
                Step::Frame => {
                    out.passed.extend_from_slice(gate.frame());
                    gate.release();
                }
                Step::Dropped(told) => out.told.push(told),
                Step::Bad => out.bad = true,
                Step::More => {}
            }
        }
    }
    out
}

fn joined(parts: &[Vec<u8>]) -> Vec<u8> {
    parts.concat()
}

#[test]
fn split_and_joined_frames_pass() {
    let close = data_to(
        Target::Domain("other.example".into(), 80),
        FLAG_DATA | FLAG_CLOSE,
    );
    let input = joined(&[
        keepalive(),
        to_ip(),
        to_name("other.example"),
        close,
        keepalive(),
    ]);
    for cut in CUTS {
        let out = run(&input, cut, &uses);
        assert_eq!(out.passed, input, "cut {cut}");
        assert!(out.told.is_empty() && !out.bad, "cut {cut}");
    }
}

#[test]
fn neighbour_frames_are_byte_exact() {
    let (before, after) = (to_name("other.example"), to_ip());
    let input = joined(&[before.clone(), to_name("stand"), after.clone()]);
    for cut in CUTS {
        let out = run(&input, cut, &uses);
        assert_eq!(
            out.passed,
            joined(&[before.clone(), after.clone()]),
            "cut {cut}"
        );
        assert_eq!(out.told, vec![Some("stand".to_string())], "cut {cut}");
    }
}

#[test]
fn name_case_and_final_dot_are_dropped() {
    for written in ["STAND", "stand.", "Stand.", "sTaNd"] {
        for cut in CUTS {
            let out = run(&to_name(written), cut, &uses);
            assert!(out.passed.is_empty(), "{written}, cut {cut}");
            assert_eq!(out.told, vec![Some("stand".to_string())], "{written}");
        }
    }
}

#[test]
fn data_with_other_flags_is_dropped() {
    for flags in [FLAG_CLOSE, FLAG_KEEPALIVE, FLAG_ERR, 0x40, 0xff] {
        let frame = data_to(Target::Domain("stand".into(), 443), FLAG_DATA | flags);
        let out = run(&frame, usize::MAX, &uses);
        assert!(out.passed.is_empty(), "flags {flags:#x}");
    }
}

#[test]
fn data_with_close_flag_is_dropped() {
    let close = data_to(Target::Domain("stand".into(), 443), FLAG_DATA | FLAG_CLOSE);
    let out = run(&joined(&[close, keepalive()]), 3, &uses);
    assert_eq!(out.passed, keepalive());
    assert_eq!(out.told.len(), 1);
}

#[test]
fn bad_frame_ends_the_stream() {
    let cases: [&[u8]; 5] = [
        &[0, 0],
        &[0, 2, FLAG_DATA, 0],
        &[0, 6, FLAG_DATA, 0, 1, 9, 1, 2],
        &[0, 6, FLAG_DATA, 0, 1, 3, 9, b'a'],
        &[0, 3, FLAG_DATA, 0, 1],
    ];
    for bad in cases {
        let input = joined(&[bad.to_vec(), keepalive()]);
        for cut in CUTS {
            let out = run(&input, cut, &uses);
            assert!(out.bad, "{bad:?}, cut {cut}");
            assert!(out.passed.is_empty(), "nothing passes after it: {bad:?}");
        }
    }
}

#[test]
fn bad_stream_stays_bad() {
    let mut gate = FrameGate::default();
    assert_eq!(gate.feed(&[0, 0], &uses), (2, Step::Bad));
    assert_eq!(gate.feed(&keepalive(), &uses), (0, Step::Bad));
    assert!(gate.frame().is_empty());
}

#[test]
fn cut_frame_is_not_forwarded() {
    let frame = to_name("other.example");
    let mut gate = FrameGate::default();
    let (taken, step) = gate.feed(&frame[..frame.len() - 1], &uses);
    assert_eq!((taken, step), (frame.len() - 1, Step::More));
    assert!(!gate.has_frame() && gate.frame().is_empty());
    gate.discard_partial();
    let (taken, step) = gate.feed(&keepalive(), &uses);
    assert_eq!((taken, step), (keepalive().len(), Step::Frame));
    assert_eq!(gate.frame(), keepalive());
}

#[test]
fn no_byte_of_a_frame_is_given_before_the_frame_is_whole() {
    let frame = to_name("other.example");
    for cut in 0..frame.len() {
        let mut gate = FrameGate::default();
        let (_, step) = gate.feed(&frame[..cut], &uses);
        assert_eq!(step, Step::More, "{cut} of {} bytes", frame.len());
        assert!(gate.frame().is_empty(), "{cut} bytes");
    }
    let mut gate = FrameGate::default();
    assert_eq!(gate.feed(&frame, &uses).1, Step::Frame);
    assert_eq!(gate.frame(), frame);
}

#[test]
fn feed_stops_at_the_end_of_a_frame_and_waits_for_the_release() {
    let (first, second) = (keepalive(), to_ip());
    let mut gate = FrameGate::default();
    let both = joined(&[first.clone(), second.clone()]);
    assert_eq!(gate.feed(&both, &uses), (first.len(), Step::Frame));
    assert_eq!(gate.feed(&both[first.len()..], &uses), (0, Step::Frame));
    assert_eq!(gate.frame(), first);
    gate.release();
    assert_eq!(
        gate.feed(&both[first.len()..], &uses),
        (second.len(), Step::Frame)
    );
    assert_eq!(gate.frame(), second);
}

#[test]
fn a_name_is_told_once_per_stream() {
    let input = joined(&[
        to_name("stand"),
        to_name("STAND."),
        to_name("x.local"),
        to_name("stand"),
    ]);
    let out = run(&input, 5, &uses);
    let told = vec![Some("stand".into()), None, Some("x.local".into()), None];
    assert_eq!(out.told, told);
}

#[test]
fn the_list_is_read_for_each_frame() {
    let on = Cell::new(false);
    let used = |target: &Target| on.get().then(|| uses(target)).flatten();
    let mut gate = FrameGate::default();
    let frame = to_name("stand");
    assert_eq!(gate.feed(&frame, &used).1, Step::Frame);
    gate.release();
    on.set(true);
    assert_eq!(
        gate.feed(&frame, &used).1,
        Step::Dropped(Some("stand".into()))
    );
}

/// Uses `stand` of the given host in the given network.
fn use_stand(nets: &NetDirectory, net: &NetSlotId, host: u8) {
    let site = UsedSite {
        name: "stand".into(),
        node: pid(host),
    };
    nets.set_used_sites(net, &[site]);
}

#[test]
fn an_address_never_matches() {
    let nets = NetDirectory::default();
    use_stand(&nets, &NetSlotId::main(), 2);
    let ip = Target::Ip("192.0.2.7:53".parse().unwrap());
    assert_eq!(used_name(&nets, &ip), None);
    for text in ["STAND.", "stand..", ".stand"] {
        assert_eq!(
            used_name(&nets, &Target::Domain(text.into(), 1)),
            Some("stand".into()),
            "{text}"
        );
    }
    assert_eq!(used_name(&nets, &Target::Domain("stand2".into(), 1)), None);
}

/// Two hosts claim the name, so there is no host to dial. The frame must not go to the exit either.
#[test]
fn a_name_used_in_two_networks_is_dropped() {
    let nets = NetDirectory::default();
    use_stand(&nets, &NetSlotId::main(), 2);
    use_stand(&nets, &NetSlotId::parse("abcdef").unwrap(), 5);
    assert_eq!(
        used_name(&nets, &Target::Domain("STAND.".into(), 443)),
        Some("stand".into())
    );
}
