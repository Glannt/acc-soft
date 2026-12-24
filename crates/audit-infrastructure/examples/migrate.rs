//! One command to bring a database file to this build's structure and check it:
//! `cargo run -p audit-infrastructure --example migrate -- <audit.sqlite>`.
//! The app does the same upgrade by itself when it starts.

use std::error::Error;
use std::path::Path;

fn main() -> Result<(), Box<dyn Error>> {
    let path = std::env::args()
        .nth(1)
        .ok_or("usage: migrate <audit.sqlite>")?;
    let path = Path::new(&path);
    // Opening would create it.
    if !path.is_file() {
        return Err(format!("no database at {}", path.display()).into());
    }
    let mut conn = audit_infrastructure::open_at(path)?;
    match audit_infrastructure::upgrade(&mut conn, &path.with_file_name("backup"))? {
        Some(backup) => println!("upgraded; copy before it: {}", backup.display()),
        None => println!("nothing pending"),
    }
    let sound: String = conn.query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
    let broken: i64 =
        conn.query_row("SELECT COUNT(*) FROM pragma_foreign_key_check", [], |row| {
            row.get(0)
        })?;
    let drift = audit_infrastructure::schema_drift(&conn)?;
    println!("integrity: {sound}; broken foreign keys: {broken}; structure differs: {drift:?}");
    if sound != "ok" || broken > 0 || !drift.is_empty() {
        return Err("the database needs attention".into());
    }
    Ok(())
}
