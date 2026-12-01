//! Pure decisions of the invite client: which frame is sent and what the members' answers of a round mean.
//!
//! What it does: the prepared owner frame,
//! the outcome of a round by the answers and the final refusals.
//! What it doesn't do: no network, no waiting (`invite::redeem`).
//! Links: used by `invite::redeem`; the codes are in `invite::wire`.

use super::proof::sign_owner;
use super::redeem::RedeemError;
use super::wire::{encode_owner_request, RedeemCode, RedeemReply, OWNER_REQUEST_LEN};
use super::InviteHead;
use crate::members::network_key::NetworkKey;
use crate::transport::net::NodeSecret;

/// The owner request frame, built once per redemption.
pub(super) struct Frames {
    owner: [u8; OWNER_REQUEST_LEN],
}

impl Frames {
    /// The owner frame is signed for the one-time transport `transport_id`.
    pub(super) fn new(
        head: &InviteHead,
        transport_id: crate::transport::net::PeerId,
        owner: &NodeSecret,
    ) -> Self {
        let sig = sign_owner(owner, &head.secret, transport_id);
        Frames {
            owner: encode_owner_request(&head.secret, owner.peer_id(), &sig),
        }
    }

    pub(super) fn owner(&self) -> &[u8] {
        &self.owner
    }
}

/// The outcome of a polling round.
#[derive(Debug)]
pub(super) enum Outcome {
    Key(NetworkKey),
    Refused(RedeemError),
    AllUnknown,
    Retry,
}

impl Outcome {
    pub(super) fn decisive(&self) -> bool {
        matches!(self, Outcome::Key(_) | Outcome::Refused(_))
    }
}

/// The outcome of a round by the members' answers (a pure function).
pub(super) fn round_outcome(answers: &[Option<RedeemReply>], head: &InviteHead) -> Outcome {
    let replies: Vec<&RedeemReply> = answers.iter().flatten().collect();
    let keys = replies.iter().filter_map(|r| key_of(r));
    let ours = |k: &&NetworkKey| head.reply_key(k).subkeys().network_id == head.network_id;
    if let Some(own) = keys.clone().find(ours) {
        return Outcome::Key(own.clone());
    }
    if keys.count() > 0 {
        return Outcome::Refused(RedeemError::WrongNetwork);
    }
    let codes: Vec<RedeemCode> = replies.iter().filter_map(|r| code_of(r)).collect();
    if let Some(why) = codes.iter().find_map(|c| final_refusal(*c)) {
        return Outcome::Refused(why);
    }
    undecided(&codes, answers.len())
}

fn key_of(r: &RedeemReply) -> Option<&NetworkKey> {
    let RedeemReply::Key(k) = r else { return None };
    Some(k)
}

fn code_of(r: &RedeemReply) -> Option<RedeemCode> {
    let RedeemReply::Refused(c) = r else {
        return None;
    };
    Some(*c)
}

/// The final refusal by code; `None` — retry or count as "unknown".
pub(super) fn final_refusal(c: RedeemCode) -> Option<RedeemError> {
    match c {
        RedeemCode::Used => Some(RedeemError::Used),
        RedeemCode::Expired => Some(RedeemError::Expired),
        RedeemCode::Excluded => Some(RedeemError::Excluded),
        RedeemCode::NotFromAdmin => Some(RedeemError::NotFromAdmin),
        _ => None,
    }
}

/// Only when all those asked answered does the round say anything but "retry": every answer `Unknown` or
/// `BadRequest` is "unknown". A silent member might know the invite, so a round with silence is a retry.
fn undecided(codes: &[RedeemCode], asked: usize) -> Outcome {
    let all_answered = !codes.is_empty() && codes.len() == asked;
    let none_known = all_answered
        && codes
            .iter()
            .all(|c| matches!(c, RedeemCode::Unknown | RedeemCode::BadRequest));
    match none_known {
        true => Outcome::AllUnknown,
        false => Outcome::Retry,
    }
}
