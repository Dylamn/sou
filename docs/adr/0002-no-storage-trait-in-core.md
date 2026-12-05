# No storage trait in sou-core

`sou-core` holds the pure domain: its types, its rules and the Report calculation, with no I/O. A hexagonal architecture would also give it a repository trait for `sou-store` to implement. We don't. `sou-store` depends on `sou-core` and works with its types directly. Front-ends (`sou-cli`, later `sou-api`) call `sou-store` to load and save data, and `sou-core` to compute. With only one storage backend, a trait would describe a choice that doesn't exist. Testing doesn't need one either: `sou-store` is tested against an in-memory SQLite database. We'll add the trait if a second backend ever appears.

## Consequences

Each front-end repeats the same short sequences (load from the store, compute in the core, save). If those sequences grow, move them into a shared `sou-app` crate instead of duplicating them.
