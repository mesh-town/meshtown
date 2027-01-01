//! Error texts for a damaged key do not repeat what was typed.

use super::*;

const WORDS: &str = "walnut-gravel";
const CHUNK: &str = "q7w3e9r2t6y8p4a5s1d0f";
const ROOT52: &str = "qz7kd2mfw5xn3bhr6tj4pv2cy7ag5esq3wn6zk4fm2dr7hx5bt3j";

fn error_of(input: &str) -> anyhow::Error {
    parse_user_input(input).expect_err("a damaged key")
}

fn assert_silent(error: &anyhow::Error, parts: &[&str]) {
    let text = format!("{error:#}");
    for part in parts {
        assert!(!text.contains(part), "repeats {part}: {text}");
    }
}

#[test]
fn a_damaged_key_without_a_label_is_not_repeated() {
    let short_root = format!("{WORDS}-{CHUNK}-{}", &ROOT52[..51]);
    let town = format!("town-{WORDS}-{CHUNK}-{ROOT52}");
    let cut = format!("{WORDS}-{CHUNK}-{}", &ROOT52[..10]);
    for input in [short_root, town, cut] {
        let error = error_of(&input);
        assert_silent(&error, &[CHUNK, "walnut", "gravel", &ROOT52[..10]]);
        let text = format!("{error:#}");
        assert!(text.contains("--key-only <label>"), "{text}");
    }
}

#[test]
fn a_group_in_the_place_of_a_word_is_not_repeated() {
    let error = error_of(&format!("work--walnut-{CHUNK}-{ROOT52}"));
    assert_silent(&error, &[CHUNK]);
    assert!(error.downcast_ref::<BadWord>().is_none(), "{error:#}");
}

#[test]
fn a_group_with_an_extra_hyphen_is_not_repeated() {
    let (head, tail) = CHUNK.split_at(11);
    let error = error_of(&format!("work--walnut-{head}-{tail}-{ROOT52}"));
    assert_silent(&error, &[head, tail]);
}
