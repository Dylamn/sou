# Roadmap

`sou` tracks where my money goes. It starts as a CLI, becomes an API, and then gets an Angular front-end.

Each phase is broken into GitHub issues when it starts, not before. Each issue gets its own branch and pull request (with `Closes #n`). Domain terms are defined in [GLOSSARY.md](./GLOSSARY.md), and architecture decisions are in [docs/adr/](./docs/adr/).

## Crates

```
sou-core    pure domain: types, rules, Report calculation. No I/O.
  ↑
sou-store   SQLite persistence (rusqlite, synchronous)
  ↑
sou-cli     the `sou` binary
sou-api     (phase 7) HTTP API
```

`sou-core` never depends on the other crates.

## Phase 0: Setup

**Goal:** a workspace that builds, tests and checks itself on every pull request.

- Settings shared across the workspace in the root `Cargo.toml` (edition, dependency versions, lints), inherited by each crate
- Crates `sou-core` (lib), `sou-store` (lib) and `sou-cli` (binary `sou`), wired together
- GitHub Actions CI: `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test` on every pull request and every push to `main`
- `main` protected: CI must pass before a merge

**Done when:** `cargo run --bin sou` runs, and a pull request that fails fmt, clippy or a test can't be merged.

## Phase 1: MVP CLI

**Goal:** answer "how much did I spend, per Category, per month?"

- `sou category add <name>`, `sou category list`. Categories are flat, and an unknown Category is refused.
- `sou add <amount> <category> <label> [--date YYYY-MM-DD]`, with today as the default Date
- `sou list [--month YYYY-MM]` and `sou report [--month YYYY-MM]`, with the current month as the default
- `sou delete <id>`. There is no edit yet: delete and re-add instead.
- The Report shows one line per Category with spending, largest first, with each one's share of the month and a total line
- Amounts are typed as `12.50`, `12,50` or `12`, and displayed as `12.50 €`
- The database lives in the OS data directory and can be overridden with `--db <path>` or `SOU_DB`. The schema is versioned by migrations from the very first table.
- Tests: TDD in `sou-core`, an in-memory SQLite database for `sou-store`, and a few end-to-end tests for `sou-cli`

**Done when:** I can record a month of my real Expenses and read that month's Report.

## Phase 2: Bank CSV import

**Goal:** stop typing every Expense by hand.

- Import my bank's CSV export
- Detect duplicates: importing the same file twice adds each Expense only once

**To settle when the phase starts:** the bank's CSV format, how imported lines get a Category, and whether to import past history.

**Done when:** a month of Expenses comes in from one CSV file, and importing the same file again changes nothing.

## Phase 3: Comfort

- `sou edit <id>`
- Date shortcuts (`--date yesterday`, …)
- Comparing several months
- Renaming and deleting Categories
- Sub-categories (to decide)

## Phase 4: Budgets

**Goal:** answer "am I within my budget for each Category?"

- A monthly budget per Category
- The Report shows spent vs budget, and what's left (which can go below zero)

## Phase 5: Income and savings

**Goal:** answer "how much do I save each month?"

- Record income
- Monthly savings: income minus Expenses

## Phase 6: Recurring expenses

**Goal:** answer "which Expenses come back every month?" (rent, subscriptions)

**To settle when the phase starts:** whether recurring Expenses are declared by hand or detected automatically.

## Phase 7: API

- `sou-api`: an HTTP API with `axum` (async) exposing everything above
- It reuses `sou-core` and `sou-store` unchanged, calling the store through `spawn_blocking` ([ADR 0001](./docs/adr/0001-synchronous-rusqlite.md))
- Single user, self-hosted

## Phase 8: Angular front-end

- A separate Angular app that consumes the API

## Out of scope

- Multiple users
- Multiple currencies
- Accounts (checking, savings, cards)
