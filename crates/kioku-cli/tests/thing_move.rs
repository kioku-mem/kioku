//! `kioku admin thing move`: a thing changes drawer and takes all that is its own, with nothing else changing; one row says who moved it,
//! from which drawer to which and when, and the line counts what the thing has.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/joining.rs"]
mod joining;
#[path = "support/seeing.rs"]
mod seeing;

use harness::TestResult;
use joining::at;
use seeing::Seeing;

// a thing moves by an alias, from a drawer written with an alias to another: its aliases, its cables (live and retired) and its
// mentions (live and retired) are the same rows, the line counts all of them after the move, one row in the table of moves names the owner
// and the hour of the database, the memories stay in their drawer, what was merged into it stays in its drawer, and no other thing and
// nothing outside the map changes.
#[test]
fn a_thing_moves_with_all_that_is_its_own_and_nothing_else_changes() -> TestResult {
    let house = Seeing::new()?;
    house.drawer_alias("app", "workshop")?;
    house.drawer_alias("yard", "docks")?;
    let (ma, mb, mc, md) = (
        house.save("bo", "app", "Pedal note")?,
        house.save("bo", "app", "Spring note")?,
        house.save("bo", "app", "Hydraulics note")?,
        house.save("bo", "app", "Fluid note")?,
    );
    let pedal = house.thing("app", "Brake Pedal", "brake pedal", "machine", "bo")?;
    let old = house.thing("app", "Old Pedal", "old pedal", "machine", "bo")?;
    house.merge(&old, &pedal)?;
    let clutch = house.thing("app", "Clutch", "clutch", "machine", "bo")?;
    let gearbox = house.thing("yard", "Gearbox", "gearbox", "machine", "bo")?;
    house.alias(&pedal, "Pedal", "pedal", Some(ma))?;
    house.alias(&pedal, "Foot Brake", "foot brake", None)?;
    house.paper_cable((&pedal, "uses", &clutch, "done"), "plan.md")?;
    house.memory_cable((&gearbox, "part_of", &pedal, "done"), mc, "bo")?;
    let retired = house.memory_cable((&pedal, "marks", &gearbox, "done"), md, "bo")?;
    house.retire_cable(&retired, "pat")?;
    house.paper_cable((&clutch, "uses", &gearbox, "done"), "plan.md")?;
    house.mention_row(ma, &pedal, "bo", 0)?;
    house.mention_row(mb, &pedal, "bo", 1)?;
    house.retire_mention(mb, &pedal)?;
    house.mention_row(mc, &clutch, "bo", 0)?;
    let others = format!("id <> {pedal}");
    let (things, aliases, cables, mentions, outside) = (
        house.rows("thing", "id", &others)?,
        house.rows("thing_alias", "id", "1")?,
        house.rows("cable", "id", "1")?,
        house.rows("mention", "memory, thing", "1")?,
        house.outside()?,
    );
    let own = format!(
        "SELECT id || '|' || name || '|' || plain || '|' || ifnull(kind, '-') || '|' || fixed || '|' || agent || '|' || at || '|' || ifnull(merged_into, '-') FROM thing WHERE id = {pedal}"
    );
    let own_before = house.cell(&own)?;
    assert_eq!(house.cell("SELECT count(*) FROM thing_move")?, "0");

    let out = house.done(&[
        "move",
        "Pedal:machine",
        "--from",
        "workshop",
        "--to",
        "docks",
    ])?;

    assert_eq!(
        out.stdout,
        "moved Brake Pedal | machine | from app to yard | aliases 2 | cables 3 | mentions 2\n"
    );
    assert_eq!(house.drawer_of(&pedal)?, "yard");
    assert_eq!(
        house.cell("SELECT count(*) || '|' || group_concat(thing || '|' || from_drawer || '|' || to_drawer || '|' || agent || '|' || (at GLOB '[0-9][0-9][0-9][0-9]-[0-9][0-9]-[0-9][0-9]T[0-9][0-9]:[0-9][0-9]:[0-9][0-9].[0-9][0-9][0-9]Z')) FROM thing_move")?,
        format!("1|{pedal}|app|yard|pat|1")
    );
    house.recent("(SELECT at FROM thing_move)")?;
    assert_eq!(
        house.cell(&own)?,
        own_before,
        "the thing changed more than its drawer"
    );
    assert_eq!(
        house.rows("thing", "id", &others)?,
        things,
        "another thing changed"
    );
    assert_eq!(house.rows("thing_alias", "id", "1")?, aliases);
    assert_eq!(
        house.rows("cable", "id", "1")?,
        cables,
        "a cable changed (its ends or its retirement)"
    );
    assert_eq!(house.rows("mention", "memory, thing", "1")?, mentions);
    assert_eq!(
        house.outside()?,
        outside,
        "a memory, an event or a task changed"
    );
    assert_eq!(
        house.drawer_of(&old)?,
        "app",
        "what was merged into it stays in its drawer"
    );
    assert_eq!(house.merged_into(&old)?, pedal);
    assert_eq!(
        house.cell("SELECT count(*) FROM pragma_foreign_key_check")?,
        "0"
    );
    Ok(())
}

