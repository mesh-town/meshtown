//! Shadowsocks support: the per-phone key store.

mod store;

pub use store::{add_key, read_keys, remove_key, SsKey, KEYS_FILE_NAME, MAX_KEYS, PSK_LEN};
