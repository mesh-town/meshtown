//! The filter of one UDP gateway stream of a guest: a frame to a name the guest uses never goes on.
//!
//! What it does: cuts a byte stream into frames, holds each frame until it is whole, reads its destination as
//! the exit reads it, and either hands the frame out unchanged or drops it. A frame that does not parse ends the
//! stream. It keeps at most one frame (65 537 bytes).
//! What it does not do: it does not read or write a socket (`gateway_send` and `gateway_recv` do) and it does not
//! know the list of names (the caller gives a function that reads it for each frame).

use std::collections::BTreeSet;

use crate::exit::udpgw_codec::{data_target, Target};
use crate::proxy::front::NetDirectory;
use crate::proxy::sites::registry::UsedHit;
use crate::proxy::socks5;

/// The length field of a frame.
const LEN_FIELD: usize = 2;

/// The name of the used site a frame destination is, or `None` when the guest does not use it. The function is
/// called for every data frame: the list is never read once for a stream.
pub(crate) type UsedName<'a> = &'a dyn Fn(&Target) -> Option<String>;

/// What a call of `FrameGate::feed` left.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Step {
    /// The input ended inside a frame.
    More,
    /// A whole frame passed: `frame()` is it. `feed` takes nothing more until `release()`.
    Frame,
    /// A whole frame was dropped. The name is set the first time the stream drops a frame to that name.
    Dropped(Option<String>),
    /// The frame does not parse: the stream ends. `feed` stays at `Bad`.
    Bad,
}

#[derive(Default)]
pub(crate) struct FrameGate {
    /// The length field and the body of the frame in work.
    held: Vec<u8>,
    /// `held` is a whole frame that passed and waits to be given out.
    ready: bool,
    broken: bool,
    /// The names this stream already reported.
    told: BTreeSet<String>,
}

impl FrameGate {
    /// Takes bytes of `input` up to the end of one frame and judges that frame when it is whole. Returns the
    /// count of bytes taken. While a passed frame waits (`Step::Frame`), it takes nothing.
    pub(crate) fn feed(&mut self, input: &[u8], used: UsedName<'_>) -> (usize, Step) {
        if self.broken {
            return (0, Step::Bad);
        }
        if self.ready {
            return (0, Step::Frame);
        }
        let taken = self.take_into_frame(input);
        match self.missing() {
            0 => (taken, self.judge(used)),
            _ => (taken, Step::More),
        }
    }

    /// The passed frame, length field included; empty when no frame waits.
    pub(crate) fn frame(&self) -> &[u8] {
        match self.ready {
            true => &self.held,
            false => &[],
        }
    }

    /// A passed frame is given out: the gate takes the next one.
    pub(crate) fn release(&mut self) {
        self.ready = false;
        self.held.clear();
    }

    /// Forgets a frame that is not whole. The stream ended inside it, so the frame is never given out.
    pub(crate) fn discard_partial(&mut self) {
        match self.ready {
            true => {}
            false => self.held.clear(),
        }
    }

    pub(crate) fn has_frame(&self) -> bool {
        self.ready
    }

    /// Bytes still needed for the frame in work: zero when it is whole. The length field counts as two bytes
    /// before it is known.
    fn missing(&self) -> usize {
        match self.held.len() < LEN_FIELD {
            true => LEN_FIELD - self.held.len(),
            false => (LEN_FIELD + self.body_len()).saturating_sub(self.held.len()),
        }
    }

    fn body_len(&self) -> usize {
        usize::from(u16::from_be_bytes([self.held[0], self.held[1]]))
    }

    fn take_into_frame(&mut self, input: &[u8]) -> usize {
        let first = self.missing().min(input.len());
        self.held.extend_from_slice(&input[..first]);
        let second = self.missing().min(input.len() - first);
        self.held.extend_from_slice(&input[first..first + second]);
        first + second
    }

    fn judge(&mut self, used: UsedName<'_>) -> Step {
        let Ok(target) = data_target(&self.held[LEN_FIELD..]) else {
            self.broken = true;
            self.held.clear();
            return Step::Bad;
        };
        match target.as_ref().and_then(used) {
            Some(name) => self.drop_frame(name),
            None => {
                self.ready = true;
                Step::Frame
            }
        }
    }

    fn drop_frame(&mut self, name: String) -> Step {
        self.held.clear();
        let first = self.told.insert(name.clone());
        Step::Dropped(first.then_some(name))
    }
}

/// Whether the guest uses the name of a frame destination. An address never matches.
pub(crate) fn used_name(nets: &NetDirectory, target: &Target) -> Option<String> {
    let Target::Domain(name, _) = target else {
        return None;
    };
    match nets.used_site(&socks5::Target::Domain(name.clone()))? {
        UsedHit::Host { name, .. } | UsedHit::Conflict { name } => Some(name),
    }
}

/// The journal line for the first dropped frame to `name` in a stream.
pub(crate) fn dropped_line(name: &str) -> String {
    format!("udp to site {name} dropped, sites use TCP")
}

#[cfg(test)]
#[path = "gateway_tests.rs"]
mod tests;
