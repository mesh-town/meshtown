//! The used site names of the saved networks: which folders list their names, and when a name leaves.
//! The network is `mem` only.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::HostSlots;
use crate::config::config_file::{
    self, net_slot_path, new_slot_id, save_net_file, CliOverrides, ConfigSource, NetSettings,
    NetSlotId, PathRule, RunConfig,
};
use crate::node::guard_sources::GuardSources;
use crate::node::node_ctl::{NodeCtl, Relaunch};
use crate::ports_sharing::sites::UsedSite;
use crate::proxy::sites::registry::UsedHit;
use crate::proxy::socks5::Target;
use crate::proxy::{ProxyFront, ProxySeat};
use crate::transport::net::NodeSecret;
use crate::web_gui::{ConfigState, HostControl, NodeControl};

const NOW: u64 = 1_790_000_000;
const SEED: u8 = 40;

fn used(name: &str, host: u8) -> UsedSite {
    UsedSite {
        name: name.to_string(),
        node: NodeSecret::from_bytes(&[host; 32]).peer_id(),
    }
}

fn names_of(fx: &Fixture, id: &NetSlotId) -> Vec<String> {
    let rows = fx.front.nets().used_rows(id);
    rows.into_iter().map(|row| row.site.name).collect()
}

struct Fixture {
    dir: PathBuf,
    main: RunConfig,
    relaunch: Relaunch,
    slots: Arc<HostSlots>,
    front: ProxyFront,
    sources: GuardSources,
    created: u64,
}

/// A main file with a key (`SEED`) that lists `main_names`, a host with the proxy front and no saved folders.
async fn setup(main_names: &[UsedSite]) -> Fixture {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let dir = std::env::temp_dir().join(format!("mesh-saved-lists-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temporary test directory");
    let overrides = CliOverrides {
        network_key: Some(crate::node::host::test_keys::managed_text(SEED)),
        checks_enabled: Some(false),
        socks_port: Some(0),
        web_port: Some(0),
        ..CliOverrides::default()
    };
    let source = ConfigSource::File {
        path: dir.join(config_file::FILE_NAME),
        may_create: true,
        rule: PathRule::Explicit,
    };
    let mut main = config_file::prepare(&source, &overrides, true, 0).expect("prepare the main");
    main.effective_settings.net.ports_used_sites = main_names.to_vec();
    let front = ProxyFront::bind(&main.effective_settings.process)
        .await
        .expect("a free loopback port");
    let seat = Arc::new(ProxySeat::new(Some(front.clone()), NetSlotId::main()));
    let ctl = NodeCtl::new(&main.effective_settings);
    ctl.set_proxy_seat(NetSlotId::main(), seat.clone());
    let slots = HostSlots::with_main(ctl, ConfigState::from_run(&main));
    slots.set_proxy_seat(seat);
    let relaunch = Relaunch {
        file: main.file.clone(),
        cli: overrides,
        secret: main.secret.clone(),
        initial_domains: Vec::new(),
        blocked_domains: Vec::new(),
        test_net: Some(crate::transport::net::mem::process_net()),
    };
    Fixture {
        dir,
        main,
        relaunch,
        slots,
        front,
        sources: GuardSources::default(),
        created: 1_792_000_000,
    }
}

impl Fixture {
    fn main_path(&self) -> PathBuf {
        self.dir.join(config_file::FILE_NAME)
    }

    /// Writes a folder with `key` (its seed offset from the main key; `None` — no key) and `names`.
    fn folder(&mut self, key: Option<String>, names: &[UsedSite]) -> NetSlotId {
        let id = new_slot_id(&self.main_path()).expect("a free slot id");
        let net = NetSettings {
            network_key: key,
            checks_enabled: false,
            ports_used_sites: names.to_vec(),
            ..NetSettings::default()
        };
        let path = net_slot_path(&self.main_path(), &id).unwrap();
        let secret = NodeSecret::from_bytes(&[SEED; 32]);
        self.created += 1;
        save_net_file(&path, None, NOW, self.created, &secret, &net).expect("write the folder");
        id
    }

    /// A folder of the town `offset` away from the main one.
    fn town(&mut self, offset: u8, names: &[UsedSite]) -> NetSlotId {
        let key = crate::node::host::test_keys::managed_text(SEED + offset);
        self.folder(Some(key), names)
    }

    /// A folder with the same file as `from`: the same town and the same names.
    fn copy_of(&mut self, from: &NetSlotId) -> NetSlotId {
        let copy = new_slot_id(&self.main_path()).expect("a free slot id");
        let src = net_slot_path(&self.main_path(), from).unwrap();
        let dst = net_slot_path(&self.main_path(), &copy).unwrap();
        std::fs::create_dir_all(dst.parent().unwrap()).unwrap();
        std::fs::copy(src, dst).expect("copy the folder");
        copy
    }

    /// What the run does: read the folders and list their names, then start the networks.
    fn when_started(&self) {
        let read = self.slots.read_and_list_saved(Some(&self.main), NOW);
        self.slots
            .start_saved_slots(&self.main, &self.relaunch, &self.sources, read);
    }

    fn hit(&self, name: &str) -> Option<UsedHit> {
        self.front
            .nets()
            .used_site(&Target::Domain(name.to_string()))
    }

    /// Waits for the leave tasks, stops every node and waits for their tasks.
    async fn stop(&self) {
        for task in self.slots.take_retiring() {
            tokio::time::timeout(Duration::from_secs(20), task)
                .await
                .expect("the leave task ended")
                .ok();
        }
        self.slots.stop_all();
        for (id, task) in self.slots.take_tasks() {
            let done = tokio::time::timeout(Duration::from_secs(20), task).await;
            assert!(done.is_ok(), "the task of slot {id} did not stop");
        }
        self.front.close().await;
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.dir).ok();
    }
}

