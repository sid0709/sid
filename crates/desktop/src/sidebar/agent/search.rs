//! Where a run starts from what the web search found, and which pages are its task's, live in the
//! harness (`sid_harness::sites`, docs/agent-core.md H2.2); the search itself is the conductor's
//! (`sid_harness::conduct::search`, H2.4.2). The browser names the one it asks here.

pub(super) use sid_harness::sites::same_page;
