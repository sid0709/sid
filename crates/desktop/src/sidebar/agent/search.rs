//! The web search asked while the run gets ready, and where a run starts from what it found, live
//! in the harness now (`sid_harness::conduct::search`, docs/agent-core.md H2.4.2, and
//! `sid_harness::sites`, H2.2). They are named here where the run's code names them.

pub(super) use sid_harness::conduct::search::{DRAFT_WAIT, SEARCH_WAIT, start};
pub(super) use sid_harness::sites::{is_home, on_task_site, result_line, same_page, search_start};
