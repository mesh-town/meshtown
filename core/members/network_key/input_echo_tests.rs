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

#[test]
fn a_second_group_in_the_place_of_a_word_is_not_repeated() {
    let rows = [
        format!("walnut-{CHUNK}-{CHUNK}-{ROOT52}"),
        format!("{CHUNK}-{ROOT52}-{CHUNK}-{ROOT52}"),
        format!("walnut-{}-{CHUNK}-{ROOT52}", &CHUNK[..11]),
        format!("{ROOT52}-gravel-{CHUNK}-{ROOT52}"),
    ];
    for row in rows {
        for input in [row.clone(), format!("work--{row}")] {
            let error = error_of(&input);
            assert_silent(&error, &[CHUNK, &CHUNK[..11], ROOT52]);
            assert!(error.downcast_ref::<BadWord>().is_none(), "{error:#}");
        }
    }
}

/// The error for a key with `part` in the place of the second word.
fn error_with_word(part: &str) -> anyhow::Error {
    error_of(&format!("work--walnut-{part}-{CHUNK}-{ROOT52}"))
}

fn assert_not_a_word(part: &str) {
    let error = error_with_word(part);
    assert_silent(&error, &[part]);
    assert!(error.downcast_ref::<BadWord>().is_none(), "{error:#}");
    assert_eq!(
        format!("{error:#}"),
        "the key has a part that is not a word. Copy the key again in full"
    );
}

fn assert_repeated(part: &str) {
    let error = error_with_word(part);
    let bad = error.downcast_ref::<BadWord>().expect("a bad word");
    assert_eq!(bad.word, part);
}

#[test]
fn a_long_part_without_digits_is_not_repeated() {
    assert_not_a_word("walnutgravels");
}

#[test]
fn a_short_part_with_digits_is_not_repeated() {
    assert_not_a_word("q7w3e9");
}

#[test]
fn a_typo_in_a_word_is_still_repeated() {
    assert_repeated("gravle");
}

#[test]
fn a_part_of_the_longest_shown_length_is_repeated() {
    assert_repeated("walnutgravel");
}
