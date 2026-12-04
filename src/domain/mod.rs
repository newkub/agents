//! Domain layer — pure models and operations. No I/O, no framework deps.

pub mod git;
pub mod models;
pub mod operations;
#[cfg(test)]
mod tests;
