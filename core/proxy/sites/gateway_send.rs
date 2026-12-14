//! The write half of a gateway stream that goes to an exit: a frame to a name the guest uses never reaches it.
//!
//! What it does: gives every byte the client writes to the frame filter and writes to the exit only the frames
//! that passed, unchanged. It accepts at most one frame ahead of the exit, so a slow exit holds the client back.
//! What it does not do: it does not parse frames (`gateway` does) and does not choose the exit.

use std::io::{Error, ErrorKind, Result};
use std::pin::Pin;
use std::task::{ready, Context, Poll};

use tokio::io::AsyncWrite;

use crate::exit::udpgw_codec::Target;
use crate::node::output::say;
use crate::proxy::front::NetDirectory;
use crate::transport::net::BoxSend;

use super::gateway::{dropped_line, used_name, FrameGate, Step};

/// `send` with the filter in front. A stream that is not a gateway target must not be wrapped.
pub(crate) fn gate_send(send: BoxSend, nets: NetDirectory, tag: &'static str) -> BoxSend {
    Box::new(GatedSend {
        inner: send,
        gate: FrameGate::default(),
        sent: 0,
        nets,
        tag,
    })
}

struct GatedSend<W> {
    inner: W,
    gate: FrameGate,
    /// Bytes of the passed frame that the exit already took.
    sent: usize,
    nets: NetDirectory,
    tag: &'static str,
}

impl<W: AsyncWrite + Unpin> GatedSend<W> {
    /// Writes the passed frame that waits, if any, to the exit. `Pending`: the exit is not ready for it yet.
    fn drain(&mut self, cx: &mut Context<'_>) -> Poll<Result<()>> {
        while self.gate.has_frame() {
            let frame = self.gate.frame();
            let written = ready!(Pin::new(&mut self.inner).poll_write(cx, &frame[self.sent..]))?;
            self.sent += written;
            match (written, self.sent == frame.len()) {
                (0, _) => return Poll::Ready(Err(ErrorKind::WriteZero.into())),
                (_, true) => self.release(),
                (_, false) => {}
            }
        }
        Poll::Ready(Ok(()))
    }

    fn release(&mut self) {
        self.gate.release();
        self.sent = 0;
    }

    /// Takes bytes of `buf` through the filter: up to the end of the first frame that waits for the exit.
    fn judge(&mut self, buf: &[u8]) -> Result<(usize, Step)> {
        let nets = &self.nets;
        let used = |target: &Target| used_name(nets, target);
        match self.gate.feed(buf, &used) {
            (_, Step::Bad) => Err(Error::new(ErrorKind::InvalidData, "bad gateway frame")),
            (taken, Step::Dropped(Some(name))) => {
                say(self.tag, dropped_line(&name));
                Ok((taken, Step::More))
            }
            (taken, Step::Dropped(None)) => Ok((taken, Step::More)),
            (taken, step) => Ok((taken, step)),
        }
    }
}

impl<W: AsyncWrite + Unpin> AsyncWrite for GatedSend<W> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<Result<usize>> {
        let this = &mut *self;
        ready!(this.drain(cx))?;
        let mut taken = 0;
        while taken < buf.len() {
            let (n, step) = this.judge(&buf[taken..])?;
            taken += n;
            if step == Step::Frame && this.drain(cx)?.is_pending() {
                break;
            }
        }
        Poll::Ready(Ok(taken))
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<()>> {
        let this = &mut *self;
        ready!(this.drain(cx))?;
        Pin::new(&mut this.inner).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Result<()>> {
        let this = &mut *self;
        ready!(this.drain(cx))?;
        this.gate.discard_partial();
        Pin::new(&mut this.inner).poll_shutdown(cx)
    }
}

#[cfg(test)]
#[path = "gateway_send_tests.rs"]
mod tests;
