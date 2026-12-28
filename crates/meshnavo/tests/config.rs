// SPDX-License-Identifier: MIT OR Apache-2.0
use meshnavo::{Engine, JobConfig};
#[test]
fn independent_jobs() {
    let first = Engine::default();
    let second = Engine::new(JobConfig {
        max_threads: 4.try_into().unwrap(),
    });
    assert_eq!(first.config().max_threads.get(), 1);
    assert_eq!(second.config().max_threads.get(), 4);
}

#[cfg(feature = "diagnostics")]
#[test]
fn optional_diagnostics() {
    assert_eq!(
        meshnavo::diagnostics::describe(Engine::default().config()),
        "max_threads=1"
    );
}
