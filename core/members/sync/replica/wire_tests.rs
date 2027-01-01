//! Tests for the replica wire: slicing into batches and the broadcast body.

use super::*;
use crate::members::sync::flood::wire::MAX_FRAME_BYTES;
use crate::members::sync::replica::entry::seal;
use crate::transport::net::id::NodeSecret;

fn rid() -> ReplicaId {
    ReplicaId([1; 32])
}

fn put(key: &[u8], value: &[u8], ts: u64) -> WireEntry {
    seal(&NodeSecret::from_bytes(&[2; 32]), &rid(), key, value, ts)
}

mod batches {
    use super::*;

    #[test]
    fn each_under_limit_and_order_kept() {
        let all: Vec<WireEntry> = (0..300u64)
            .map(|i| put(format!("k{i:04}").as_bytes(), &[7u8; 4096], i))
            .collect();
        let cut = batches(all.clone());
        assert!(cut.len() > 1);
        for b in &cut {
            let size = postcard::to_stdvec(&Frame::Entries(b.clone()))
                .unwrap()
                .len();
            assert!(size <= MAX_BATCH_BYTES, "batch of {size} bytes");
        }
        let flat: Vec<WireEntry> = cut.into_iter().flatten().collect();
        assert_eq!(flat, all);
    }

    #[test]
    fn empty_gives_no_batches() {
        assert!(batches(Vec::new()).is_empty());
    }
}

mod push {
    use super::*;

    #[test]
    fn roundtrip() {
        let entries = vec![put(b"a", b"1", 1), put(b"b", b"2", 2)];
        let body = encode_push(&rid(), entries.clone()).unwrap();
        let got = decode_push(&body).unwrap();
        assert_eq!(got.version, PROTO_VERSION);
        assert_eq!(got.replica, rid().0);
        assert_eq!(got.entries, entries);
    }

    #[test]
    fn garbage_is_error() {
        assert!(decode_push(&[0xff, 0xff, 0xff, 0xff, 0xff]).is_err());
        assert!(decode_push(&[]).is_err());
    }
}

mod summary {
    use super::*;

    /// A summary with the largest value in every number field.
    fn largest(n: usize) -> Vec<WriterSum> {
        (0..n)
            .map(|i| WriterSum {
                author: [(i % 251) as u8; 32],
                max_ts_micros: u64::MAX,
                count: u32::MAX,
                digest: [0xff; 32],
            })
            .collect()
    }

    fn size(frame: &Frame) -> usize {
        postcard::to_stdvec(frame).unwrap().len()
    }

    /// The most authors that one frame holds.
    fn most_in_one_frame() -> usize {
        let fits = |n: &usize| size(&old_frame(largest(*n))) <= MAX_FRAME_BYTES;
        (1..).take_while(fits).last().unwrap()
    }

    fn old_frame(writers: Vec<WriterSum>) -> Frame {
        Frame::Summary {
            version: PROTO_VERSION,
            writers,
        }
    }

    #[test]
    fn short_summary_is_the_same_single_frame() {
        for n in [0, 1, most_in_one_frame()] {
            let writers = largest(n);
            assert_eq!(summary_frames(writers.clone()), vec![old_frame(writers)]);
        }
        let one = summary_frames(vec![WriterSum {
            author: [3; 32],
            max_ts_micros: 300,
            count: 2,
            digest: [4; 32],
        }]);
        // Variant 0, version 1, one author, then the fields in order.
        let mut bytes = vec![0, 1, 1];
        bytes.extend([3; 32]);
        bytes.extend([0xac, 0x02, 2]);
        bytes.extend([4; 32]);
        assert_eq!(postcard::to_stdvec(&one[0]).unwrap(), bytes);
    }

    #[test]
    fn long_summary_parts_fit_the_frame_limit() {
        for n in [most_in_one_frame() + 1, SUMMARY_PART_AUTHORS * 3] {
            let writers = largest(n);
            let frames = summary_frames(writers.clone());
            assert!(frames.len() > 1);
            assert!(frames.iter().all(|f| size(f) <= MAX_FRAME_BYTES));
            assert!(matches!(frames.last(), Some(Frame::Summary { .. })));
            let joined: Vec<WriterSum> = frames.into_iter().flat_map(writers_of).collect();
            assert_eq!(joined, writers);
        }
    }

    fn writers_of(frame: Frame) -> Vec<WriterSum> {
        match frame {
            Frame::SummaryPart(part) => part,
            Frame::Summary { writers, .. } => writers,
            other => panic!("not a summary frame: {other:?}"),
        }
    }
}
