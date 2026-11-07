//! A stand-in for `SystemElevate` in tests of the code that starts the helper.

#![cfg(test)]

use std::collections::VecDeque;
use std::sync::Mutex;

use super::command::ElevateError;
use super::late::LateRefusal;
use super::system::Elevate;
use crate::tunnel::HelperArgs;

/// Answers from a queue (`Ok` when it is empty) and remembers the command lines it was asked for.
#[derive(Default)]
pub(crate) struct FakeElevate {
    answers: Mutex<VecDeque<Result<(), ElevateError>>>,
    calls: Mutex<Vec<Vec<String>>>,
    /// Refusals to deliver late, one per start that gets one.
    late: Mutex<VecDeque<ElevateError>>,
}

impl FakeElevate {
    pub(crate) fn answering(answers: Vec<Result<(), ElevateError>>) -> Self {
        Self {
            answers: Mutex::new(answers.into()),
            calls: Mutex::default(),
            late: Mutex::default(),
        }
    }

    /// The next successful start is followed by this refusal.
    pub(crate) fn then_refusing_late(self, error: ElevateError) -> Self {
        self.late.lock().unwrap().push_back(error);
        self
    }

    pub(crate) fn calls(&self) -> Vec<Vec<String>> {
        self.calls.lock().unwrap().clone()
    }
}

impl Elevate for FakeElevate {
    fn spawn_helper(&self, args: &HelperArgs) -> Result<LateRefusal, ElevateError> {
        self.calls.lock().unwrap().push(args.argv());
        self.answers.lock().unwrap().pop_front().unwrap_or(Ok(()))?;
        let Some(error) = self.late.lock().unwrap().pop_front() else {
            return Ok(LateRefusal::none());
        };
        let (tx, late) = LateRefusal::channel();
        let _ = tx.send(error);
        Ok(late)
    }
}
