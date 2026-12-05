# Amounts are integer cents in our own Amount type

Floating-point numbers can't represent most decimal amounts exactly (`0.1 + 0.2 != 0.3`). So an Amount is stored and computed as a whole number of euro cents, inside our own `Amount(i64)` newtype. We could have used `rust_decimal`, but money handling is domain logic, and in this project we write domain logic ourselves. This is hard to change once real data is in the database.

## Considered Options

- **`f64`**: inexact.
- **`rust_decimal`**: correct, but a crate would be doing our domain work.

## Consequences

The inner type is `i64`, not `u64`, for two reasons: SQLite integers are signed 64-bit, and later calculations can go below zero (for example, how much budget is left in phase 4). That an Amount is positive is a rule of the `Amount` type, checked when a value is created; the integer type doesn't enforce it.
