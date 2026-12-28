// SPDX-License-Identifier: MIT OR Apache-2.0
use meshnavo_core::JobConfig;

#[derive(Debug, Default)]
pub struct Engine {
    config: JobConfig,
}

impl Engine {
    pub fn new(config: JobConfig) -> Self {
        Self { config }
    }
    pub fn config(&self) -> JobConfig {
        self.config
    }
}
