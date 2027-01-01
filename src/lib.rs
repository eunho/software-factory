//! SDLC Software Factory: a persistent team of coding-agent seats for a git
//! repository, with a durable queue and an autonomous SDLC phase contract.

pub mod actions;
pub mod agent;
pub mod branch;
pub mod checkout;
pub mod checks;
#[cfg(test)]
#[path = "../tests/support/clean_env.rs"]
mod clean_env;
pub mod cli;
pub mod dashboard;
pub mod errors;
pub mod gate;
pub mod hub;
pub mod issues;
pub mod limits;
pub mod machines;
pub mod merging;
pub mod outside;
pub mod private;
pub mod projects;
pub mod proof;
pub mod questions;
pub mod queue;
pub mod runner;
pub mod runs;
pub mod sdlc;
pub mod service;
pub mod skills;
pub mod specs;
pub mod state;
pub mod supervise;
pub mod team;
pub mod tickets;
pub mod update;
pub mod util;
pub mod watchdog;
pub mod yolo;
pub mod bundled {
    include!(concat!(env!("OUT_DIR"), "/bundled.rs"));
}

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const PRODUCT_NAME: &str = "SDLC Software Factory";
