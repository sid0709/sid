//! External control: other programs on this computer (the `sid` command, `sid mcp` for AI apps)
//! drive Sid's regular windows over a socket in its data folder, once the person turned it on
//! and allowed each program. Off by default; private windows are never reachable.
//!
//! A program can also start a Sid of its own (`sid launch`, see `launch`): that one is owned by
//! the program, runs in a data folder of its own and asks nobody.

mod agent_cli;
pub(crate) mod approvals;
pub(crate) mod cli;
pub(crate) mod client;
pub(crate) mod identity;
pub(crate) mod launch;
pub(crate) mod mcp;
pub(crate) mod protocol;
pub(crate) mod server;
pub(crate) mod session;
pub(crate) mod tools;
