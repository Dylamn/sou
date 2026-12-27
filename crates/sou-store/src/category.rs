use crate::StoreError;
use rusqlite::{Connection, ffi, params};
use sou_core::Category;

const INSERT_CATEGORY_STMT: &str = "INSERT INTO categories (name) VALUES (?)";

pub fn insert_category(conn: &Connection, category: &Category) -> Result<(), StoreError> {
    conn.execute(INSERT_CATEGORY_STMT, params![category.name()])
        .map_err(|err| {
            if is_unique_violation(&err) {
                StoreError::DuplicateCategory(category.name().to_owned())
            } else {
                StoreError::Sql(err)
            }
        })?;

    Ok(())
}

fn is_unique_violation(err: &rusqlite::Error) -> bool {
    if err.sqlite_error().is_none() {
        return false;
    }
    let sqlite_error = err.sqlite_error().unwrap();

    sqlite_error.code == ffi::ErrorCode::ConstraintViolation
        && sqlite_error.extended_code.get() == ffi::SQLITE_CONSTRAINT_UNIQUE
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::migrate;

    fn migrated_conn() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        migrate(&mut conn).unwrap();
        conn
    }

    fn category(name: &str) -> Category {
        Category::new(name).unwrap()
    }

    #[test]
    fn inserting_a_new_category_succeeds() {
        let conn = migrated_conn();

        assert_eq!(insert_category(&conn, &category("rent")), Ok(()));

        let count: i64 = conn
            .query_row("SELECT COUNT(*) FROM categories", [], |row| row.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }

    #[test]
    fn inserting_the_same_category_twice_is_a_duplicate() {
        let conn = migrated_conn();
        insert_category(&conn, &category("rent")).unwrap();

        assert_eq!(
            insert_category(&conn, &category("rent")),
            Err(StoreError::DuplicateCategory("rent".to_owned()))
        );
    }

    #[test]
    fn duplicates_are_detected_after_normalization() {
        let conn = migrated_conn();
        insert_category(&conn, &category("Rent")).unwrap();

        assert_eq!(
            insert_category(&conn, &category("  rent ")),
            Err(StoreError::DuplicateCategory("rent".to_owned()))
        );
    }

    #[test]
    fn other_sql_failures_are_not_reported_as_duplicates() {
        // No migration: the `categories` table does not exist.
        let conn = Connection::open_in_memory().unwrap();

        assert!(matches!(
            insert_category(&conn, &category("rent")),
            Err(StoreError::Sql(_))
        ));
    }
}
