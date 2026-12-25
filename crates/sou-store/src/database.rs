use rusqlite::{Connection, Result};

pub fn get_connection(db_path: &str) -> Result<Connection> {
    let conn = Connection::open(db_path)?;

    Ok(conn)
}
