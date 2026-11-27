//! Guards that every normal connection carries: no changes to the structure and a time limit on queries.

use rusqlite::Connection;
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use std::time::{Duration, Instant};

/// How many virtual machine steps pass between two looks at the clock.
const STEPS_BETWEEN_LOOKS: i32 = 1_000;
/// A pause longer than this between two looks means a new statement started.
const NEW_STATEMENT_GAP: Duration = Duration::from_millis(250);

fn authorize(context: AuthContext<'_>) -> Authorization {
    match context.action {
        AuthAction::CreateIndex { .. }
        | AuthAction::CreateTable { .. }
        | AuthAction::CreateTempIndex { .. }
        | AuthAction::CreateTempTable { .. }
        | AuthAction::CreateTempTrigger { .. }
        | AuthAction::CreateTempView { .. }
        | AuthAction::CreateTrigger { .. }
        | AuthAction::CreateView { .. }
        | AuthAction::DropIndex { .. }
        | AuthAction::DropTable { .. }
        | AuthAction::DropTempIndex { .. }
        | AuthAction::DropTempTable { .. }
        | AuthAction::DropTempTrigger { .. }
        | AuthAction::DropTempView { .. }
        | AuthAction::DropTrigger { .. }
        | AuthAction::DropView { .. }
        | AuthAction::AlterTable { .. }
        | AuthAction::Attach { .. }
        | AuthAction::Detach { .. }
        | AuthAction::CreateVtable { .. }
        | AuthAction::DropVtable { .. }
        | AuthAction::Pragma {
            pragma_name: "writable_schema",
            ..
        } => Authorization::Deny,
        _ => Authorization::Allow,
    }
}

/// Lets the connection change the structure of the database. Only the commands that must rebuild a table call
/// this, and they put the guard back with `restore` when they are done.
///
/// # Errors
/// Returns an error when SQLite refuses to remove the authorizer.
pub fn lift(conn: &mut Connection) -> rusqlite::Result<()> {
    conn.authorizer(None::<fn(AuthContext<'_>) -> Authorization>)
}

/// Puts back the authorizer that refuses structure changes.
///
/// # Errors
/// Returns an error when SQLite refuses to set the authorizer.
pub fn restore(conn: &mut Connection) -> rusqlite::Result<()> {
    conn.authorizer(Some(authorize))
}

/// Installs the authorizer that refuses structure changes and the handler that stops a statement that runs
/// longer than `query_timeout`.
///
/// # Errors
/// Returns an error when SQLite refuses a hook.
pub fn install(conn: &mut Connection, query_timeout: Duration) -> rusqlite::Result<()> {
    conn.authorizer(Some(authorize))?;
    let mut started = Instant::now();
    let mut last = started;
    conn.progress_handler(
        STEPS_BETWEEN_LOOKS,
        Some(move || {
            let now = Instant::now();
            if now.duration_since(last) > NEW_STATEMENT_GAP {
                started = now;
            }
            last = now;
            now.duration_since(started) > query_timeout
        }),
    )
}
