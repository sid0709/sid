//! The guard of a run's thread lives in the harness now (`sid_harness::mission::guarded`,
//! docs/agent-core.md H2.1): a bug in a run ends that run, not the browser. It is named here where
//! the run's code names it.

pub(super) use sid_harness::mission::guarded;
