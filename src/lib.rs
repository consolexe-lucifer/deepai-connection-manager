//! Core (non-UI) logic for DeepAI Connection Manager.
//!
//! The GUI lives in the binary crate. This library holds pure, testable
//! pieces: profile validation/import, DPAPI storage, the explicit proxy
//! check runner and the verified launcher for the original client.

pub mod checker;
pub mod icon;
pub mod launcher;
pub mod logger;
pub mod model;
pub mod process_env;
pub mod secure;
pub mod storage;
pub mod ui;
pub mod util;

/// Product version shown in the UI and in the version resource.
pub const VERSION: &str = "1.0.0";