mod names_of_a_network_that_does_not_start {
    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn failed_key_network_keeps_names() {
        // given: a folder without a key and a folder with a key that does not parse, both with names
        let mut fx = setup(&[]).await;
        let no_key = fx.folder(None, &[used("wiki.corp.example", 1)]);
        let bad_key = fx.folder(Some("not a key".into()), &[used("docs.corp.example", 2)]);
        // when: the saved networks are started
        fx.when_started();
        // then: neither network runs, and both lists are in the directory
        assert_eq!(fx.slots.len(), 1, "only the main slot runs");
        assert_eq!(names_of(&fx, &no_key), ["wiki.corp.example"]);
        assert_eq!(names_of(&fx, &bad_key), ["docs.corp.example"]);
        fx.stop().await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn network_over_the_limit_keeps_names() {
        // given: one network more than the process may run, the last one with a name
        let mut fx = setup(&[]).await;
        let ids: Vec<NetSlotId> = (1..=crate::node::host::MAX_NETS as u8)
            .map(|offset| fx.town(offset, &[]))
            .collect();
        let last = ids.last().unwrap().clone();
        let extra = fx.town(60, &[used("late.corp.example", 3)]);
        // when: the saved networks are started
        fx.when_started();
        // then: the extra network does not run, its name is listed
        assert!(fx.slots.slot(&extra).is_none());
        assert!(
            fx.slots.slot(&last).is_none(),
            "{last} is over the limit too"
        );
        assert_eq!(names_of(&fx, &extra), ["late.corp.example"]);
        fx.stop().await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn unreadable_folder_lists_nothing() {
        // given: a folder whose file is not a document
        let fx = setup(&[]).await;
        let id = new_slot_id(&fx.main_path()).unwrap();
        let path = net_slot_path(&fx.main_path(), &id).unwrap();
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "this is not a slot file").unwrap();
        // when: the saved networks are started
        fx.when_started();
        // then: the folder is kept as a broken one and no list exists
        assert_eq!(fx.slots.broken(), vec![id.clone()]);
        assert!(names_of(&fx, &id).is_empty());
        fx.stop().await;
    }
}

mod copy_of_a_folder {
    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn copied_folder_does_not_take_the_name() {
        // given: a saved network with a name, a copy of its folder, and a copy of the main network
        // that lists the same name for another host
        let mut fx = setup(&[used("main.corp.example", 1)]).await;
        let saved = fx.town(1, &[used("docs.corp.example", 2)]);
        let copy = fx.copy_of(&saved);
        let main_copy = fx.folder(
            Some(crate::node::host::test_keys::managed_text(SEED)),
            &[used("main.corp.example", 9)],
        );
        // when: the saved networks are started
        fx.when_started();
        // then: of the two folders of one town only the first lists the name, the copy of the main
        // network lists nothing, and no name is in two networks
        let listed = [&saved, &copy].map(|id| names_of(&fx, id).len());
        assert_eq!(listed.iter().sum::<usize>(), 1, "one list for one town");
        assert!(names_of(&fx, &main_copy).is_empty());
        let docs = fx.hit("docs.corp.example");
        assert!(matches!(docs, Some(UsedHit::Host { .. })), "{docs:?}");
        let main_name = fx.hit("main.corp.example");
        let main_net = |hit: Option<UsedHit>| match hit {
            Some(UsedHit::Host { net, .. }) => Some(net),
            _ => None,
        };
        assert_eq!(main_net(main_name), Some(NetSlotId::main()));
        fx.stop().await;
    }
}

mod leaving_a_network {
    use super::*;

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn leaving_network_frees_the_name() {
        // given: a running saved network and a saved network that cannot start, both with a name
        let mut fx = setup(&[]).await;
        let running = fx.town(1, &[used("wiki.corp.example", 1)]);
        let broken = fx.folder(None, &[used("docs.corp.example", 2)]);
        fx.when_started();
        assert!(fx.slots.slot(&running).is_some());
        assert!(fx.hit("wiki.corp.example").is_some());
        assert!(fx.hit("docs.corp.example").is_some());
        // when: both networks are left
        fx.slots.retire(&running, false).unwrap();
        fx.slots.retire(&broken, false).unwrap();
        // then: both names are free at once, before any background task ends
        assert!(fx.hit("wiki.corp.example").is_none());
        assert!(fx.hit("docs.corp.example").is_none());
        fx.stop().await;
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn retired_controller_does_not_write_names_back() {
        // given: a running saved network with a name, and its controller
        let mut fx = setup(&[]).await;
        let id = fx.town(1, &[used("wiki.corp.example", 1)]);
        fx.when_started();
        let ctl = fx.slots.ctl_of(&id).expect("the network runs");
        // when: the network is left, and the old controller writes its settings again
        fx.slots.retire(&id, false).unwrap();
        let mut settings = ctl.effective_settings();
        settings.net.ports_used_sites = vec![used("wiki.corp.example", 1)];
        ctl.apply_config(&settings, &["ports.used_sites"]);
        ctl.replace_effective_settings(&settings);
        // then: the names did not come back
        assert!(names_of(&fx, &id).is_empty());
        assert!(fx.hit("wiki.corp.example").is_none());
        fx.stop().await;
    }
}
