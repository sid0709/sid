//! The UniFFI interface of the iOS and Android apps to what Sid shares: browser-core's tab model
//! and profile, the address bar's rules, the ad and tracker blocker, HTTPS-first, the list of
//! downloads and the seam for sync. The apps own what the system must own: one web view per
//! tab, the screens, the transfers.
//!
//! - `tabs`: regular and private tabs, the session
//! - `library`: bookmarks with folders, history, the reading list, shortcuts, settings, what a
//!   site may use, and the address bar's suggestions
//! - `omnibox`: the address bar's rules, the host to show and whether a page is secure
//! - `shields`: the lists, the iOS content blocker rules and the engine Android asks
//! - `https`: asking for HTTPS first
//! - `downloads`: the list of downloads
//! - `pages`: the error page
//! - `sync`: the account client, tabs from other devices and Send to device
//! - `agent`: the person's missions, as the harness runs them on the app's web view

uniffi::setup_scaffolding!();

mod agent;
mod downloads;
mod files;
mod https;
mod library;
mod omnibox;
mod pages;
mod shields;
mod sync;
mod tabs;
