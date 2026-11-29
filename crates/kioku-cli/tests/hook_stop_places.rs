//! Of which drawer a path is, and where the house is: the deepest drawer with a folder holds the path, compared in the
//! clean and the resolved forms and named only by what was written; what is outside the house is nobody's; and a house
//! that does not answer neither bounces nor fails.

#[path = "support/harness.rs"]
mod harness;
#[path = "support/stop.rs"]
mod stops;

use harness::TestResult;
use std::path::Path;
use stops::{Rec, World, notice, said_nothing};

fn two(world: &World, first: &Path, second: &Path) -> Rec {
    let mut rec = world.rec();
    rec.person("build").write(first).write(second);
    rec
}

fn link(from: &Path, to: &Path) -> TestResult {
    std::os::unix::fs::symlink(from, to)?;
    Ok(())
}

// a link to the house, a link to a folder of the drawer and a folder that does not exist yet are all the same drawer,
// and the notice never says the link.
#[test]
fn paths_are_compared_clean_and_resolved_and_named_as_written() -> TestResult {
    let world = World::new()?;
    let house_link = world.sb.root().join("link");
    link(&world.house(), &house_link)?;
    link(&world.extra, &world.house().join("projects/viaextra"))?;
    let by = house_link.join("projects/forge");
    let text = notice(world.close(
        Some("bo"),
        &two(&world, &by.join("gate.rs"), &by.join("hinge.rs")),
    )?)?;
    assert!(
        text.contains("forge") && text.contains("gate.rs") && !text.contains("link"),
        "{text}"
    );
    let text = notice(
        world.close_run(
            world
                .runner()
                .home_var(&house_link.display().to_string())
                .agent("bo"),
            &world.two_in_forge(),
        )?,
    )?;
    assert!(text.contains("forge"), "{text}");
    let text = notice(
        world.close_run(
            world
                .runner()
                .home_var(&house_link.display().to_string())
                .agent("bo"),
            &two(&world, &by.join("gate.rs"), &by.join("hinge.rs")),
        )?,
    )?;
    assert!(text.contains("forge") && !text.contains("link"), "{text}");
    let via = world.house().join("projects/viaextra");
    let text = notice(world.close(
        Some("bo"),
        &two(&world, &via.join("a.rs"), &via.join("b.rs")),
    )?)?;
    assert!(
        text.contains("forge")
            && text.contains("a.rs")
            && !text.contains("viaextra")
            && !text.contains("home"),
        "{text}"
    );
    link(&world.outside(), &world.forge.join("out"))?;
    let out = world.forge.join("out");
    let text = notice(world.close(
        Some("bo"),
        &two(&world, &out.join("a.rs"), &out.join("b.rs")),
    )?)?;
    assert!(
        text.contains("forge"),
        "a link inside the drawer that leaves the house: {text}"
    );
    let same = two(&world, &world.forge.join("gate.rs"), &by.join("gate.rs"));
    said_nothing(
        world.close(Some("bo"), &same)?,
        "one file written by two names",
    )?;
    let new = by.join("new");
    let text = notice(world.close(
        Some("bo"),
        &two(&world, &new.join("a.rs"), &new.join("b.rs")),
    )?)?;
    assert!(text.contains("forge"), "{text}");
    Ok(())
}

// the drawer is the deepest one: its subfolders and the folders it was given besides count, and files of two drawers
// are not added up; `.` and `..` are taken out.
#[test]
fn the_drawer_is_the_deepest_that_holds_the_path() -> TestResult {
    let world = World::new()?;
    let (forge, quarry, extra) = (&world.forge, &world.quarry, &world.extra);
    let text = notice(world.close(
        Some("bo"),
        &two(
            &world,
            &forge.join("src/deep/one.rs"),
            &forge.join("src/two.rs"),
        ),
    )?)?;
    assert!(
        text.contains("forge") && text.contains("one.rs") && text.contains("two.rs"),
        "{text}"
    );
    notice(world.close(
        Some("bo"),
        &two(&world, &forge.join("gate.rs"), &extra.join("hinge.rs")),
    )?)?;
    notice(world.close(
        Some("bo"),
        &two(&world, &extra.join("hinge.rs"), &extra.join("latch.rs")),
    )?)?;
    said_nothing(
        world.close(
            Some("bo"),
            &two(&world, &forge.join("gate.rs"), &quarry.join("hinge.rs")),
        )?,
        "one in each drawer",
    )?;
    let dotted_a = forge.join("../quarry/one.rs");
    let dotted_b = quarry.join("./two.rs");
    let text = notice(world.close(Some("bo"), &two(&world, &dotted_a, &dotted_b))?)?;
    assert!(text.contains("quarry") && !text.contains("forge"), "{text}");
    Ok(())
}

