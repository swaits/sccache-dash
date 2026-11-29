//! The server half of sccache-dash: it asks sccache for its counters, keeps their history and
//! serves the page that draws them.

pub mod advice;
pub mod app;
pub mod history;
pub mod http;
pub mod pretty;
pub mod stats;
pub mod systemd;
pub mod view;
