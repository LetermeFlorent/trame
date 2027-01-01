mod alerts;
mod closing;
mod commands;
mod desk;
mod edits;
mod effects;
mod folders;
mod grids;
mod paste;
#[cfg(unix)]
#[path = "../support/private_state.rs"]
mod private_state;
mod programs;
mod quit;
#[path = "../support/random.rs"]
mod random;
mod reopen;
mod rerun;
mod restarts;
#[path = "../support/sandbox.rs"]
mod sandbox;
mod saved;
mod search;
mod sessions;
mod settings;
mod support;
mod tabs;
mod transfer;
mod update;
mod write;
