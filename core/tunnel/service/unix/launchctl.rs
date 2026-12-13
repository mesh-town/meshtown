//! `launchctl` with a time limit. The program and the limits are fields, so that a test can use a script.

use std::time::Duration;

use anyhow::Context;

use super::sys_files::wait_until;
use super::timed::{run_timed, Ran};

/// How long `print` may take.
pub(in crate::tunnel) const QUERY_WAIT: Duration = Duration::from_secs(10);
/// How long `bootstrap` and `bootout` may take.
pub(in crate::tunnel) const CHANGE_WAIT: Duration = Duration::from_secs(30);

pub(in crate::tunnel) struct Launchctl {
    pub(in crate::tunnel) program: &'static str,
    pub(in crate::tunnel) query: Duration,
    pub(in crate::tunnel) change: Duration,
}

impl Launchctl {
    pub(in crate::tunnel) const SYSTEM: Launchctl = Launchctl {
        program: "/bin/launchctl",
        query: QUERY_WAIT,
        change: CHANGE_WAIT,
    };

    fn run(&self, args: &[&str], wait: Duration) -> anyhow::Result<Ran> {
        run_timed(self.program, args, None, wait).context("launchctl did not run")
    }

    /// One try to load the service; the error holds the text of `launchctl`.
    pub(in crate::tunnel) fn bootstrap(&self, plist: &str) -> anyhow::Result<()> {
        let ran = self.run(&["bootstrap", "system", plist], self.change)?;
        let why = ran.stderr.trim();
        anyhow::ensure!(ran.done, "launchctl could not load the service: {why}");
        Ok(())
    }

    /// The manager lists the service. A `print` that does not answer in time is an error, not "not loaded".
    pub(in crate::tunnel) fn loaded(&self, label: &str) -> anyhow::Result<bool> {
        Ok(self
            .run(&["print", &format!("system/{label}")], self.query)?
            .done)
    }

    /// Ends the service and waits until the manager forgets it. A `bootout` that did not answer in time does not
    /// cancel the wait: the service may have gone.
    pub(in crate::tunnel) fn unload(
        &self,
        label: &str,
        gone_in: Duration,
        step: Duration,
    ) -> anyhow::Result<()> {
        let ran = self.run(&["bootout", &format!("system/{label}")], self.change);
        // `bootout` ends the service after it returns: wait until the manager forgets it.
        let gone = wait_until(gone_in, step, || !self.loaded(label).unwrap_or(true));
        let why = match &ran {
            Ok(ran) => ran.stderr.trim().to_string(),
            Err(e) => format!("{e:#}"),
        };
        anyhow::ensure!(gone, "launchctl could not unload the service: {why}");
        Ok(())
    }
}

#[cfg(test)]
#[path = "launchctl_tests.rs"]
mod tests;
