use rusqlite::{Connection, Result};
use std::path::PathBuf;

pub fn get_connection(db_path: PathBuf) -> Result<Connection> {
    let conn = Connection::open(db_path)?;

    Ok(conn)
}
