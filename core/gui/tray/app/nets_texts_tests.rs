use super::*;

#[test]
fn deleted_network_note_quotes_the_name() {
    assert_eq!(
        net_deleted_text("work"),
        "An admin deleted \"work\". Open Members…"
    );
}

#[test]
fn deleted_network_note_without_a_name_has_a_fallback() {
    let fallback = "An admin deleted one of your towns. Open Members…";
    assert_eq!(net_deleted_text(""), fallback);
    assert_eq!(net_deleted_text("  "), fallback);
}

#[test]
fn who_text_counts_the_others_without_this_computer() {
    assert_eq!(peers_who_text(0, 0), "only you");
    assert_eq!(peers_who_text(1, 1), "you and 1 other, online");
    assert_eq!(peers_who_text(0, 1), "you and 1 other, 0 online");
    assert_eq!(peers_who_text(2, 2), "you and 2 others, both online");
    assert_eq!(peers_who_text(5, 5), "you and 5 others, all online");
    assert_eq!(peers_who_text(3, 5), "you and 5 others, 3 online");
}

#[test]
fn title_of_a_town_with_one_other_member_uses_the_singular() {
    assert_eq!(
        net_title_text("friends", 1, 1, 0),
        "friends — you and 1 other, online"
    );
}

#[test]
fn offline_title_without_other_members_says_only_you() {
    assert_eq!(net_offline_title_text("friends", 0), "friends — only you");
    assert_eq!(
        net_offline_title_text("friends", 3),
        "friends — other members are offline"
    );
}

#[test]
fn icon_hint_tail_follows_the_number_of_other_members() {
    assert_eq!(no_connection_tail("friends", 0), " · friends: only you");
    assert_eq!(
        no_connection_tail("friends", 2),
        " · friends: other members are offline"
    );
}
