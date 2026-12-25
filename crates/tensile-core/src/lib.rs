//! Tensile Studio engine in Rust: agents, streaming model APIs, the tool loop, prompts, skills, memory,
//! permissions, runs, workspace, git and dev servers. Used by `tensile-app` (egui) and `tensilectl`.
//!
//! OWNERSHIP (parallel build): foundation = paths settings keychain service_keys home skills memory prompts
//! permissions rust_anything file_blocks text attachments | execution = shell recorder discovery exec usage |
//! project = workspace git devserver. `model` is frozen: add fields only with `#[serde(default)]`.

pub mod model;
// foundation
pub mod paths;
pub mod settings;
pub mod keychain;
pub mod service_keys;
pub mod home;
pub mod skills;
pub mod memory;
pub mod prompts;
pub mod permissions;
pub mod rust_anything;
pub mod file_blocks;
pub mod text;
pub mod attachments;
pub mod markdown;
pub mod transcribe;
pub mod compaction;
pub mod updates;
pub mod ping;
pub mod ponytail;
pub mod obscura;
pub mod cli_versions;
pub mod cloud;
pub mod mcp;
// execution
pub mod shell;
pub mod recorder;
pub mod discovery;
pub mod exec;
pub mod usage;
// project
pub mod workspace;
pub mod board;
pub mod git;
pub mod devserver;
pub mod github;
// advisor
pub mod advisor;
// thinking-orb animations (thinking-orbs engine in QuickJS)
pub mod orbs;

pub use model::*;
