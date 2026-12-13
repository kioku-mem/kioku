//! The server decides the drawer by the folder it runs in, with the same rule as the terminal program.

#[path = "support/house.rs"]
mod house;
#[path = "support/speak.rs"]
mod speak;
#[path = "support/twin.rs"]
mod twin;

use house::Sandbox;
use speak::TestResult;
use twin::{Call, run_twin};

// from a subfolder of a drawer the server finds the drawer, and says and leaves what the terminal program does.
#[test]
fn the_server_finds_the_drawer_of_a_subfolder() -> TestResult {
    let sandbox = Sandbox::new()?;
    sandbox.full_house()?;
    let deep = sandbox.house().join("projects/app/src");
    std::fs::create_dir_all(&deep)?;
    let brief = Call::tool("memory_brief", serde_json::json!({}));
    let both = run_twin(
        &sandbox,
        (Some("ana"), Some(&deep), None),
        (&["brief"], None),
        &brief,
    )?;
    assert!(
        both.server
            .text()
            .contains("\ndrawer app (from the folder projects/app) | "),
        "{}",
        both.server.text()
    );
    Ok(())
}
