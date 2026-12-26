//! The key of another town in the settings file closes the log.

use super::*;
use crate::ports_sharing::types::Audience;

fn open_log_of(key: &str) -> Settings {
    let mut settings = Settings::default();
    settings.net.network_key = Some(key.to_string());
    settings.net.log_readers = Some(Audience::All);
    settings
}

#[test]
fn a_new_town_closes_the_log() {
    let other = with_key(open_log_of("key-a"), "key-b");
    assert_eq!(other.net.log_readers, None);
    let same = with_key(open_log_of("key-a"), "key-a");
    assert_eq!(same.net.log_readers, Some(Audience::All));
}
