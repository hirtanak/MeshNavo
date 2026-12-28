// SPDX-License-Identifier: MIT OR Apache-2.0
//! Minimal diagnostic sample for optional module tests.
pub fn describe(config: meshnavo_core::JobConfig) -> String {
    format!("max_threads={}", config.max_threads)
}
