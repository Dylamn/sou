//! The pure domain of `sou`, a personal tool to track where money goes, in euros.
//!
//! This crate holds the domain types, their rules and the Report calculation.
//! It performs no I/O: persistence and user interaction belong to the crates
//! that depend on it, and `sou-core` never depends on them.
//!
//! Domain terms (Expense, Amount, Category, Label, Date, Report) are defined
//! in `GLOSSARY.md`, at the root of the repository.
mod amount;
mod category;

pub use amount::{Amount, AmountError};
pub use category::{Category, CategoryError};

