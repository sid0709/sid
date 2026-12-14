//! The decision model that routes a request and checks the screen lives in the harness now
//! (`sid_harness::decisions`, docs/agent-core.md H2.2). It is named here where the run's code names
//! it; the run gives it whose key it is and the key (`options.rs`).

pub(super) use sid_harness::decisions::Decisions;
