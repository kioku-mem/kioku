//! Importing memories from another store: dry-run planning and single-transaction application.

use crate::connection::Store;
use crate::drawer;
use crate::error::{Error, Result};
use crate::import_date::{ParsedDate, parse_import_date};
use crate::import_drawer::{home_drawer_id, route_project};
use crate::kind::Kind;
use crate::memory::{check_may_write, check_text};
use crate::origin;
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};
use std::collections::{BTreeMap, HashSet};

pub use crate::import_drawer::suggest_drawer_id;

/// One memory record ready to be planned or imported into a house.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportItem {
    /// External origin of the form `<source>:<id>`.
    pub origin: String,
    /// The Kioku memory kind.
    pub kind: Kind,
    /// The memory title.
    pub title: String,
    /// The memory body.
    pub body: String,
    /// Original creation timestamp (ISO 8601 / SQLite UTC), or `None` when the source has no dates.
    pub created_at: Option<String>,
    /// Source project name used to match an existing drawer, or `None` for the `home` drawer.
    pub project: Option<String>,
}

/// Options controlling where imported memories go.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ImportOptions {
    /// Put every imported memory in this drawer (id or alias), overriding project matching.
    pub drawer: Option<String>,
    /// Route memories whose project does not match any drawer into `home`.
    pub to_home: bool,
}

/// A source project that does not match any existing Kioku drawer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnmappedProject {
    /// Original project name as written in the import file.
    pub project: String,
    /// Clean drawer id suggested for `kioku admin drawer add`, or `None` for path-like or non-drawer names.
    pub suggested_id: Option<String>,
    /// Number of memories in this project that would be imported.
    pub count: usize,
}

/// Number of memories going to one drawer.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DrawerCount {
    /// The drawer id.
    pub drawer: String,
    /// Number of memories routed to this drawer.
    pub count: usize,
}

/// What `plan_import` found without modifying the database.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportPlan {
    /// Memories that will be inserted.
    pub to_import: usize,
    /// Memories skipped because their `origin` is already in this house.
    pub already_present: usize,
    /// Breakdown of memories to import by resolved drawer.
    pub by_drawer: Vec<DrawerCount>,
    /// Projects that did not match any existing drawer (empty when `drawer` or `to_home` is set).
    pub unmapped_projects: Vec<UnmappedProject>,
    /// Number of memories to import that carry no date (or Go zero time) and will be dated today.
    pub dated_today: usize,
    /// Id of the house's root (`class = 'home'`) drawer.
    pub home_drawer: String,
}

/// Result of `apply_import` after committing the transaction.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ImportResult {
    /// Number of memories inserted.
    pub imported: usize,
    /// Number of memories skipped because their `origin` was already present.
    pub skipped_existing: usize,
    /// Breakdown of inserted memories by drawer.
    pub by_drawer: Vec<DrawerCount>,
    /// Number of inserted memories that were dated today.
    pub dated_today: usize,
    /// Lowest inserted memory id, if at least one memory was inserted.
    pub first_id: Option<i64>,
    /// Highest inserted memory id, if at least one memory was inserted.
    pub last_id: Option<i64>,
}

struct PlannedRow<'a> {
    item: &'a ImportItem,
    drawer: String,
    created_at: String,
}

fn database_now(conn: &Connection) -> Result<String> {
    Ok(
        conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%fZ', 'now')", [], |row| {
            row.get(0)
        })?,
    )
}

fn already_present(conn: &Connection, origin: &str) -> Result<bool> {
    let found: Option<i64> = conn
        .query_row(
            "SELECT id FROM memory
             WHERE origin = ?1
               AND (via = 'import' OR origin GLOB 'engram:*')
             LIMIT 1",
            [origin],
            |row| row.get(0),
        )
        .optional()?;
    Ok(found.is_some())
}

