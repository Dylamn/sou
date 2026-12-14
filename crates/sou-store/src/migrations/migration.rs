use std::num::IntErrorKind;
use rusqlite::Connection;

/// The content of every migration, embedded in the binary at compile time
/// with [`include_str!`] from the `sql/` directory next to this file.
///
/// [`include_str!`] cannot discover files, so each new migration must be
/// added here by hand.
///
/// # Conventions
///
/// - Each file is named `XXXX_description.sql`. This is a convention,
///   making explorers list the files in order, the code never reads it.
/// - Each file starts with the header `-- Revision: XXXX`, parsed by
///   [`revision`]: this is the source of truth, and it must match the
///   number in the file name.
/// - Revisions are unique and strictly positive. Keep the list in ascending
///   order.
/// - Never edit a migration that has already been applied to a database:
///   add a new one instead.
const MIGRATION_FILES: &[&str] = &[include_str!("./sql/0001_categories_table.sql")];

#[derive(Debug, Eq, PartialEq)]
pub enum MigrationError {
    /// File is malformed, main reason is that the file doesn't hold
    /// the required first line `-- Revision: XXXX`.
    MigrationMalformed,
    /// Revision number has been found but is not a valid unsigned integer.
    RevisionNumberMalformed { found: String },
    /// Revision number is too large to store (maximum value: [`u16::MAX`])
    RevisionNumberTooLarge,
    /// Revision number must be strictly positive, capped to [`u16::MAX`].
    RevisionNumberIsZero,
}

/// Bring the database schema up to date by applying, in order, every
/// migration it has not seen yet.
///
/// The schema version is stored in SQLite's `user_version` pragma and is
/// the revision number of the last migration applied (`0` on a fresh
/// database). The migrations come from `MIGRATION_FILES`, whose revisions
/// are read with [`revision`].
///
/// # Behavior
///
/// - Only migrations whose revision is strictly greater than `user_version`
///   are applied, in ascending revision order.
/// - Each migration and the update of `user_version` to its revision succeed
///   or fail together, inside one transaction: a failing migration leaves
///   the database at the last revision that fully applied.
/// - Calling it on an up-to-date database does nothing, so it is safe to
///   call at every start-up.
/// - The migrations are forward-only: there is no rollback.
///
/// # Errors
///
/// Fails if a migration file is malformed (see [`MigrationError`]) or if
/// SQLite rejects the SQL of a migration. Migrations that were applied
/// before the failing one are kept.
pub fn migrate(conn: &Connection) -> () {
    todo!()
}


/// Retrieve the SQLite `user_version` pragma, which holds the schema version.
fn get_user_version(conn: &Connection) -> rusqlite::Result<i64> {
    let user_version: i64 = conn.query_row("PRAGMA user_version", [], |row| row.get(0))?;

    Ok(user_version)
}

/// Increment the SQLite `user_version` pragma.
/// Primarily used after applying a migration, before a transaction being sent.
fn increment_user_version(conn: &Connection) -> rusqlite::Result<()> {
    let current_version = get_user_version(conn)?;
    let sql_statement = "PRAGMA user_version = {?1}";

    conn.execute(&sql_statement, [current_version + 1])?;
    Ok(())
}

/// Find and parse the revision number of a migration file,
/// which follows a particular semantic:
///
/// A migration file should start with a SQL comment like so:
/// - `-- Revision: 0001`
/// - `-- Revision: 1`
///
/// > Leading zeros are accepted.
///
fn revision(migration_content: &str) -> Result<u16, MigrationError> {
    let revision_number = migration_content
        .lines()
        .next()
        .ok_or(MigrationError::MigrationMalformed)?
        .trim()
        .strip_prefix("-- Revision:")
        .ok_or(MigrationError::MigrationMalformed)?
        .trim();

    if revision_number.is_empty() {
        return Err(MigrationError::MigrationMalformed);
    } else if !revision_number.as_bytes().iter().all(u8::is_ascii_digit) {
        return Err(MigrationError::RevisionNumberMalformed {
            found: revision_number.into(),
        });
    }

    let revision_number = revision_number.parse::<u16>().map_err(|err| {
        if err.kind() == &IntErrorKind::PosOverflow {
            return MigrationError::RevisionNumberTooLarge;
        }
        MigrationError::RevisionNumberMalformed {
            found: revision_number.to_owned(),
        }
    })?;

    if revision_number == 0 {
        return Err(MigrationError::RevisionNumberIsZero);
    }

    Ok(revision_number)
}

#[cfg(test)]
mod tests {
    use super::*;

    mod revision {
        use super::*;

