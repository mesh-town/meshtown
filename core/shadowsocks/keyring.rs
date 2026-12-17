//! The key list of the server. The file is read again when its time or size changes.

use std::fs;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::SystemTime;

use super::cipher::KEY_LEN;
use super::store::{read_keys, SsKey, KEYS_FILE_NAME};
use super::throttle::Throttle;

/// Names and keys in the same order: the index from `find_key` names the phone.
#[derive(Default)]
pub(super) struct Keys {
    pub names: Vec<String>,
    pub psks: Vec<[u8; KEY_LEN]>,
}

impl Keys {
    fn from_list(list: Vec<SsKey>) -> Keys {
        Keys {
            names: list.iter().map(|k| k.name.clone()).collect(),
            psks: list.iter().map(|k| k.psk).collect(),
        }
    }
}

type Stamp = Option<(SystemTime, u64)>;

struct State {
    stamp: Option<Stamp>,
    keys: Arc<Keys>,
}

pub(super) struct KeyRing {
    dir: PathBuf,
    state: Mutex<State>,
}

impl KeyRing {
    pub fn new(dir: PathBuf) -> KeyRing {
        let state = State {
            stamp: None,
            keys: Arc::new(Keys::default()),
        };
        KeyRing {
            dir,
            state: Mutex::new(state),
        }
    }

    fn stamp(&self) -> Stamp {
        let meta = fs::metadata(self.dir.join(KEYS_FILE_NAME)).ok()?;
        Some((meta.modified().ok()?, meta.len()))
    }

    /// The current keys. A broken file keeps the old keys.
    pub fn current(&self, throttle: &Throttle) -> Arc<Keys> {
        let stamp = self.stamp();
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.stamp.as_ref() == Some(&stamp) {
            return state.keys.clone();
        }
        state.stamp = Some(stamp);
        match read_keys(&self.dir) {
            Ok(list) => state.keys = Arc::new(Keys::from_list(list)),
            Err(why) => throttle.say("key file", format!("key file kept as it was: {why}")),
        }
        state.keys.clone()
    }
}
