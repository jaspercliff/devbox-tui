mod blame;
mod compare;
mod graph;
mod highlight;
mod hunk;
mod keybar;
mod log;
mod main;
mod modals;
#[cfg(test)]
mod tests;

pub(crate) use main::render_git;
