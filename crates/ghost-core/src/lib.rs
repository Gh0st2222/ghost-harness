//! The agent: model access, tools, permissions, sessions and undo.

pub mod check;
pub mod checkpoint;
pub mod config;
pub mod document;
pub mod engine;
pub mod git;
pub mod history;
pub mod instructions;
pub mod mcp;
pub mod models;
pub mod perm;
pub mod provider;
pub mod search;
pub mod secrets;
pub mod shell;
pub mod tools;
pub mod types;
pub mod undo;
pub mod util;
pub mod web;

pub use config::Settings;
pub use engine::{Engine, Event};
pub use history::Entry;
