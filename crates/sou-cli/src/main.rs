//! The command-line interface of `sou`, a personal tool to track where money
//! goes, in euros.
//!
//! This crate builds the `sou` binary. It handles user interaction: reading
//! commands and printing results. It holds no domain rules and no persistence
//! code: it calls `sou-store` to load and save data, and `sou-core` to compute
//! (see `docs/adr/0002-no-storage-trait-in-core.md`).
//!
//! Domain terms (Expense, Amount, Category, Label, Date, Report) are defined
//! in `GLOSSARY.md`, at the root of the repository.

fn main() {
    println!("A sou is a sou!");
}
