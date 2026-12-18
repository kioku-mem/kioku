//! A computer for the tests of `kioku setup`: an empty home folder of the user, the program installed in a folder that can be
//! trusted, a `PATH` of programs that the test makes, and runs from a folder outside every house, with no variable of Kioku.
#![allow(dead_code, reason = "each test file uses its own part of the computer")]

use crate::harness::{Out, Sandbox, TestResult};
use crate::hookup::{Call, Installed};
use crate::machine::{QUIET, put, stub, text};
use std::error::Error;
use std::path::PathBuf;

/// A fake `OpenCode` 2.x for setup tests: answers its version to `--version` and leaves a mark on any other call.
const OPENCODE_V2: &str = "#!/bin/sh\n[ \"$1\" = --version ] && { echo 'opencode v2.4.4'; exit 0; }\necho started > \"$HOME/started\"\n";

/// The user of the system, and so the owner of the house that `setup` opens.
pub const USER: &str = "ana";

pub struct Computer {
    pub sandbox: Sandbox,
    pub installed: Installed,
    pub bin: PathBuf,
}

impl Computer {
    /// A computer with the stub programs of `programs`; `claude` answers well, the others leave a mark if they start.
    pub fn new(programs: &[&str]) -> Result<Self, Box<dyn Error>> {
        let sandbox = Sandbox::new()?;
        let bin = sandbox.root().join("bin");
        std::fs::create_dir_all(&bin)?;
        for program in programs {
            stub(&bin.join(program))?;
        }
        if programs.contains(&"claude") {
            put(&bin.join("claude"), QUIET.as_bytes())?;
        }
        if programs.contains(&"opencode") {
            put(&bin.join("opencode"), OPENCODE_V2.as_bytes())?;
        }
        Ok(Self {
            sandbox,
            installed: Installed::new(true)?,
            bin,
        })
    }

    pub fn user(&self) -> PathBuf {
        self.sandbox.user_home()
    }

    /// A run of the installed program with `args`, as the user, from the folder outside the house.
    pub fn call(&self, args: &[&str]) -> Call<'_> {
        Call::new(&self.sandbox, &self.installed.exe(), args)
            .no_home()
            .dir(&self.sandbox.outside())
            .path(&text(&self.bin))
            .var("USER", USER)
    }

    pub fn run(&self, args: &[&str]) -> Result<Out, Box<dyn Error>> {
        self.call(args).run()
    }

    /// Whether a stub program was started.
    pub fn started(&self) -> bool {
        self.user().join("started").exists()
    }

    /// Makes the folder of the settings of a tool that is found by its folder.
    pub fn folder(&self, relative: &str) -> TestResult {
        std::fs::create_dir_all(self.user().join(relative))?;
        Ok(())
    }
}
