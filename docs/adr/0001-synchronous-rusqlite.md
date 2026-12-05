# Synchronous rusqlite for storage, despite a future async API

`sou-store` talks to SQLite through `rusqlite`, synchronously. The API planned for phase 7 will be async (`axum`), which makes async `sqlx` look like the obvious choice. We still chose `rusqlite` because the CLI phases have no use for async, and learning async at the same time as the rest of Rust would mean learning two hard things at once. SQLite is a local file and its queries are fast, so the API will call the synchronous store from `tokio::task::spawn_blocking`.

## Considered Options

- **`sqlx`**: async, with queries checked at compile time. It would force a `tokio` runtime into the CLI from day one.
- **An ORM (`diesel`, `sea-orm`)**: hides the SQL, which is part of what this project is meant to teach.

## Consequences

Moving to `sqlx` later would mean rewriting `sou-store`, but not `sou-core` (see [0002](./0002-no-storage-trait-in-core.md)).
