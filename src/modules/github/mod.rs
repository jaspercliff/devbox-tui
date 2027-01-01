mod ai;
pub mod client;
pub(crate) mod constants;
mod module;
mod state;
#[cfg(test)]
mod tests;
mod ui;

/// Top-level tab index for the GitHub module (must match `App::active_tab`).
pub const TAB_INDEX: usize = 4;

pub use state::*;
