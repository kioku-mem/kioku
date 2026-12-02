//! The help of `kioku wire`: what it shows when the number is missing. The lists of cable kinds, of states and of thing kinds are
//! written from the lists that validate (`CABLE_KINDS`, `STATES` and `THING_KINDS`), so that the help and the checks cannot
//! differ.

use kioku_core::{CABLE_KINDS, ListEntry, STATES, THING_KINDS};
use std::fmt::Write as _;

const USAGE: &str = "usage: kioku wire <number> [--thing <name>[:<kind>][@<drawer>]]... [--cable \"<from> | <cable kind> | <to> | <state> | <phrase>[ | <second phrase>]\"]... [--retire \"<from> | <cable kind> | <to>[ | <phrase>[ | <second phrase>]]\"]... [--alias \"<other name> = <thing>\"]... [--here] [--new]";

const OPTIONS: &str = "\
Say what memory <number> talks about. Give at least one of --thing, --cable, --retire and --alias; the whole order is written or nothing is.

--thing \"<name>[:<kind>][@<drawer>]\" says that the memory talks about a thing and makes it when it does not exist (it then needs its kind).
--cable \"<from> | <cable kind> | <to> | <state> | <phrase>\" joins two things that exist, or that come in a --thing of the same order.
--retire \"<from> | <cable kind> | <to>\" retires the live cables of this memory with that union, whatever their state; without a phrase it retires only the cables of this memory.
--retire \"<from> | <cable kind> | <to> | <phrase>[ | <second phrase>]\" retires a cable that another memory said, when this memory denies it: the phrase is copied as it is from this memory, names both sides like the phrase of a cable, and may be followed by a second phrase. It retires the live cables of the union that any memory said and that you may write, in the same world as this memory, notes which memory denies them and with what phrase, and takes no state. A cable of a paper is retired by no memory: ask the owner.
--alias \"<other name> = <thing>\" gives the thing the name that the memory calls it by.
--here makes a thing that is named with its kind in the drawer of the memory even when it exists in home.
--new repeats an order that stopped and makes the things that it showed, when they are other things.

Before it makes a thing that has a kind, the command looks for similar things in the drawer of the memory and in home. When it finds one, it stops with code 4 and writes nothing: it says the similar things, and three ways out (name the thing with its kind, give the name as an alias, or repeat the same command with --new, which makes the thing anyway). A command that would not stop does not take --new.

How to write a cable:
- The phrase is copied as it is from the title or the text of the memory, capitals and accents included. It may hold a bar.
- Each side must be named in the phrase as a whole word, by its name or by an alias. When the phrase names only one, add a second phrase, also copied as it is: \"... | <phrase> | <second phrase>\". Each phrase is looked at on its own.
- The state comes from the phrase, not from the title of the memory.
- A cable with the same union, state, memory and agent is already there: it is not written again. Declaring again adds to what the memory already said and does not replace it: what no longer holds is retired with --retire.
- A cable that says a thing is a different state than another cable of the same union shows that other state under it.
- The two sides of a cable already count as the memory talking about them (it talks about both): there is no need to repeat them with --thing.

What the judges of the banks learned:
- \"X of Y\" does not always mean that X is part of Y: a cable is declared only when the phrase says it.
- The phrase must say the whole cable, not a part from which the rest is deduced.
- When in doubt, do not declare the cable: saying that the memory talks about the thing is enough.
- An idea that is not a decision yet carries no cable: it has no state.
- What an agent proposes or hands out without the yes of the owner is not decided, and carries no cable.
- Read the whole memory before declaring: if the text undoes what the title says, there is no cable.
- done_by goes from a job or a deliverable to who does it; it does not say who runs a program.
- notifies_via goes from a program, a flow or a paper that sends something now and then through that channel; a delivery that happened once is not a cable.
- A version of a thing (plan-8, v5.5) is not another thing: name the thing. When the phrase says only the version, name that side with a second phrase that says the thing, not with an alias.

How to name a thing:
- A thing of this drawer or of home is named as it is written, by its name or by an alias, without counting capitals or accents.
- A thing of another drawer is named as <name>@<drawer>, with the id of the drawer or an alias of it; @<drawer> never creates a thing, it only names one that already exists there.
- A thing of the personal drawer is named from a personal memory, as <name>@personal or as it is written.
- A thing is created only when the memory calls it by a name and it will come up again; when you would have to invent a name, or it will not come up again, it is not created and the memory keeps no thing for it.
- The kind is written after a colon: Pump:machine.
";

fn section(title: &str, list: &[ListEntry], example: bool) -> String {
    let mut text = format!("{title}\n");
    for entry in list {
        let said = if example {
            let (from, to) = entry
                .example
                .split_once(&format!(" {} ", entry.value))
                .unwrap_or((entry.example, ""));
            format!("{from} | {} | {to}", entry.value)
        } else {
            entry.example.to_owned()
        };
        writeln!(
            text,
            "  {}: {} (for example: {said})",
            entry.value, entry.meaning
        )
        .ok();
    }
    text
}

/// What `kioku wire` shows when the number is missing.
pub(crate) fn text() -> String {
    format!(
        "{USAGE}\n\n{OPTIONS}\n{}\n{}\n{}",
        section("Cable kinds:", &CABLE_KINDS, true),
        section("States:", &STATES, false),
        section("Thing kinds:", &THING_KINDS, false)
    )
    .trim_end()
    .to_owned()
}
