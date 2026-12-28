// SPDX-License-Identifier: MIT OR Apache-2.0
//! Per-job resource policy. No global mutable state.
use std::num::NonZeroUsize;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobConfig {
    pub max_threads: NonZeroUsize,
}

impl Default for JobConfig {
    fn default() -> Self {
        Self {
            max_threads: NonZeroUsize::MIN,
        }
    }
}
pub mod generation;
pub mod mesh;
