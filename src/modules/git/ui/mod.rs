mod blame;
mod compare;
mod graph;
mod highlight;
mod hunk;
mod log;
mod main;
mod modals;
#[cfg(test)]
mod tests;
mod text;

pub(crate) use main::render_git;
