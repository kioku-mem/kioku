//! Running `kioku import`: reading the export, planning or applying in one transaction, and reporting.

use crate::failure::Failure;
use crate::import::args::Request;
use crate::import::format::{detect_format, parse_content, read_utf8_file};
use crate::import::report::{render_applied, render_dry_run, render_unmapped_refusal};
use crate::notes::say;
use crate::session::{declared_agent, locate_home};
use kioku_core::{AgentKind, ImportOptions, Store};
use std::io::Write;
use std::path::Path;

fn resolve_caller(store: &Store) -> Result<String, Failure> {
    if let Some(agent) = declared_agent()? {
        return Ok(agent);
    }
    let agents = store.agents()?;
    agents
        .into_iter()
        .find(|info| info.kind == AgentKind::Owner)
        .map(|info| info.name)
        .ok_or_else(|| {
            Failure::refused("no owner found in this house; set KIOKU_AGENT to a registered agent")
        })
}

pub(crate) fn run(request: &Request, out: &mut dyn Write) -> Result<(), Failure> {
    let path = Path::new(&request.file);
    let text = read_utf8_file(path)?;
    let format = match request.from {
        Some(explicit) => explicit,
        None => detect_format(&text)?,
    };
    let parsed = parse_content(format, &text, request.max_records)?;

    let home = locate_home()?;
    let options = ImportOptions {
        drawer: request.drawer.clone(),
        to_home: request.to_home,
    };

    let readonly = Store::open_readonly(&home)?;
    let caller = resolve_caller(&readonly)?;
    let plan = readonly.plan_import(&caller, &parsed.items, &options)?;
    if !request.yes {
        let text = render_dry_run(&request.file, &parsed, &plan);
        return say(out, &text);
    }
    if !plan.unmapped_projects.is_empty() {
        return Err(Failure::refused(render_unmapped_refusal(
            &plan.unmapped_projects,
            &plan.home_drawer,
        )));
    }
    drop(readonly);

    let mut store = Store::open(&home)?;
    let result = store.apply_import(&caller, &parsed.items, &options)?;
    let text = render_applied(&request.file, &parsed, &result);
    say(out, &text)
}
