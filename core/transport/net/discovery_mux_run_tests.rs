//! Tests for discovery merging, continued: starting and stopping sources.

use super::*;

mod start {
    use super::*;

    #[tokio::test]
    async fn start_feeds_lookup() {
        let found = addr(2, &[1]);
        let script = Script::new("mainline")
            .finding(vec![found.clone()])
            .shared();
        let mux = started(&["mainline"], &[&script]);

        let got = within("lookup found the address", wait_lookup(&mux, 2)).await;

        assert_eq!(got, found);
    }

    #[tokio::test]
    async fn start_twice_once() {
        let script = Script::new("mainline").shared();
        let mux = started(&["mainline"], &[&script]);
        wait_until("run called", || script.runs() == 1).await;

        mux.start();
        sleep(Duration::from_millis(100)).await;

        assert_eq!(script.runs(), 1, "a second start does not start the source");
    }

    #[tokio::test]
    async fn finished_run_not_restarted() {
        let found = addr(2, &[1]);
        let script = Script::new("mainline")
            .finding(vec![found.clone()])
            .ending()
            .shared();
        let mux = started(&["mainline"], &[&script]);
        within("lookup found the address", wait_lookup(&mux, 2)).await;

        sleep(Duration::from_millis(100)).await;

        assert_eq!(script.runs(), 1, "a finished run is not restarted");
    }

    #[tokio::test]
    async fn each_source_runs_once() {
        let (one, two) = (
            Script::new("invite").shared(),
            Script::new("cache").shared(),
        );

        let _mux = started(&["invite", "cache"], &[&one, &two]);

        wait_until("both runs called", || one.runs() == 1 && two.runs() == 1).await;
    }
}

mod stop {
    use super::*;

    #[tokio::test]
    async fn stop_ends_runs_idempotent() {
        let script = Script::new("mainline")
            .finding(vec![addr(2, &[1])])
            .shared();
        let mux = started(&["mainline"], &[&script]);
        within("lookup found the address", wait_lookup(&mux, 2)).await;
        assert!(!script.dropped(), "control: run is alive before stop");

        within("first stop", mux.stop()).await;
        assert!(script.dropped(), "the source's run must be dropped");

        within("second stop", mux.stop()).await;
    }

    #[tokio::test]
    async fn o2_dropping_started_mux_drops_runs() {
        let script = Script::new("mainline")
            .finding(vec![addr(2, &[1])])
            .shared();
        let mux = started(&["mainline"], &[&script]);
        within("lookup found the address", wait_lookup(&mux, 2)).await;
        assert!(!script.dropped(), "control: run is alive before drop");

        drop(mux);

        wait_until("run dropped", || script.dropped()).await;
    }

    #[tokio::test]
    async fn stop_without_start_returns() {
        let mux = Arc::new(setup(&["invite"]));

        within("stop without start", mux.stop()).await;
    }

    #[tokio::test]
    async fn data_survives_stop() {
        let script = Script::new("mainline")
            .finding(vec![addr(2, &[1])])
            .shared();
        let mux = started(&["mainline"], &[&script]);
        within("lookup found the address", wait_lookup(&mux, 2)).await;

        within("stop", mux.stop()).await;

        assert_eq!(hints_of(&mux, 2), Some(hints(&[1])), "what was found stays");
        mux.note("manual", addr(3, &[2]));
        assert_eq!(
            hints_of(&mux, 3),
            Some(hints(&[2])),
            "note works after stop"
        );
    }
}
