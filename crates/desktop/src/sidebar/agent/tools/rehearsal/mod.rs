//! A rehearsal of a whole run, for the times a real one cannot be had: the harness's own loop, the real tools of the signed-in Notion
//! session, and a small Notion in place of the person's (`workspace.rs`), with the models answered by hand (`rpc.rs`). It tests what a
//! run does and in what order, not Notion's answers, and not the speed of a real model.
//!
//! `SID_REHEARSAL_DIR` names a folder holding `goal.txt`. The run writes `req-NNN-<kind>.md` there, one at a time, and waits for
//! `resp-NNN.txt`; when it ends it writes `report.md`.
//!
//! ```text
//! SID_REHEARSAL_DIR=/tmp/rehearsal cargo test -p desktop rehearse -- --ignored --nocapture
//! ```

mod driver;
mod rpc;
mod workspace;
mod world;

#[test]
#[ignore = "answered by hand: SID_REHEARSAL_DIR names the folder the requests and answers go through"]
fn rehearse_a_run() {
    driver::rehearse();
}
