//! The read half of a gateway stream that this node serves itself (a connection marked `direct`): a frame to a
//! name the guest uses never reaches the gateway, so it never reaches DNS or the network.
//!
//! What it does: reads the bytes of the client, gives them to the frame filter and hands the gateway only the
//! frames that passed, unchanged. It reads from the client only when it holds no frame to give out.
//! What it does not do: it does not parse frames (`gateway` does) and does not serve them.

use std::io::{Error, ErrorKind, Result};
use std::pin::Pin;
use std::task::{ready, Context, Poll};

use tokio::io::{AsyncRead, ReadBuf};

use crate::exit::udpgw_codec::Target;
use crate::node::output::say;
use crate::proxy::front::NetDirectory;
use crate::transport::net::BoxRecv;

use super::gateway::{dropped_line, used_name, FrameGate, Step};

/// The bytes read from the client at once.
const CHUNK: usize = 8 * 1024;

/// `recv` with the filter after it.
pub(crate) fn gate_recv(recv: BoxRecv, nets: NetDirectory, tag: &'static str) -> BoxRecv {
    Box::new(GatedRecv {
        inner: recv,
        gate: FrameGate::default(),
        chunk: Chunk::new(),
        sent: 0,
        ended: false,
        nets,
        tag,
    })
}

/// Bytes read from the client that the filter has not taken yet: `bytes[taken..filled]`.
struct Chunk {
    bytes: Vec<u8>,
    filled: usize,
    taken: usize,
}

impl Chunk {
    fn new() -> Chunk {
        Chunk {
            bytes: vec![0; CHUNK],
            filled: 0,
            taken: 0,
        }
    }

    fn rest(&self) -> &[u8] {
        &self.bytes[self.taken..self.filled]
    }
}

struct GatedRecv<R> {
    inner: R,
    gate: FrameGate,
    chunk: Chunk,
    /// Bytes of the passed frame that the gateway already has.
    sent: usize,
    /// The client ended its side.
    ended: bool,
    nets: NetDirectory,
    tag: &'static str,
}

impl<R: AsyncRead + Unpin> GatedRecv<R> {
    /// Gives out the next bytes of the passed frame that waits, if any.
    fn give_frame(&mut self, out: &mut ReadBuf<'_>) {
        let frame = self.gate.frame();
        let part = &frame[self.sent..];
        let n = part.len().min(out.remaining());
        out.put_slice(&part[..n]);
        self.sent += n;
        if self.sent == frame.len() {
            self.gate.release();
            self.sent = 0;
        }
    }

    /// Gives the bytes that wait to the filter, up to the end of one frame.
    fn filter(&mut self) -> Result<()> {
        let nets = &self.nets;
        let used = |target: &Target| used_name(nets, target);
        let (taken, step) = self.gate.feed(self.chunk.rest(), &used);
        self.chunk.taken += taken;
        match step {
            Step::Bad => return Err(Error::new(ErrorKind::InvalidData, "bad gateway frame")),
            Step::Dropped(Some(name)) => say(self.tag, dropped_line(&name)),
            Step::Dropped(None) | Step::More | Step::Frame => {}
        }
        Ok(())
    }

    /// Reads the next bytes of the client. `Ready(false)`: the client ended its side.
    fn refill(&mut self, cx: &mut Context<'_>) -> Poll<Result<bool>> {
        let mut buf = ReadBuf::new(&mut self.chunk.bytes);
        ready!(Pin::new(&mut self.inner).poll_read(cx, &mut buf))?;
        self.chunk.filled = buf.filled().len();
        self.chunk.taken = 0;
        Poll::Ready(Ok(self.chunk.filled > 0))
    }
}

impl<R: AsyncRead + Unpin> AsyncRead for GatedRecv<R> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        out: &mut ReadBuf<'_>,
    ) -> Poll<Result<()>> {
        let this = &mut *self;
        while out.remaining() > 0 {
            if this.gate.has_frame() {
                this.give_frame(out);
                return Poll::Ready(Ok(()));
            }
            if !this.chunk.rest().is_empty() {
                this.filter()?;
            } else if this.ended || !ready!(this.refill(cx))? {
                this.ended = true;
                this.gate.discard_partial();
                break;
            }
        }
        Poll::Ready(Ok(()))
    }
}

#[cfg(test)]
#[path = "gateway_recv_tests.rs"]
mod tests;
