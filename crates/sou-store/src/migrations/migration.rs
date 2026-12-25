use rusqlite::{Connection, TransactionBehavior};
use std::num::IntErrorKind;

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

/// A migration file whose revision header has been parsed.
///
/// It pairs the revision number with the SQL it came from, so that the
/// header is read once and the migrations can then be sorted, checked for
/// duplicates and applied without parsing it again.
///
/// The SQL is borrowed, not copied: a `Migration` cannot outlive the
/// `&str` it was built from (in practice, the content embedded in
/// `MIGRATION_FILES`).
struct Migration<'a> {
    /// Revision number read from the `-- Revision: XXXX` header, strictly
    /// positive. It is what `user_version` holds once the migration is applied.
    revision: u16,
    /// The whole content of the file, header included. SQLite treats the
    /// header as a comment, so it is run as is.
    sql: &'a str,
}

impl<'a> Migration<'a> {
    /// Build a [`Migration`] from the content of a migration file.
    ///
    /// # Errors
    ///
    /// Fails with the error returned by [`revision`] if the header is
    /// missing or invalid.
    fn parse(sql: &'a str) -> Result<Self, MigrationError> {
        Ok(Self {
            revision: revision(sql)?,
            sql,
        })
    }
}

#[derive(Debug, Eq, PartialEq)]
pub enum MigrationError {
    /// Two migration have the same revision number.
    DuplicateRevision { duplicate: u16 },
    /// File is malformed, main reason is that the file doesn't hold
    /// the required first line `-- Revision: XXXX`.
    MigrationMalformed,
    /// Revision number has been found but is not a valid unsigned integer.
    RevisionNumberMalformed { found: String },
    /// Revision number is too large to store (maximum value: [`u16::MAX`])
    RevisionNumberTooLarge,
    /// Revision number must be strictly positive, capped to [`u16::MAX`].
    RevisionNumberIsZero,
    /// When a revision number to bump is less or equal than the current version.
    InconsistentRevisionNumber { current: u16, target: u16 },
    /// Bubble up the underlying SQL error given by [`rusqlite::Error`].
    ///
    /// `revision` is the migration being applied when the error occurred,
    /// or `None` when it is not tied to one (e.g. reading `user_version`).
    SQLError {
        revision: Option<u16>,
        message: String,
    },
}

/// Bring the database schema up to date by applying, in order, every
/// migration it has not seen yet.
///
/// The schema version is stored in SQLite's `user_version` pragma and is
/// the revision number of the last migration applied (`0` on a fresh
/// database). The migrations come from `MIGRATION_FILES`, whose revisions
/// are read with `revision`.
///
/// # Behaviour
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
pub fn migrate(conn: &mut Connection) -> Result<(), MigrationError> {
    apply_migrations(conn, MIGRATION_FILES)
}

/// Takes a batch of migration and apply them sequentially.
/// Do not apply migration the database schema already seen.
fn apply_migrations(conn: &mut Connection, migrations: &[&str]) -> Result<(), MigrationError> {
    let mut migrations_by_rev = migrations
        .iter()
        .map(|sql| Migration::parse(sql))
        .collect::<Result<Vec<_>, _>>()?;

    migrations_by_rev.sort_by_key(|migration: &Migration| migration.revision);
    if let Some(pair) = migrations_by_rev
        .windows(2)
        .find(|w| w[0].revision == w[1].revision)
    {
        return Err(MigrationError::DuplicateRevision {
            duplicate: pair[0].revision,
        });
    }

    for migration in migrations_by_rev {
        let tx = conn
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|e| map_sql_error(e, Some(migration.revision)))?;

        let schema_version = get_user_version(&tx)?;
        if schema_version >= migration.revision {
            println!(
                "Skipping migration {}, already applied.",
                migration.revision
            );
            continue;
        }

        println!("Applying migration {}", migration.revision);

        tx.execute_batch(migration.sql)
            .map_err(|e| map_sql_error(e, Some(migration.revision)))?;

        set_user_version(&tx, migration.revision)?;
        tx.commit()
            .map_err(|e| map_sql_error(e, Some(migration.revision)))?;
    }

    Ok(())
}

/// Retrieve the SQLite `user_version` pragma, which holds the schema version.
fn get_user_version(conn: &Connection) -> Result<u16, MigrationError> {
    conn.pragma_query_one::<u16>(None, "user_version")
        .map_err(|e| map_sql_error(e, None))
}

