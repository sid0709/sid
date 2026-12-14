//! The model calls a run waits on are watched by the harness now (`sid_harness::conduct::watch`,
//! docs/agent-core.md H2.4.2): it says how long a call takes, hears Stop at once and says in words
//! what went wrong. The plans' programs are stopped with the run through the hook the app hands
//! it (`agent_settings::stop_calls_with`).

pub(super) use sid_harness::conduct::watch::{Watch, Watched, run_failure};
