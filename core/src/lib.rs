//! KnownFile: which file is it? This is the one place where page, command and list agree.
//!
//! Nothing here reads a disk or asks the network. `ask` takes a question as JSON and gives the answer as JSON;
//! if it needs a piece of the list, it says which one.
//!
//! The rule above all others: when something is missing or damaged, the answer is "no answer yet", never a weaker one.
#![cfg_attr(target_arch = "wasm32", no_std)] // keeps the module for the page small
#![deny(unsafe_op_in_unsafe_fn)]

extern crate alloc;

pub mod ask;
pub mod cloth;
mod cut;
pub mod day;
#[cfg(target_arch = "wasm32")]
mod door;
pub mod github;
pub mod json;
pub mod judge;
pub mod list;
pub mod name;
#[cfg(not(target_arch = "wasm32"))]
pub mod pe;
pub mod sha;

pub use ask::ask;