fn build_plan<'a>(
    conn: &Connection,
    caller: &str,
    items: &'a [ImportItem],
    options: &ImportOptions,
) -> Result<(ImportPlan, Vec<PlannedRow<'a>>)> {
    let info = crate::agent::require(conn, caller)?;
    crate::chain::require_writer(&info, "import")?;

    let forced_drawer = match options.drawer.as_deref() {
        Some(token) => {
            let id = drawer::resolve_for(conn, &info, token)?;
            let class = crate::chain::class_of(conn, &id)?;
            check_may_write(&info, &id, &class)?;
            Some(id)
        }
        None => None,
    };

    let now = database_now(conn)?;
    let mut seen_origins: HashSet<&str> = HashSet::with_capacity(items.len());
    let mut by_drawer_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut unmapped_map: BTreeMap<String, usize> = BTreeMap::new();
    let mut rows: Vec<PlannedRow<'a>> = Vec::new();
    let mut already_count: usize = 0;
    let mut dated_today: usize = 0;

    for (index, item) in items.iter().enumerate() {
        let pos = index.saturating_add(1);
        origin::check_imported(&item.origin)?;
        if !seen_origins.insert(item.origin.as_str()) {
            return Err(Error::Usage(format!(
                "duplicate origin '{}' in import input (record #{pos}); every record must have a unique id",
                crate::render::escape_line(&item.origin)
            )));
        }
        check_text(&item.title, &item.body)?;

        let (created_at, is_today) = match item.created_at.as_deref() {
            None => (now.clone(), true),
            Some(raw) => match parse_import_date(raw, &now)? {
                ParsedDate::Utc(ts) => (ts, false),
                ParsedDate::ZeroTime => (now.clone(), true),
            },
        };

        if already_present(conn, &item.origin)? {
            already_count = already_count.saturating_add(1);
            continue;
        }
        if is_today {
            dated_today = dated_today.saturating_add(1);
        }

        if let Some(drawer_id) = route_project(
            conn,
            &info,
            forced_drawer.as_deref(),
            item.project.as_deref(),
            options.to_home,
            &mut unmapped_map,
        )? {
            let entry = by_drawer_map.entry(drawer_id.clone()).or_insert(0);
            *entry = entry.saturating_add(1);
            rows.push(PlannedRow {
                item,
                drawer: drawer_id,
                created_at,
            });
        }
    }

    let unmapped_projects: Vec<UnmappedProject> = unmapped_map
        .into_iter()
        .map(|(project, count)| UnmappedProject {
            suggested_id: suggest_drawer_id(&project),
            project,
            count,
        })
        .collect();
    let by_drawer: Vec<DrawerCount> = by_drawer_map
        .into_iter()
        .map(|(drawer, count)| DrawerCount { drawer, count })
        .collect();
    let unmapped_total: usize = unmapped_projects
        .iter()
        .fold(0_usize, |acc, item| acc.saturating_add(item.count));
    let home_drawer = home_drawer_id(conn)?;
    let plan = ImportPlan {
        to_import: rows.len().saturating_add(unmapped_total),
        already_present: already_count,
        by_drawer,
        unmapped_projects,
        dated_today,
        home_drawer,
    };
    Ok((plan, rows))
}

impl Store {
    /// Plans an import without writing anything to the database.
    ///
    /// # Errors
    /// Returns an error when the caller may not import, the drawer does not exist, or any record is invalid.
    pub fn plan_import(
        &self,
        caller: &str,
        items: &[ImportItem],
        options: &ImportOptions,
    ) -> Result<ImportPlan> {
        let (plan, _) = build_plan(&self.conn, caller, items, options)?;
        Ok(plan)
    }

    /// Imports memories in a single transaction, writing nothing if any check fails or any project is unmapped.
    ///
    /// # Errors
    /// Returns an error when validation fails, an unmapped project has no target drawer, or SQLite refuses a row.
    pub fn apply_import(
        &mut self,
        caller: &str,
        items: &[ImportItem],
        options: &ImportOptions,
    ) -> Result<ImportResult> {
        let tx = self
            .conn
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (plan, rows) = build_plan(&tx, caller, items, options)?;
        if !plan.unmapped_projects.is_empty() {
            let names: Vec<&str> = plan
                .unmapped_projects
                .iter()
                .map(|p| p.project.as_str())
                .collect();
            return Err(Error::Refused(format!(
                "unmapped projects have no Kioku drawer: {}; create their drawers first or pass --to-home or --drawer <id>",
                names.join(", ")
            )));
        }

        let mut first_id: Option<i64> = None;
        let mut last_id: Option<i64> = None;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO memory (drawer, kind, title, body, owner, created_at, origin, via)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, 'import')",
            )?;
            for row in &rows {
                stmt.execute((
                    row.drawer.as_str(),
                    row.item.kind.as_str(),
                    row.item.title.as_str(),
                    row.item.body.as_str(),
                    caller,
                    row.created_at.as_str(),
                    row.item.origin.as_str(),
                ))?;
                let id = tx.last_insert_rowid();
                if first_id.is_none() {
                    first_id = Some(id);
                }
                last_id = Some(id);
            }
        }
        tx.commit()?;

        Ok(ImportResult {
            imported: rows.len(),
            skipped_existing: plan.already_present,
            by_drawer: plan.by_drawer,
            dated_today: plan.dated_today,
            first_id,
            last_id,
        })
    }
}