// what is outside the house is nobody's, alone or next to what is inside; and a file of the house that no drawer holds
// is of `home`.
#[test]
fn what_is_outside_the_house_is_nobodys() -> TestResult {
    let world = World::new()?;
    let out = world.outside();
    said_nothing(
        world.close(
            Some("bo"),
            &two(&world, &out.join("one.rs"), &out.join("two.rs")),
        )?,
        "two outside",
    )?;
    said_nothing(
        world.close(
            Some("bo"),
            &two(&world, &world.forge.join("gate.rs"), &out.join("two.rs")),
        )?,
        "one in, one out",
    )?;
    let mut rec = world.rec();
    let command = format!(
        "cat > {o}/a.rs <<'EOF'\nx\nEOF\necho y | tee {o}/b.rs",
        o = out.display()
    );
    rec.person("build").bash(&command);
    said_nothing(
        world.close(Some("bo"), &rec)?,
        "two outside by the terminal",
    )?;
    let text = notice(world.close(
        Some("bo"),
        &two(
            &world,
            &world.house().join("a.md"),
            &world.house().join("b.md"),
        ),
    )?)?;
    assert!(text.contains("home") && text.contains("a.md"), "{text}");
    Ok(())
}

// without `KIOKU_HOME` the house is the one above the folder that the input gives, and not the one of where the program
// runs; a folder outside every house has none.
#[test]
fn the_house_is_found_from_the_folder_of_the_input() -> TestResult {
    let world = World::new()?;
    let rec = world.two_in_forge();
    let out = world.outside();
    let text = notice(world.close_run(world.runner().no_home().dir(&out).agent("bo"), &rec)?)?;
    assert!(text.contains("forge"), "{text}");
    let nowhere = out.display().to_string();
    let blind = {
        std::fs::write(world.record_path(), rec.text())?;
        let mut input = world.input(&world.record_path());
        input["cwd"] = serde_json::json!(nowhere);
        stops::answer(
            &world
                .runner()
                .no_home()
                .dir(&world.forge)
                .agent("bo")
                .stdin(input.to_string().as_bytes())
                .run()?,
        )?
    };
    said_nothing(blind, "no house above the folder of the input")?;
    Ok(())
}

fn copy_dir(from: &Path, to: &Path) -> TestResult {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

// a house that does not answer (no folder, no database, a database that is not one, a database that cannot be read)
// neither bounces nor fails; the same record with the house standing bounces.
#[test]
fn a_house_that_does_not_answer_is_not_a_bounce_and_not_a_failure() -> TestResult {
    use std::os::unix::fs::PermissionsExt;
    let world = World::new()?;
    for name in ["good", "unreadable", "broken", "empty"] {
        let copy = world.sb.root().join(name);
        copy_dir(&world.house(), &copy)?;
        let forge = copy.join("projects/forge");
        let rec = two(&world, &forge.join("gate.rs"), &forge.join("hinge.rs"));
        let db = copy.join(".kioku/kioku.db");
        match name {
            "unreadable" => std::fs::set_permissions(&db, std::fs::Permissions::from_mode(0o000))?,
            "broken" => std::fs::write(
                &db,
                "this is not a database, just text that is long enough to be taken for one",
            )?,
            "empty" => std::fs::remove_dir_all(copy.join(".kioku"))?,
            _ => {}
        }
        let found = world.close_run(
            world
                .runner()
                .home_var(&copy.display().to_string())
                .agent("bo"),
            &rec,
        )?;
        if name == "good" {
            notice(found)?;
        } else if name != "unreadable" || std::fs::File::open(&db).is_err() {
            said_nothing(found, name)?;
        }
    }
    let rec = world.two_in_forge();
    for home in ["/nonexistent-house", "", "line\nbreak\u{1b}[31mx"] {
        said_nothing(
            world.close_run(world.runner().home_var(home).agent("bo"), &rec)?,
            home,
        )?;
    }
    Ok(())
}
