//! OpenAPI → OpenCollection 1.0 generator (`x api sync`).
//!
//! Java services only expose springdoc `/v3/api-docs` plus the
//! `x-java-handler` extension; this module reads that contract and writes
//! Bruno-compatible request files that mirror the code module layout.

mod cli;
mod generator;
mod json;
mod model;
mod names;
mod openapi;
mod source_index;

pub use cli::{SyncOutcome, run, sync};
