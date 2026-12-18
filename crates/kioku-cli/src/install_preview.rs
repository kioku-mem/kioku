//! The text of the preview of `kioku admin install`: the mode, the house and the agents, then each platform with the verdict of
//! each file and each command, then the notes and the counts.

use crate::admin_install::{MCP_COMMAND, Planned};
use crate::install_file::{Judged, Target, Verdict, shown};
use crate::install_house::House;
use crate::install_modes::Wanted;
use crate::install_other::others;
use crate::install_rows::{Row, status_line};
use std::fmt::Write;

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or(text)
}

fn file_lines(target: &Target, judged: &Judged) -> String {
    let path = shown(&target.path);
    let mut text = match &judged.verdict {
        Verdict::Create => format!("file {path} | would create\n"),
        Verdict::Update => format!(
            "file {path} | would update | {} | would back up\n",
            judged.added.join(" | ")
        ),
        Verdict::Unchanged => format!("file {path} | unchanged\n"),
        Verdict::Manual(cause) => format!("file {path} | skipped | {}\n", first_line(cause)),
        Verdict::Refused(cause) => format!("file {path} | refused | {}\n", first_line(cause)),
    };
    if matches!(
        judged.verdict,
        Verdict::Create | Verdict::Update | Verdict::Unchanged
    ) {
        for line in &target.shows {
            writeln!(text, "{line}").ok();
        }
    }
    text
}

/// The platforms of the plan, then the notes and the counts.
pub(crate) fn render(
    planned: &[Planned],
    rows: &[Row],
    (lead, mut notes): (String, Vec<String>),
) -> String {
    let (mut update, mut create, mut keep, mut run, mut skip) =
        (0_usize, 0_usize, 0_usize, 0_usize, 0_usize);
    let mut text = lead;
    for row in rows {
        let Some(platform) = planned.iter().find(|platform| platform.name == row.name) else {
            writeln!(text, "{} | skipped", status_line(row.name, &row.status)).ok();
            continue;
        };
        writeln!(text, "{}", platform.line).ok();
        for (target, judged) in &platform.files {
            text.push_str(&file_lines(target, judged));
            match judged.verdict {
                Verdict::Create => create = create.saturating_add(1),
                Verdict::Update => update = update.saturating_add(1),
                Verdict::Unchanged => keep = keep.saturating_add(1),
                Verdict::Manual(_) | Verdict::Refused(_) => skip = skip.saturating_add(1),
            }
            for name in others(target) {
                notes.push(format!(
                    "another memory is set up in {}: {name}",
                    shown(&target.path)
                ));
            }
        }
        if let Some(server) = &platform.command {
            if server.taken {
                skip = skip.saturating_add(1);
                writeln!(
                    text,
                    "{MCP_COMMAND} | refused | Claude Code already has a server named kioku that is not from this installer"
                )
                .ok();
            } else if server.added {
                writeln!(text, "{MCP_COMMAND} | unchanged\n  server {}", server.value).ok();
            } else if server.program.is_none() {
                skip = skip.saturating_add(1);
                writeln!(
                    text,
                    "{MCP_COMMAND} | refused | claude was not found on this machine"
                )
                .ok();
            } else {
                run = run.saturating_add(1);
                writeln!(text, "{MCP_COMMAND} | would run\n  server {}", server.value).ok();
            }
        }
    }
    for note in notes {
        writeln!(text, "note: {note}").ok();
    }
    if skip == 0 {
        writeln!(
            text,
            "plan | update {update} | create {create} | unchanged {keep} | run {run}"
        )
        .ok();
    } else {
        writeln!(
            text,
            "plan | update {update} | create {create} | unchanged {keep} | run {run} | skipped {skip}"
        )
        .ok();
    }
    text
}

/// The first lines of the preview: the mode, the house and the agents.
pub(crate) fn lead(
    wanted: &Wanted,
    (house, home): (&House, &str),
    agents: &[(String, bool)],
    count: usize,
) -> String {
    let mut lead = wanted.head(count);
    match house {
        House::Exists { .. } => writeln!(lead, "house | exists | {home}").ok(),
        House::Opens { owner, .. } => {
            writeln!(lead, "house | would open | {home} | owner {owner}").ok()
        }
    };
    for (agent, registered) in agents {
        let verb = if *registered {
            "registered"
        } else {
            "would register"
        };
        writeln!(lead, "agent | {verb} | {agent}").ok();
    }
    lead
}