        /// Utility function, which build a [`MigrationError::RevisionNumberMalformed`],
        /// binding the given string slice to the `found` property.
        fn malformed_number(found: &str) -> Result<u16, MigrationError> {
            Err(MigrationError::RevisionNumberMalformed {
                found: found.to_owned(),
            })
        }

        #[test]
        /// This test is important because it asserts that the
        /// migration files used by the code are well-formed,
        /// in a format perspective (SQL still can be invalid).
        fn migration_files_holds_a_valid_positive_revision_number() {
            for migration in MIGRATION_FILES {
                assert!(revision(migration).unwrap() > 0);
            }
        }

        #[test]
        fn revision_with_non_digit_characters_is_rejected() {
            let malformed_migration = "-- Revision: ooo1\n\
            CREATE TABLE foo (\n\
                id INTEGER PRIMARY KEY\n\
            );\n";

            assert_eq!(revision(malformed_migration), malformed_number("ooo1"));
        }

        #[test]
        fn empty_file_is_rejected() {
            assert_eq!(revision(""), Err(MigrationError::MigrationMalformed));
        }

        #[test]
        fn overflowing_revision_number_does_not_panic() {
            assert_eq!(
                revision("-- Revision: 65536"),
                Err(MigrationError::RevisionNumberTooLarge)
            );
        }

        #[test]
        fn valid_revision_is_returned() {
            let migration = "-- Revision: 1\nCREATE TABLE foo (id INTEGER PRIMARY KEY);\n";

            assert_eq!(revision(migration), Ok(1));
        }

        #[test]
        fn leading_zeros_are_accepted() {
            assert_eq!(revision("-- Revision: 0001\n"), Ok(1));
        }

        #[test]
        fn max_revision_number_is_accepted() {
            assert_eq!(revision("-- Revision: 65535\n"), Ok(u16::MAX));
        }

        #[test]
        fn revision_line_without_trailing_newline_is_accepted() {
            assert_eq!(revision("-- Revision: 7"), Ok(7));
        }

        #[test]
        fn crlf_line_endings_are_accepted() {
            assert_eq!(revision("-- Revision: 7\r\nSELECT 1;\r\n"), Ok(7));
        }

        #[test]
        fn whitespace_around_revision_number_is_accepted() {
            assert_eq!(revision("-- Revision:    1\n"), Ok(1));
            assert_eq!(revision("-- Revision:   3  \n"), Ok(3));
        }

        #[test]
        fn zero_revision_is_rejected() {
            assert_eq!(
                revision("-- Revision: 0\n"),
                Err(MigrationError::RevisionNumberIsZero)
            );
            assert_eq!(
                revision("-- Revision: 0000\n"),
                Err(MigrationError::RevisionNumberIsZero)
            );
        }

        #[test]
        fn file_without_revision_header_is_rejected() {
            let migration = "CREATE TABLE foo (id INTEGER PRIMARY KEY);\n";

            assert_eq!(revision(migration), Err(MigrationError::MigrationMalformed));
        }

        #[test]
        fn revision_header_not_on_first_line_is_rejected() {
            assert_eq!(
                revision("\n-- Revision: 1\n"),
                Err(MigrationError::MigrationMalformed)
            );
            assert_eq!(
                revision("-- Some comment\n-- Revision: 1\n"),
                Err(MigrationError::MigrationMalformed)
            );
        }

        #[test]
        fn wrong_revision_prefix_is_rejected() {
            for header in [
                "--Revision: 1",
                "-- revision: 1",
                "# Revision: 1",
                "-- Revision 1",
            ] {
                assert_eq!(
                    revision(header),
                    Err(MigrationError::MigrationMalformed),
                    "header {header:?} should be rejected"
                );
            }
        }

        #[test]
        fn revision_header_without_number_is_rejected() {
            assert_eq!(
                revision("-- Revision:\n"),
                Err(MigrationError::MigrationMalformed)
            );
            assert_eq!(
                revision("-- Revision:   \n"),
                Err(MigrationError::MigrationMalformed)
            );
        }

        #[test]
        fn negative_revision_number_is_rejected() {
            assert_eq!(revision("-- Revision: -1\n"), malformed_number("-1"));
        }

        #[test]
        fn explicit_plus_sign_is_rejected() {
            assert_eq!(revision("-- Revision: +5\n"), malformed_number("+5"));
        }

        #[test]
        fn decimal_revision_number_is_rejected() {
            assert_eq!(revision("-- Revision: 1.5\n"), malformed_number("1.5"));
        }

        #[test]
        fn revision_number_with_trailing_garbage_is_rejected() {
            assert_eq!(revision("-- Revision: 12abc\n"), malformed_number("12abc"));
        }
    }
}
