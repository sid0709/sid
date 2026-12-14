//! One chat's thread lives in the harness now (`sid_harness::chat`, docs/agent-core.md H2.1): what the
//! person said and how each run ended, told to the next run. It is named here where the panel's
//! code names it.

pub(crate) use sid_harness::chat::{Chat, Ending};
