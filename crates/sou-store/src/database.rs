use rusqlite::{Connection, Result};

pub fn get_connection() -> Result<Connection> {
    let conn = Connection::open("db.sqlite3")?;

    Ok(conn)
}
