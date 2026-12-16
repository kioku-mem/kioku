//! Repository checks that run before a commit is accepted.

pub mod changelog;
pub mod check;
pub mod deps;
pub mod dist;
pub mod dist_check;
pub mod docs;
pub mod message;
pub mod private;
pub mod report;
pub mod runner;
pub mod scan;
pub mod source;
pub mod stage;
pub mod terms;
pub mod text;
pub mod toml;
pub mod tools;
pub mod tree;
pub mod workspace;

pub use check::cli;

#[cfg(test)]
mod testutil;
