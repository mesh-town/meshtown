use super::*;
use std::path::PathBuf;

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("ss-store-{tag}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write_raw(dir: &Path, text: &str) {
    std::fs::write(dir.join(KEYS_FILE_NAME), text).unwrap();
}

#[test]
fn missing_file_reads_empty() {
    let dir = temp_dir("missing");
    assert_eq!(read_keys(&dir).unwrap(), Vec::new());
}

#[test]
fn add_then_read_returns_key() {
    let dir = temp_dir("add");
    let added = add_key(&dir, "phone-1").unwrap();
    let keys = read_keys(&dir).unwrap();
    assert_eq!(keys.len(), 1);
    assert_eq!(keys[0], added);
    assert_eq!(keys[0].name, "phone-1");
    assert_eq!(keys[0].psk.len(), 16);
    assert!(keys[0].created_at > 1_700_000_000);
}

#[test]
fn remove_drops_only_that_key() {
    let dir = temp_dir("remove");
    add_key(&dir, "a").unwrap();
    add_key(&dir, "b").unwrap();
    assert!(remove_key(&dir, "a").unwrap());
    assert!(!remove_key(&dir, "a").unwrap());
    let names: Vec<_> = read_keys(&dir)
        .unwrap()
        .into_iter()
        .map(|k| k.name)
        .collect();
    assert_eq!(names, vec!["b".to_string()]);
}

#[test]
fn duplicate_name_refused() {
    let dir = temp_dir("dup");
    add_key(&dir, "a").unwrap();
    assert!(add_key(&dir, "a").unwrap_err().contains("already used"));
    assert_eq!(read_keys(&dir).unwrap().len(), 1);
}

#[test]
fn bad_name_refused() {
    let dir = temp_dir("badname");
    for name in ["", &"x".repeat(33), "a\nb"] {
        assert!(add_key(&dir, name).is_err(), "{name:?}");
    }
    assert!(add_key(&dir, &"x".repeat(32)).is_ok());
}

#[test]
fn limit_64_keys() {
    let dir = temp_dir("limit");
    for i in 0..MAX_KEYS {
        add_key(&dir, &format!("k{i}")).unwrap();
    }
    assert!(add_key(&dir, "one-more").unwrap_err().contains("limit"));
    assert_eq!(read_keys(&dir).unwrap().len(), MAX_KEYS);
}

