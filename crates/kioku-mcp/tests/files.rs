//! Files: the server leaves nothing outside the house, and in the house only what the terminal leaves for the same commands.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;

use house::Sandbox;
use speak::TestResult;
use std::path::Path;

/// The names, the kind and the size of everything under a folder, in order.
fn listing(folder: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in std::fs::read_dir(&next)? {
            let entry = entry?;
            let meta = entry.metadata()?;
            let name = entry.path().strip_prefix(folder)?.display().to_string();
            found.push(format!(
                "{name} {} {}",
                if meta.is_dir() { "dir" } else { "file" },
                if meta.is_dir() { 0 } else { meta.len() }
            ));
            if meta.is_dir() {
                pending.push(entry.path());
            }
        }
    }
    found.sort();
    Ok(found)
}

/// The names only, without sizes, for the folder of the house, where the database changes.
fn names(folder: &Path) -> Result<Vec<String>, Box<dyn std::error::Error>> {
    Ok(listing(folder)?
        .into_iter()
        .filter_map(|line| line.rsplit_once(' ').map(|(name, _)| name.to_owned()))
        .filter(|name| !name.ends_with("-wal file") && !name.ends_with("-shm file"))
        .collect())
}

const WRITING: [&[&str]; 6] = [
    &["open", "--why", "Why", "A task"],
    &["jot", "a note"],
    &["save", "--kind", "lesson", "A title", "a body"],
    &["list", "--all"],
    &["brief"],
    &["show", "999"],
];

// a conversation with writes, reads and a refusal leaves nothing in the user folder, in the temporary folder or in the
// folder it runs from, and leaves in the house the files that the terminal leaves for the same commands.
#[test]
fn the_server_leaves_nothing_outside_the_house_and_in_it_what_the_terminal_leaves() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let copy = sandbox.copy_house("house-for-the-terminal")?;
    let user = listing(&sandbox.user_home())?;
    let tmp = listing(&sandbox.tmp())?;
    let outside = listing(&sandbox.outside())?;
    let mut server = sandbox
        .launch()
        .agent("bo")
        .dir(&sandbox.outside())
        .start()?;
    server.handshake()?;
    for (index, args) in WRITING.iter().enumerate() {
        let id = i64::try_from(index)?.saturating_add(10);
        server.run(id, args, None)?;
    }
    server.run(
        40,
        &["save", "--kind", "lesson", "From input", "-"],
        Some("a body\nfrom the input\n"),
    )?;
    server.finish()?;
    for args in WRITING {
        sandbox
            .kioku(args)
            .agent("bo")
            .house(&copy)
            .dir(&sandbox.outside())
            .run()?;
    }
    sandbox
        .kioku(&["save", "--kind", "lesson", "From input", "-"])
        .agent("bo")
        .house(&copy)
        .dir(&sandbox.outside())
        .stdin(b"a body\nfrom the input\n")
        .run()?;
    assert_eq!(
        listing(&sandbox.user_home())?,
        user,
        "the user folder changed"
    );
    assert_eq!(
        listing(&sandbox.tmp())?,
        tmp,
        "the temporary folder changed"
    );
    assert_eq!(
        listing(&sandbox.outside())?,
        outside,
        "the folder it runs from changed"
    );
    assert_eq!(
        names(&sandbox.house())?,
        names(&copy)?,
        "the house holds other files than the terminal leaves"
    );
    Ok(())
}
