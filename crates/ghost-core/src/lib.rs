//! The agent: model access, tools, permissions, sessions and undo.

pub mod check;
pub mod checkpoint;
pub mod config;
pub mod document;
pub mod engine;
pub mod git;
pub mod github;
pub mod history;
pub mod instructions;
pub mod keep;
pub mod local;
pub mod mcp;
pub mod models;
pub mod notes;
pub mod pace;
pub mod perm;
pub mod provider;
pub mod road;
pub mod said;
pub mod score;
pub mod search;
pub mod secrets;
pub mod services;
pub mod shell;
pub mod spare;
pub mod tools;
pub mod types;
pub mod undo;
pub mod update;
pub mod upload;
pub mod util;
pub mod web;
pub mod wire;

pub use config::Settings;
pub use engine::{Engine, Event};
pub use history::Entry;
