//! Retry- und Session-Resume-Logik (Plan §6 / §10.7).

use crate::constants::{ErrorCode, SelectedPath};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RetryAttempt {
    FirstSamePath,
    SecondSwitchPath,
    Exhausted,
}

/// Zählt Versuche gemäß Plan: zuerst gleicher Pfad, dann Pfadwechsel, dann Abbruch.
#[derive(Debug, Clone, Copy, Default)]
pub struct PathAwareRetry {
    count: u8,
}

impl PathAwareRetry {
    pub fn next(&mut self, alternate_available: bool) -> RetryAttempt {
        self.count = self.count.saturating_add(1);
        match self.count {
            1 => RetryAttempt::FirstSamePath,
            2 if alternate_available => RetryAttempt::SecondSwitchPath,
            2 => RetryAttempt::Exhausted,
            _ => RetryAttempt::Exhausted,
        }
    }

    pub fn terminal_error(&self) -> ErrorCode {
        ErrorCode::Timeout
    }
}

/// Welcher Pfad für den nächsten Versuch genutzt wird.
pub fn path_for_retry(
    current: SelectedPath,
    attempt: RetryAttempt,
    alternate: SelectedPath,
) -> SelectedPath {
    match attempt {
        RetryAttempt::FirstSamePath => current,
        RetryAttempt::SecondSwitchPath => alternate,
        RetryAttempt::Exhausted => current,
    }
}
