//! The computer's clock, read in one place, lives in the harness now (`sid_harness::tools::clock`,
//! docs/agent-core.md H2.2): the timer of a task and the agent's `getCurrentTime` read it the same
//! way. It is named here where the app's code names it.

pub(crate) use sid_harness::tools::clock::{
    CurrentTime, TOOL_DESCRIPTION, TOOL_ID, get_current_time, tool_answer,
};
