//! A stand-in for `SystemElevate` in tests of the code that starts the helper.

#![cfg(test)]

use std::collections::VecDeque;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use super::command::ElevateError;
use super::late::LateRefusal;
use super::system::Elevate;
use crate::tunnel::HelperArgs;

/// Answers from a queue (`Ok` when it is empty) and remembers the command lines it was asked for.
#[derive(Default)]
pub(crate) struct FakeElevate {
    answers: Mutex<VecDeque<Result<(), ElevateError>>>,
    calls: Mutex<Vec<Vec<String>>>,
    /// The hold flag of each start, in the order of `calls`.
    holds: Mutex<Vec<bool>>,
    /// Refusals to deliver late, one per start that gets one.
    late: Mutex<VecDeque<ElevateError>>,
    /// How many times a returned `LateRefusal` was cancelled.
    cancelled: Arc<AtomicUsize>,
    /// A cancel that does not succeed (the helper already runs as root): it counts, but answers `false`.
    cancel_fails: bool,
    /// An elevation that cannot `--restore` (the Windows service).
    no_restore: bool,
}

impl FakeElevate {
    pub(crate) fn answering(answers: Vec<Result<(), ElevateError>>) -> Self {
        Self {
            answers: Mutex::new(answers.into()),
            calls: Mutex::default(),
            holds: Mutex::default(),
            late: Mutex::default(),
            cancelled: Arc::default(),
            cancel_fails: false,
            no_restore: false,
        }
    }

    /// The next successful start is followed by this refusal.
    pub(crate) fn then_refusing_late(self, error: ElevateError) -> Self {
        self.late.lock().unwrap().push_back(error);
        self
    }

    /// The cancel of every returned `LateRefusal` fails.
    pub(crate) fn failing_cancel(mut self) -> Self {
        self.cancel_fails = true;
        self
    }

    /// This elevation cannot run `--restore`.
    pub(crate) fn without_restore(mut self) -> Self {
        self.no_restore = true;
        self
    }

    pub(crate) fn cancels(&self) -> usize {
        self.cancelled.load(Ordering::SeqCst)
    }

    pub(crate) fn calls(&self) -> Vec<Vec<String>> {
        self.calls.lock().unwrap().clone()
    }

    /// The hold flag of each start; `false` for `--restore`.
    pub(crate) fn holds(&self) -> Vec<bool> {
        self.holds.lock().unwrap().clone()
    }
}

impl Elevate for FakeElevate {
    fn restores(&self) -> bool {
        !self.no_restore
    }

    fn spawn_helper(&self, args: &HelperArgs) -> Result<LateRefusal, ElevateError> {
        self.calls.lock().unwrap().push(args.argv());
        let hold = args.run_parts().is_some_and(|(_, _, hold)| hold);
        self.holds.lock().unwrap().push(hold);
        self.answers.lock().unwrap().pop_front().unwrap_or(Ok(()))?;
        let cancelled = self.cancelled.clone();
        let works = !self.cancel_fails;
        let cancel = move || {
            cancelled.fetch_add(1, Ordering::SeqCst);
            works
        };
        let Some(error) = self.late.lock().unwrap().pop_front() else {
            return Ok(LateRefusal::none().with_cancel(cancel));
        };
        let (tx, late) = LateRefusal::channel();
        let _ = tx.send(error);
        Ok(late.with_cancel(cancel))
    }
}