/// Set the SQLite `user_version` pragma with the provided number.
/// Primarily used after applying a migration, before a transaction being sent.
///
/// It checks that the current version (theoretically outdated) is smaller than
/// the provided integer.
///
/// # Errors
///
/// Fails if the provided number is less or equal to
/// the current stored value (see [`MigrationError`]).
fn set_user_version(conn: &Connection, target_rev: u16) -> Result<(), MigrationError> {
    let current_version = get_user_version(conn)?;

    if current_version >= target_rev {
        // This is unlikely.
        return Err(MigrationError::InconsistentRevisionNumber {
            current: current_version,
            target: target_rev,
        });
    }

    conn.pragma_update(None, "user_version", target_rev)
        .map_err(|e| map_sql_error(e, Some(target_rev)))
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

/// A utility shorthand function that takes a [`rusqlite::Error`] and transform
/// it into a [`MigrationError::SQLError`] which holds the SQL backtrace.
fn map_sql_error(sql_error: rusqlite::Error, revision: Option<u16>) -> MigrationError {
    MigrationError::SQLError {
        revision,
        message: sql_error.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    /// Creates an in-memory SQLite database.
    fn create_connection() -> Connection {
        Connection::open_in_memory().unwrap()
    }

    /// Real checks asserting that the « release » database successfully
    /// upgrades to the target (most up-to-date schema version).
    mod migration {
        use super::*;

        #[test]
        fn fresh_database_gets_the_categories_table() {
            let mut conn = create_connection();

            let result = migrate(&mut conn);

            assert!(result.is_ok());
            assert!(conn.table_exists(None, "categories").unwrap());
        }

        #[test]
        fn fresh_database_ends_at_the_latest_migration() {
            let last_migration = MIGRATION_FILES.last().unwrap();
            let rev_num = revision(last_migration).unwrap();
            let mut conn = create_connection();

            migrate(&mut conn).unwrap();

            assert_eq!(rev_num, get_user_version(&conn).unwrap());
        }

        #[test]
        fn migrating_twice_is_a_no_op() {
            let mut conn = create_connection();

            // Act #1
            migrate(&mut conn).unwrap();
            let schema_version = get_user_version(&conn).unwrap();
            conn.execute("INSERT INTO categories (name) VALUES ('x');", [])
                .unwrap();

            // Act #2
            // Runs a second migration process.
            migrate(&mut conn).unwrap();

            assert_eq!(schema_version, get_user_version(&conn).unwrap());

            let count: i64 = conn
                .query_row("SELECT COUNT(*) FROM categories", [], |row| row.get(0))
                .unwrap();
            assert_eq!(count, 1);
        }
    }

    mod apply_migrations {
        use super::*;
        use std::assert_matches;

        #[test]
        fn only_newer_migrations_are_applied() {
            let mut conn = create_connection();
            set_user_version(&conn, 1).unwrap();

            let migrations = [
                "-- Revision: 0001\nCREATE TABLE a (id INTEGER);",
                "-- Revision: 0002\nCREATE TABLE b (id INTEGER);",
            ];

            apply_migrations(&mut conn, &migrations).unwrap();

            assert!(!conn.table_exists(None, "a").unwrap());
            assert!(conn.table_exists(None, "b").unwrap());
            assert_eq!(get_user_version(&conn).unwrap(), 2);
        }

        #[test]
        fn migrations_are_applied_in_revision_order() {
            let mut conn = create_connection();
            // Deliberately listed out of order.
            let migrations = [
                "-- Revision: 0002\nINSERT INTO fake VALUES (999);",
                "-- Revision: 0001\nCREATE TABLE fake (id INTEGER);",
            ];

            // Order is proven by success.
            apply_migrations(&mut conn, &migrations).unwrap();

            assert_eq!(get_user_version(&conn).unwrap(), 2);

            let id: i64 = conn
                .query_row("SELECT id FROM fake", [], |row| row.get(0))
                .unwrap();

            assert_eq!(id, 999);
        }

        #[test]
        fn user_version_is_the_revision_not_a_count() {
            let mut conn = create_connection();
            // Two migrations, `user_version` is not the count of migration.
            let migrations = [
                "-- Revision: 0001\nCREATE TABLE a (id INTEGER);",
                "-- Revision: 0005\nCREATE TABLE b (id INTEGER);",
            ];

            apply_migrations(&mut conn, &migrations).unwrap();

            assert_eq!(get_user_version(&conn).unwrap(), 5);
            assert!(conn.table_exists(None, "a").unwrap());
            assert!(conn.table_exists(None, "b").unwrap());
        }

        #[test]
        fn every_statement_of_a_migration_is_run() {
            let mut conn = create_connection();
            let migrations = [
                "-- Revision: 0001\nCREATE TABLE one (id INTEGER);\nCREATE TABLE two (id INTEGER);",
            ];

            apply_migrations(&mut conn, &migrations).unwrap();

            assert_eq!(get_user_version(&conn).unwrap(), 1);
            assert!(conn.table_exists(None, "one").unwrap());
            assert!(conn.table_exists(None, "two").unwrap());
        }

        #[test]
        fn failing_migration_returns_the_sqlite_error() {
            let mut conn = create_connection();
            let migrations = ["-- Revision: 0001\nCREATE CHAIR comfy (id INTEGER);"];

            let error = apply_migrations(&mut conn, &migrations).unwrap_err();

            assert_matches!(
                error,
                MigrationError::SQLError {
                    revision: Some(1),
                    ..
                }
            );
        }

        #[test]
        fn failing_migration_is_fully_rolled_back() {
            let mut conn = create_connection();
            let migrations = [
                "-- Revision: 0001\nCREATE TABLE one (id INTEGER);\nCREATE CHAIR two (id INTEGER);",
            ];

            let err = apply_migrations(&mut conn, &migrations).unwrap_err();

            assert_matches!(
                err,
                MigrationError::SQLError {
                    revision: Some(1),
                    ..
                }
            );
            assert_eq!(get_user_version(&conn).unwrap(), 0);
            assert!(!conn.table_exists(None, "one").unwrap());
        }

        #[test]
        fn migrations_before_a_failing_one_are_kept() {
            let mut conn = create_connection();
            let migrations = [
                "-- Revision: 0001\nCREATE TABLE a (id INTEGER);",
                "-- Revision: 0002\nCREATE CHAIR c (id INTEGER);",
            ];

            apply_migrations(&mut conn, &migrations).unwrap_err();
            assert_eq!(get_user_version(&conn).unwrap(), 1);
            assert!(conn.table_exists(None, "a").unwrap());
        }

        #[test]
        fn malformed_header_is_reported_and_nothing_is_applied() {
            // Parse all headers, reject before applying,
            let mut conn = create_connection();

            let migrations = [
                "-- Revision: 0001\nCREATE TABLE good (id INTEGER);",
                "CREATE TABLE malformed (id INTEGER);",
                "-- Revision: 0003\nCREATE TABLE nice (id INTEGER);",
            ];

            let error = apply_migrations(&mut conn, &migrations).unwrap_err();

            assert_eq!(error, MigrationError::MigrationMalformed);
            assert!(!conn.table_exists(None, "good").unwrap());
            assert!(!conn.table_exists(None, "malformed").unwrap());
            assert!(!conn.table_exists(None, "nice").unwrap());
        }

        #[test]
        fn migrations_are_ordered_by_revision_number_not_by_text() {
            let mut conn = create_connection();
            // Compared as text, "10" < "2". Without zero padding, only a
            // numeric comparison puts `fake` before the INSERT.
            let migrations = [
                "-- Revision: 10\nINSERT INTO fake VALUES (999);",
                "-- Revision: 2\nCREATE TABLE fake (id INTEGER);",
            ];

            apply_migrations(&mut conn, &migrations).unwrap();

            assert_eq!(get_user_version(&conn).unwrap(), 10);
            let id: i64 = conn
                .query_row("SELECT id FROM fake", [], |row| row.get(0))
                .unwrap();
            assert_eq!(id, 999);
        }

        #[test]
        fn duplicate_revisions_are_rejected_and_nothing_is_applied() {
            let mut conn = create_connection();
            let migrations = [
                "-- Revision: 0001\nCREATE TABLE a (id INTEGER);",
                "-- Revision: 0001\nCREATE TABLE b (id INTEGER);",
            ];

            assert_matches!(
                apply_migrations(&mut conn, &migrations).unwrap_err(),
                MigrationError::DuplicateRevision { duplicate: _ }
            );

            assert_eq!(get_user_version(&conn).unwrap(), 0);
            assert!(!conn.table_exists(None, "a").unwrap());
            assert!(!conn.table_exists(None, "b").unwrap());
        }

        #[test]
        fn revision_errors_are_propagated_as_is() {
            let cases = [
                (
                    "-- Revision: 65536\nSELECT 1;",
                    MigrationError::RevisionNumberTooLarge,
                ),
                (
                    "-- Revision: 0\nSELECT 1;",
                    MigrationError::RevisionNumberIsZero,
                ),
                (
                    "-- Revision: 1x\nSELECT 1;",
                    MigrationError::RevisionNumberMalformed { found: "1x".into() },
                ),
            ];

            for (content, expected) in cases {
                let mut conn = create_connection();

                let error = apply_migrations(&mut conn, &[content]).unwrap_err();

                assert_eq!(error, expected, "for {content:?}");
            }
        }

        #[test]
        fn no_migrations_is_a_no_op() {
            let mut conn = create_connection();

            apply_migrations(&mut conn, &[]).unwrap();

            assert_eq!(get_user_version(&conn).unwrap(), 0);
        }
    }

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

    /// Consistency checks between the `sql/` directory and the code.
    ///
    /// The number in a filename (`0001_…`) exists only so that a file explorer
    /// lists migrations in order; the code never reads it, it trusts the
    /// `-- Revision:` header. Two sources of truth can drift apart silently,
    /// and `include_str!` cannot discover files on its own, so a `.sql` file
    /// can also exist on disk without being listed in `MIGRATION_FILES` (or
    /// the reverse). These tests read the directory (tests only, never in
    /// production) to catch both mistakes at `cargo test` time rather than
    /// at the first run against a real database.
    mod filenames {
        use super::*;
        use std::collections::BTreeSet;
        use std::fs;
        use std::path::Path;

        struct SqlFile {
            name: String,
            content: String,
        }

        /// Every `.sql` file in `src/migrations/sql`, sorted by name.
        /// `CARGO_MANIFEST_DIR` keeps the path independent of the directory
        /// `cargo test` is launched from.
        fn sql_files_on_disk() -> Vec<SqlFile> {
            let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/migrations/sql");

            let mut files: Vec<SqlFile> = fs::read_dir(&dir)
                .unwrap_or_else(|err| panic!("cannot read {}: {err}", dir.display()))
                .map(|entry| entry.unwrap().path())
                .filter(|path| path.extension().is_some_and(|ext| ext == "sql"))
                .map(|path| SqlFile {
                    name: path.file_name().unwrap().to_string_lossy().into_owned(),
                    content: fs::read_to_string(&path).unwrap(),
                })
                .collect();

            files.sort_by(|a, b| a.name.cmp(&b.name));
            assert!(!files.is_empty(), "no .sql file found in {}", dir.display());
            files
        }

        /// The number in front of the first `_`: `0001_categories.sql` -> `1`.
        fn filename_prefix(name: &str) -> Option<u16> {
            let (digits, _) = name.split_once('_')?;
            if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            digits.parse().ok()
        }

        #[test]
        fn filenames_start_with_digits_followed_by_an_underscore() {
            for file in sql_files_on_disk() {
                assert!(
                    filename_prefix(&file.name).is_some(),
                    "{:?} should look like `0001_some_name.sql`",
                    file.name
                );
            }
        }

        #[test]
        fn filename_prefix_matches_the_revision_header() {
            for file in sql_files_on_disk() {
                let from_name = filename_prefix(&file.name);
                let from_header = revision(&file.content).ok();

                assert!(
                    from_name.is_some() && from_name == from_header,
                    "{:?}: filename says {from_name:?}, header says {from_header:?}",
                    file.name
                );
            }
        }

        #[test]
        fn every_file_on_disk_is_registered_in_migration_files() {
            let on_disk: BTreeSet<u16> = sql_files_on_disk()
                .iter()
                .map(|file| revision(&file.content).unwrap())
                .collect();
            let registered: BTreeSet<u16> = MIGRATION_FILES
                .iter()
                .map(|content| revision(content).unwrap())
                .collect();

            assert_eq!(
                on_disk, registered,
                "`sql/` and `MIGRATION_FILES` list different revisions"
            );
        }

        #[test]
        fn revisions_on_disk_are_unique() {
            let revisions: Vec<u16> = sql_files_on_disk()
                .iter()
                .map(|file| revision(&file.content).unwrap())
                .collect();
            let unique: BTreeSet<u16> = revisions.iter().copied().collect();

            assert_eq!(
                revisions.len(),
                unique.len(),
                "two files share a revision: {revisions:?}"
            );
        }
    }
}
