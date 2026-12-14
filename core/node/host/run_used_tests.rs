//! The used site names at the start of a process: the names of the saved networks are in the directory
//! before the main network runs, also for a network that cannot start.
//! The network is `mem` only; the page and the process proxy listen on 127.0.0.1.

use std::sync::Mutex;
use std::time::Duration;

use super::outcome::{setup_run, slot_error_lines, RunFx};
use super::*;
use crate::ports_sharing::sites::UsedSite;

const NOW: u64 = 1_790_000_000;
/// How long the main cycle waits for the failing network to report before it gives up.
const REPORT_WAIT: Duration = Duration::from_secs(30);

fn used(name: &str, host: u8) -> UsedSite {
    UsedSite {
        name: name.to_string(),
        node: NodeSecret::from_bytes(&[host; 32]).peer_id(),
    }
}

/// The names the process directory holds for the network `id`.
fn names_of(ctl: &NodeCtl, id: &NetSlotId) -> Vec<String> {
    let front = ctl.proxy_front().expect("the process proxy listens");
    let rows = front.nets().used_rows(id);
    rows.into_iter().map(|row| row.site.name).collect()
}

impl RunFx {
    /// Writes a folder with `key` and `names`.
    fn folder_with_names(&self, key: Option<String>, names: &[UsedSite]) -> NetSlotId {
        let main_path = self.dir.join(config_file::FILE_NAME);
        let id = new_slot_id(&main_path).expect("a free slot id");
        let net = NetSettings {
            network_key: key,
            checks_enabled: false,
            ports_used_sites: names.to_vec(),
            ..NetSettings::default()
        };
        let path = net_slot_path(&main_path, &id).unwrap();
        let secret = NodeSecret::from_bytes(&[72; 32]);
        save_net_file(&path, None, NOW, NOW, &secret, &net).expect("write the folder");
        id
    }

    /// A plain file where the node must create the directory of its replicas: the network cannot start.
    fn block_start(&self, id: &NetSlotId) {
        let main_path = self.dir.join(config_file::FILE_NAME);
        let path = net_slot_path(&main_path, id).unwrap();
        std::fs::write(path.parent().unwrap().join("replica"), b"not a directory").unwrap();
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn names_of_saved_networks_are_known_before_main_starts() {
    // given: a saved network that cannot start and a saved network with a bad key, both with a name
    let fx = setup_run("used-before-main");
    let key = crate::node::host::test_keys::managed_text(72);
    let failing = fx.folder_with_names(Some(key), &[used("wiki.corp.example", 1)]);
    fx.block_start(&failing);
    let bad_key = fx.folder_with_names(Some("not a key".into()), &[used("docs.corp.example", 2)]);
    let seen = Arc::new(Mutex::new(Vec::new()));
    let (probe, mark, ids) = (
        seen.clone(),
        fx.log_mark,
        (failing.clone(), bad_key.clone()),
    );
    // when: the process runs; the main body notes the names when it starts and after the failure
    let res = fx
        .when_run_with(move |_, ctl| {
            probe
                .lock()
                .unwrap()
                .push((names_of(&ctl, &ids.0), names_of(&ctl, &ids.1)));
            async move {
                let deadline = std::time::Instant::now() + REPORT_WAIT;
                while slot_error_lines(mark, &ids.0).is_empty() {
                    anyhow::ensure!(std::time::Instant::now() < deadline, "no failure line");
                    tokio::time::sleep(Duration::from_millis(50)).await;
                }
                probe
                    .lock()
                    .unwrap()
                    .push((names_of(&ctl, &ids.0), names_of(&ctl, &ids.1)));
                Ok(())
            }
        })
        .await;
    // then: both names were there from the start, and the failure did not take them away
    assert!(res.is_ok(), "{res:?}");
    let pair = (
        vec!["wiki.corp.example".to_string()],
        vec!["docs.corp.example".to_string()],
    );
    assert_eq!(*seen.lock().unwrap(), vec![pair.clone(), pair]);
}
