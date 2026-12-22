//! All application logic: storage, scheduling and quiz generation.
//!
//! This crate must not depend on `tauri` or `rmcp`. It never reads the clock or a global random
//! number generator: callers pass a [`clock::Clock`] and an RNG.

pub mod backup;
pub mod card;
pub mod claude;
pub mod clock;
pub mod db;
mod error;
pub mod popup;
pub mod queue;
pub mod quiz;
pub mod settings;
pub mod srs;
pub mod stats;
pub mod tag;
pub mod transfer;

pub use error::{Error, Result};
pub use rusqlite::Connection;
