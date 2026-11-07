//! A stand-in for `SystemElevate` in tests of the code that starts the helper.

#![cfg(test)]

use std::collections::VecDeque;
use std::sync::Mutex;

use super::command::ElevateError;
use super::system::Elevate;
use crate::tunnel::HelperArgs;

/// Answers from a queue (`Ok` when it is empty) and remembers the command lines it was asked for.
#[derive(Default)]
pub(crate) struct FakeElevate {
    answers: Mutex<VecDeque<Result<(), ElevateError>>>,
    calls: Mutex<Vec<Vec<String>>>,
}

impl FakeElevate {
    pub(crate) fn answering(answers: Vec<Result<(), ElevateError>>) -> Self {
        Self {
            answers: Mutex::new(answers.into()),
            calls: Mutex::default(),
        }
    }

    pub(crate) fn calls(&self) -> Vec<Vec<String>> {
        self.calls.lock().unwrap().clone()
    }
}

impl Elevate for FakeElevate {
    fn spawn_helper(&self, args: &HelperArgs) -> Result<(), ElevateError> {
        self.calls.lock().unwrap().push(args.argv());
        self.answers.lock().unwrap().pop_front().unwrap_or(Ok(()))
    }
}
