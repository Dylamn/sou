//! Persistence for `sou`, a personal tool to track where money goes, in euros.
//!
//! This crate saves and loads the domain types of `sou-core` in a SQLite
//! database. It holds no domain rules: those, along with the Report
//! calculation, belong to `sou-core`. Front-ends call this crate to load and
//! save data, and `sou-core` to compute.
//!
//! It works with the `sou-core` types directly, without a storage trait in
//! between (see `docs/adr/0002-no-storage-trait-in-core.md`). Access to SQLite
//! is synchronous, through `rusqlite` (see
//! `docs/adr/0001-synchronous-rusqlite.md`).
//!
//! Domain terms (Expense, Amount, Category, Label, Date, Report) are defined
//! in `GLOSSARY.md`, at the root of the repository.
mod category;
mod database;
mod error;
mod migrations;

pub use category::insert_category;
pub use database::get_connection;
pub use error::StoreError;
pub use migrations::{MigrationError, migrate};
