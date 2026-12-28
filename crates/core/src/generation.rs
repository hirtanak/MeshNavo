// SPDX-License-Identifier: MIT OR Apache-2.0
//! Shared job controls for the optional generators.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Error {
    Invalid { index: usize, reason: &'static str },
    Intersection { first: usize, second: usize },
    Limit,
    Cancelled,
    Validation(String),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{self:?}")
    }
}
impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;
/// Returning false requests cancellation. Percent is local to this invocation.
pub type Progress<'a> = &'a mut dyn FnMut(u8) -> bool;
pub fn checkpoint(report: Progress<'_>, percent: u8) -> Result<()> {
    if report(percent) {
        Ok(())
    } else {
        Err(Error::Cancelled)
    }
}
pub const MAX_ELEMENTS: usize = 1_000_000;
