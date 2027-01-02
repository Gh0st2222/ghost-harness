//! The agent: model access, tools, permissions, sessions and undo.

/// Which app this core is built into: "ghost" or "patrol". Chooses the Pro service and the gateway's product name.
pub const PRODUCT: &str = "ghost";

pub mod account;
pub mod check;
pub mod checkpoint;
pub mod config;
pub mod disk;
pub mod document;
pub mod engine;
pub mod git;
pub mod github;
pub mod history;
pub mod hours;
pub mod instructions;
pub mod keep;
pub mod local;
pub mod mcp;
pub mod models;
pub mod night;
pub mod notes;
pub mod pace;
pub mod page;
pub mod perm;
pub mod pro;
pub mod provider;
pub mod reader;
pub mod recall;
pub mod road;
pub mod said;
pub mod score;
pub mod search;
pub mod secrets;
pub mod services;
pub mod shell;
pub mod spare;
pub mod stuck;
pub mod suggest;
pub mod team;
pub mod tools;
pub mod types;
pub mod undo;
pub mod update;
pub mod upload;
pub mod util;
pub mod web;
pub mod wire;

pub use config::Settings;
/// Browsers of this family bring the user's sign-ins along.
pub const SIGNED: ghost_browser::yours::Family = ghost_browser::yours::Family::Firefox;
pub use engine::{Engine, Event};
pub use history::Entry;