// a thing with no kind goes to home; the kind chooses between two with one name; a thing goes where a merged thing with no kind has its
// name when it has a kind; two with a kind and one name live side by side; an at sign in the name is part of the name; one row per
// move, and no move merges anything.
#[test]
fn a_thing_moves_by_its_kind_to_home_and_where_nothing_live_is_in_the_way() -> TestResult {
    let house = Seeing::new()?;
    let key = house.thing("app", "Spare Key", "spare key", "", "bo")?;
    let out = house.done(&["move", "Spare Key", "--from", "app", "--to", "home"])?;
    assert_eq!(
        out.stdout,
        format!(
            "moved Spare Key | no kind | from app to {} | aliases 0 | cables 0 | mentions 0\n",
            house.home
        )
    );
    assert_eq!(house.drawer_of(&key)?, house.home);

    let (data, site) = (
        house.thing("app", "Lamp", "lamp", "data", "bo")?,
        house.thing("app", "Lamp", "lamp", "site", "bo")?,
    );
    let out = house.done(&["move", "Lamp:site", "--from", "app", "--to", "lab"])?;
    assert_eq!(
        out.stdout,
        "moved Lamp | site | from app to lab | aliases 0 | cables 0 | mentions 0\n"
    );
    assert_eq!(house.drawer_of(&site)?, "lab");
    assert_eq!(
        house.drawer_of(&data)?,
        "app",
        "only the one of the kind that was given moved"
    );

    let washer = house.thing("app", "Washer", "washer", "data", "bo")?;
    let bare = house.thing("yard", "Washer", "washer", "", "bo")?;
    let pack = house.thing("yard", "Washer Pack", "washer pack", "data", "bo")?;
    house.merge(&bare, &pack)?;
    let out = house.done(&["move", "Washer", "--from", "app", "--to", "yard"])?;
    assert_eq!(
        out.stdout,
        "moved Washer | data | from app to yard | aliases 0 | cables 0 | mentions 0\n"
    );
    assert_eq!(
        house.drawer_of(&washer)?,
        "yard",
        "a merged thing with no kind does not count"
    );

    let cog = house.thing("app", "Cog", "cog", "data", "bo")?;
    house.thing("yard", "Cog", "cog", "site", "bo")?;
    let out = house.done(&["move", "Cog", "--from", "app", "--to", "yard"])?;
    assert_eq!(
        out.stdout,
        "moved Cog | data | from app to yard | aliases 0 | cables 0 | mentions 0\n"
    );
    assert_eq!(house.drawer_of(&cog)?, "yard");
    assert_eq!(
        house.cell("SELECT count(*) FROM thing WHERE drawer = 'yard' AND plain = 'cog'")?,
        "2"
    );

    let bot = at("bot", "shop");
    let at_sign = house.thing("app", &bot, &bot, "data", "bo")?;
    let out = house.done(&["move", &bot, "--from", "app", "--to", "lab"])?;
    assert_eq!(
        out.stdout,
        format!("moved {bot} | data | from app to lab | aliases 0 | cables 0 | mentions 0\n")
    );
    assert_eq!(house.drawer_of(&at_sign)?, "lab");
    assert_eq!(
        house.cell("SELECT count(*) FROM thing_move")?,
        "5",
        "one row per move"
    );
    assert_eq!(
        house.cell("SELECT count(*) FROM thing WHERE merged_into IS NOT NULL")?,
        "1",
        "a move merges nothing"
    );
    assert_eq!(
        house.cell("SELECT count(*) FROM pragma_foreign_key_check")?,
        "0"
    );
    Ok(())
}

// the name of a merged thing is not a way to the one that stayed: after a true merge, with its alias, a move by the old name is refused
// and the one that stayed is not moved.
#[test]
fn the_old_name_of_a_merged_thing_does_not_move_the_one_that_stayed() -> TestResult {
    let house = Seeing::new()?;
    let stays = house.thing("app", "Front Gate", "front gate", "machine", "bo")?;
    house.thing("app", "Old Name", "old name", "machine", "bo")?;
    house.thing("app", "Rail", "rail", "machine", "bo")?;
    house.done(&["merge", "Old Name", "--into", "Front Gate"])?;
    assert_eq!(house.aliases_of(&stays)?, "old name:-:pat");

    let out = house.refused(&["move", "Old Name", "--from", "app", "--to", "lab"], 1)?;
    assert_eq!(
        out.stderr,
        "kioku: thing 'Old Name' was merged into 'Front Gate' (drawer app): it is not moved\n"
    );
    assert_eq!(house.drawer_of(&stays)?, "app");
    house.done(&["move", "Rail", "--from", "app", "--to", "lab"])?;
    Ok(())
}