#[cfg(unix)]
#[test]
fn file_is_0600() {
    use std::os::unix::fs::PermissionsExt;
    let dir = temp_dir("mode");
    add_key(&dir, "a").unwrap();
    let mode = std::fs::metadata(dir.join(KEYS_FILE_NAME))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn bad_psk_length_is_error() {
    let dir = temp_dir("psklen");
    write_raw(
        &dir,
        r#"{"version":1,"keys":[{"name":"a","psk":"AAAA","created_at":1}]}"#,
    );
    assert!(read_keys(&dir).unwrap_err().contains("16 bytes"));
}

#[test]
fn unknown_version_is_error() {
    let dir = temp_dir("version");
    write_raw(&dir, r#"{"version":2,"keys":[]}"#);
    assert!(read_keys(&dir).unwrap_err().contains("version 2"));
}

#[test]
fn broken_duplicate_and_large_files_are_errors() {
    let dir = temp_dir("broken");
    write_raw(&dir, "not json");
    assert!(read_keys(&dir).is_err());
    let psk = data_encoding::BASE64.encode(&[7u8; 16]);
    let entry = format!(r#"{{"name":"a","psk":"{psk}","created_at":1}}"#);
    write_raw(
        &dir,
        &format!(r#"{{"version":1,"keys":[{entry},{entry}]}}"#),
    );
    assert!(read_keys(&dir).unwrap_err().contains("twice"));
    write_raw(&dir, &" ".repeat(70 * 1024));
    assert!(read_keys(&dir).unwrap_err().contains("64 KiB"));
}

#[test]
fn debug_hides_psk() {
    let key = SsKey {
        name: "a".to_string(),
        psk: [0x41; 16],
        created_at: 5,
        member: false,
    };
    let text = format!("{key:?}");
    assert!(text.contains("<hidden>"));
    assert!(!text.contains("65") && !text.contains(&data_encoding::BASE64.encode(&key.psk)));
}

#[test]
fn add_key_gives_random_distinct_psk() {
    let dir = temp_dir("random");
    let a = add_key(&dir, "a").unwrap();
    let b = add_key(&dir, "b").unwrap();
    assert_ne!(a.psk, [0u8; PSK_LEN]);
    assert_ne!(a.psk, b.psk);
}

#[test]
fn too_many_keys_in_file_is_error() {
    let dir = temp_dir("toomany");
    let psk = data_encoding::BASE64.encode(&[7u8; 16]);
    let entries: Vec<String> = (0..=MAX_KEYS)
        .map(|i| format!(r#"{{"name":"k{i}","psk":"{psk}","created_at":1}}"#))
        .collect();
    write_raw(
        &dir,
        &format!(r#"{{"version":1,"keys":[{}]}}"#, entries.join(",")),
    );
    assert!(read_keys(&dir).unwrap_err().contains("more than 64"));
}

#[test]
fn add_key_keeps_broken_file() {
    let dir = temp_dir("keepadd");
    write_raw(&dir, "not json");
    assert!(add_key(&dir, "a").is_err());
    let text = std::fs::read_to_string(dir.join(KEYS_FILE_NAME)).unwrap();
    assert_eq!(text, "not json");
}

#[test]
fn remove_key_keeps_broken_file() {
    let dir = temp_dir("keeprem");
    write_raw(&dir, "not json");
    assert!(remove_key(&dir, "a").is_err());
    let text = std::fs::read_to_string(dir.join(KEYS_FILE_NAME)).unwrap();
    assert_eq!(text, "not json");
}

#[test]
fn parallel_adds_lose_nothing() {
    let dir = temp_dir("parallel");
    let threads: Vec<_> = (0..16)
        .map(|i| {
            let dir = dir.clone();
            std::thread::spawn(move || add_key(&dir, &format!("p{i}")).unwrap())
        })
        .collect();
    for t in threads {
        t.join().unwrap();
    }
    assert_eq!(read_keys(&dir).unwrap().len(), 16);
}

#[test]
fn format_error_has_no_file_text() {
    let dir = temp_dir("format-text");
    write_raw(&dir, r#"{"version":1,"keys":"secret-XYZ"}"#);
    let err = read_keys(&dir).unwrap_err();
    assert!(err.contains("line 1"), "{err}");
    assert!(!err.contains("secret-XYZ"), "{err}");
}

#[test]
fn old_file_reads_member_off() {
    let dir = temp_dir("old-file");
    let psk = data_encoding::BASE64.encode(&[3u8; PSK_LEN]);
    let key = format!(r#"{{"name":"old","psk":"{psk}","created_at":7}}"#);
    write_raw(&dir, &format!(r#"{{"version":1,"keys":[{key}]}}"#));
    let keys = read_keys(&dir).unwrap();
    assert_eq!(keys.len(), 1);
    assert!(!keys[0].member);
}

#[test]
fn set_member_keeps_psk_and_survives_add() {
    let dir = temp_dir("member");
    let a = add_key(&dir, "a").unwrap();
    let b = add_key(&dir, "b").unwrap();
    assert!(set_member(&dir, "a", true).unwrap());
    let keys = read_keys(&dir).unwrap();
    assert_eq!((keys[0].psk, keys[0].member), (a.psk, true));
    assert_eq!((keys[1].psk, keys[1].member), (b.psk, false));
    add_key(&dir, "c").unwrap();
    let keys = read_keys(&dir).unwrap();
    assert_eq!(
        keys.iter().map(|k| k.member).collect::<Vec<_>>(),
        [true, false, false]
    );
    assert!(set_member(&dir, "a", false).unwrap());
    assert!(!read_keys(&dir).unwrap()[0].member);
}

#[test]
fn set_member_missing_name_is_false() {
    let dir = temp_dir("member-missing");
    add_key(&dir, "a").unwrap();
    assert!(!set_member(&dir, "nobody", true).unwrap());
    assert!(!read_keys(&dir).unwrap()[0].member);
}
