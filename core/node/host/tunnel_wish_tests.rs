//! The wish `tunnel.enabled` written as "off" to the main settings file.

use std::path::PathBuf;
use std::sync::Arc;

use super::*;
use crate::config::config_file::{
    self, load_config_file, CliOverrides, ConfigSource, LoadedConfigFile, PathRule, Settings,
};
use crate::node::node_ctl::{tunnel_stub, NodeCtl};
use crate::web_gui::{ConfigState, HostControl, NodeControl};

struct Fixture {
    dir: PathBuf,
    slots: Arc<HostSlots>,
    ctl: Arc<NodeCtl>,
}

fn setup(tunnel_on: bool) -> Fixture {
    static COUNTER: portable_atomic::AtomicU64 = portable_atomic::AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("mesh-tunnel-wish-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let source = ConfigSource::File {
        path: dir.join(config_file::FILE_NAME),
        may_create: true,
        rule: PathRule::Explicit,
    };
    let run = config_file::prepare(&source, &CliOverrides::default(), true, 0).unwrap();
    let ctl = NodeCtl::new(&run.effective_settings);
    let slots = HostSlots::with_main(ctl.clone(), ConfigState::from_run(&run));
    let fx = Fixture { dir, slots, ctl };
    if tunnel_on {
        let main = fx.slots.main_slot();
        let mut state = main.config.lock().unwrap();
        let on = |s: &mut Settings| s.process.tunnel_enabled = true;
        assert_eq!(state.rewrite_settings(fx.ctl.as_ref(), on), Ok(true));
    }
    fx
}

impl Fixture {
    fn file_wish(&self) -> bool {
        match load_config_file(&self.dir.join(config_file::FILE_NAME)) {
            LoadedConfigFile::Parsed(p) => p.settings.process.tunnel_enabled,
            _ => panic!("the main file is not readable"),
        }
    }

    fn rev(&self) -> u64 {
        self.slots
            .main_slot()
            .config
            .lock()
            .unwrap()
            .file_report
            .rev
    }
}

#[tokio::test]
async fn save_off_writes_the_main_file() {
    let fx = setup(true);
    assert!(fx.file_wish());
    let rev = fx.rev();
    assert_eq!(fx.slots.save_off(), Ok(()));
    assert!(!fx.file_wish());
    assert_eq!(fx.rev(), rev + 1);
    let bytes = std::fs::read(fx.dir.join(config_file::FILE_NAME)).unwrap();
    assert_eq!(fx.slots.save_off(), Ok(()), "an off wish is a success");
    assert_eq!(fx.rev(), rev + 1);
    assert_eq!(
        std::fs::read(fx.dir.join(config_file::FILE_NAME)).unwrap(),
        bytes,
        "the file is not touched"
    );
}

async fn settled_wishes() -> usize {
    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
    tunnel_stub().wishes.lock().unwrap().len()
}

#[tokio::test]
async fn save_off_does_not_send_the_wish() {
    let stub = tunnel_stub();
    let _turn = stub.turn.lock().await;
    // control: the way of the page sends the wish to the controller
    let page = setup(true);
    let before = settled_wishes().await;
    let mut off = Settings::default();
    off.process.tunnel_enabled = false;
    page.ctl.apply_config(&off, &["tunnel.enabled"]);
    assert_eq!(
        settled_wishes().await,
        before + 1,
        "the stub sees a sent wish"
    );
    // the write of the node itself sends none
    let fx = setup(true);
    let before = settled_wishes().await;
    assert_eq!(fx.slots.save_off(), Ok(()));
    assert_eq!(settled_wishes().await, before);
}
