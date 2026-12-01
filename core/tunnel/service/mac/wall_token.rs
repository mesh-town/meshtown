//! The token of the packet filter: the reference `enable` gave, kept in memory and in a file so that a
//! later run of the service can give it back.

use super::{Held, Pf, Wall};

impl<P: Pf + Held> Wall<P> {
    /// The token of this run, or else the one a dead run left in the file.
    pub(super) fn token_or_saved(&self, token: &mut Option<String>) {
        if token.is_none() {
            *token = self.pf.saved_token();
        }
    }

    /// Makes `token` one the filter holds: a token from the file is adopted only while the filter still holds it
    /// (after a reboot it is void), else the filter is turned on and the new token kept.
    pub(super) fn take_filter(&self, token: &mut Option<String>) -> anyhow::Result<()> {
        if let (None, Some(saved)) = (token.as_ref(), self.pf.saved_token()) {
            if self.pf.holds(&saved)? {
                *token = Some(saved);
            }
        }
        if token.is_none() {
            let taken = self.pf.enable()?;
            if let Err(e) = self.pf.save_token(Some(&taken)) {
                tracing::warn!("cannot keep the pf token: {e:#}");
            }
            *token = Some(taken);
        }
        Ok(())
    }

    /// A saved token the filter does not know is nothing to give back; only the file goes.
    pub(super) fn give_back(&self, token: &str, from_memory: bool) -> anyhow::Result<()> {
        if from_memory {
            return self.release_and_forget(token);
        }
        match self.pf.holds(token) {
            Ok(false) => self.pf.save_token(None),
            Ok(true) => self.release_and_forget(token),
            Err(e) => {
                tracing::warn!("cannot ask the packet filter about the token: {e:#}");
                self.release_and_forget(token)
            }
        }
    }

    /// The file goes whether or not the release worked: a token the filter does not know must not block every later try.
    pub(super) fn release_and_forget(&self, token: &str) -> anyhow::Result<()> {
        let released = self.pf.release(token);
        let forgotten = self.pf.save_token(None);
        released.and(forgotten)
    }
}
