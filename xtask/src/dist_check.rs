//! What `dist` looks at before it builds (the machine) and in what it built (the executables and a run of them).

use crate::runner::{Ran, Runner};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

/// The target the executables are built for on a machine whose processor is `arch`, as Rust names it
/// (`std::env::consts::ARCH`), or `None` when no executable is handed out for that processor.
#[must_use]
pub fn target_for(arch: &str) -> Option<&'static str> {
    match arch {
        "x86_64" => Some("x86_64-unknown-linux-musl"),
        "aarch64" => Some("aarch64-unknown-linux-musl"),
        _ => None,
    }
}
/// The C compiler that SQLite needs for the target: the one of the system links against the wrong C library.
const C_COMPILER: &str = "musl-gcc";
/// The title that `save` keeps and `search` has to find in the new house.
const TITLE: &str = "Static check marker";

/// Segment kinds of an ELF file: the one that lists what the program is linked to, and the one that names the loader.
const PT_DYNAMIC: u64 = 2;
const PT_INTERP: u64 = 3;
/// The entry of the dynamic segment that names a library.
const DT_NEEDED: u64 = 1;

/// What the machine lacks to build for `target`, in one line, or `None` when it has everything.
#[must_use]
pub fn lacking(runner: &dyn Runner, root: &Path, target: &str) -> Option<String> {
    let mut missing = Vec::new();
    let has_library = runner
        .run(
            "rustc",
            &["--print", "target-libdir", "--target", target],
            root,
        )
        .ok()
        .filter(Ran::success)
        .is_some_and(|ran| Path::new(ran.output.trim()).is_dir());
    if !has_library {
        missing.push(format!(
            "the Rust standard library for {target} (`rustup target add {target}`, or the package rust-musl)"
        ));
    }
    if runner.run(C_COMPILER, &["--version"], root).is_err() {
        missing.push(format!("the C compiler {C_COMPILER} (the package musl)"));
    }
    (!missing.is_empty()).then(|| {
        format!(
            "cannot build for {target}: missing {}",
            missing.join(" and ")
        )
    })
}

/// The number of `size` bytes (at most 8) at `at`, little endian.
fn number(bytes: &[u8], at: usize, size: usize) -> Option<u64> {
    let slice = bytes.get(at..at.checked_add(size)?)?;
    let mut word = [0u8; 8];
    word.get_mut(..size)?.copy_from_slice(slice);
    Some(u64::from_le_bytes(word))
}

/// A field of a table: the number of `size` bytes at `at` as an offset.
fn offset(bytes: &[u8], at: usize, size: usize) -> Option<usize> {
    usize::try_from(number(bytes, at, size)?).ok()
}

/// The program headers of a 64-bit file: kind, where the segment starts and how long it is.
fn segments(bytes: &[u8]) -> Option<Vec<(u64, usize, usize)>> {
    let start = offset(bytes, 32, 8)?;
    let width = offset(bytes, 54, 2)?;
    (0..offset(bytes, 56, 2)?)
        .map(|index| {
            let at = start.checked_add(index.checked_mul(width)?)?;
            Some((
                number(bytes, at, 4)?,
                offset(bytes, at.checked_add(8)?, 8)?,
                offset(bytes, at.checked_add(32)?, 8)?,
            ))
        })
        .collect()
}

/// Whether the dynamic segment names a library.
fn names_a_library(bytes: &[u8], start: usize, length: usize) -> bool {
    (0..length / 16)
        .map_while(|index| number(bytes, start.checked_add(index.checked_mul(16)?)?, 8))
        .take_while(|tag| *tag != 0)
        .any(|tag| tag == DT_NEEDED)
}

/// Why the bytes are not a static executable, or `None` when they are.
#[must_use]
pub fn not_static(bytes: &[u8]) -> Option<String> {
    if !bytes.starts_with(b"\x7fELF") || bytes.get(4) != Some(&2) || bytes.get(5) != Some(&1) {
        return Some("it is not a 64-bit little-endian ELF file".to_owned());
    }
    let Some(found) = segments(bytes) else {
        return Some("its program headers cannot be read".to_owned());
    };
    for (kind, start, length) in found {
        if kind == PT_INTERP {
            return Some("it asks for a loader".to_owned());
        }
        if kind == PT_DYNAMIC && names_a_library(bytes, start, length) {
            return Some("it asks for libraries".to_owned());
        }
    }
    None
}

/// The folders among `paths` that appear written in the bytes.
#[must_use]
pub fn paths_inside(bytes: &[u8], paths: &[PathBuf]) -> Vec<String> {
    paths
        .iter()
        .filter(|path| path.as_os_str().len() > 1)
        .filter(|path| {
            let needle = path.as_os_str().as_bytes();
            bytes.windows(needle.len()).any(|window| window == needle)
        })
        .map(|path| path.display().to_string())
        .collect()
}

/// What is wrong with the executable `name` at `path`, one line each: not static, or a folder of the build machine inside.
#[must_use]
pub fn inspect(name: &str, path: &Path, paths: &[PathBuf]) -> Vec<String> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) => return vec![format!("{name}: cannot read {}: {error}", path.display())],
    };
    let mut problems: Vec<String> = not_static(&bytes)
        .map(|why| format!("{name}: not static: {why}"))
        .into_iter()
        .collect();
    problems.extend(
        paths_inside(&bytes, paths)
            .into_iter()
            .map(|found| format!("{name}: holds the path {found}")),
    );
    problems
}

static NEXT: AtomicU32 = AtomicU32::new(0);

/// A folder that is removed when it goes out of scope.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> std::io::Result<Self> {
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("kioku-dist-{}-{number}", std::process::id()));
        std::fs::create_dir(&dir)?;
        Ok(Self(dir))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// Runs `program` with `arguments` in `dir`, alone in an empty environment plus `set`. The error is the line that says
/// which command of which program failed.
fn run_clean(
    runner: &dyn Runner,
    dir: &Path,
    set: &[String],
    program: &Path,
    label: &str,
    arguments: &[&str],
) -> Result<String, String> {
    let mut words: Vec<&str> = vec!["-i"];
    words.extend(set.iter().map(String::as_str));
    let program_text = program.to_string_lossy();
    words.push(&program_text);
    words.extend(arguments);
    let name = program
        .file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned());
    let ran = runner
        .run("env", &words, dir)
        .map_err(|error| format!("{name} {label}: cannot start: {error}"))?;
    if ran.success() {
        Ok(ran.output)
    } else {
        let last = ran.tail(1).join("");
        Err(format!(
            "{name} {label}: ended with status {:?}: {last}",
            ran.code
        ))
    }
}

/// Opens a new house in a scratch folder with the executables in `release`, saves a memory and searches for it, and
/// starts the server with its input closed. The folder is removed whatever happens.
///
/// # Errors
/// Says which command of which program failed.
pub fn cycle(runner: &dyn Runner, path: Option<String>, release: &Path) -> Result<(), String> {
    let scratch =
        Scratch::new().map_err(|error| format!("cannot make a scratch folder: {error}"))?;
    let (home, house) = (scratch.0.join("home"), scratch.0.join("house"));
    for dir in [&home, &house] {
        std::fs::create_dir(dir)
            .map_err(|error| format!("cannot make {}: {error}", dir.display()))?;
    }
    let set = [
        format!("HOME={}", home.display()),
        format!("KIOKU_HOME={}", house.display()),
        format!("PATH={}", path.unwrap_or_default()),
    ];
    let mut with_agent = set.to_vec();
    with_agent.push("KIOKU_AGENT=ana".to_owned());
    let kioku = release.join("kioku");
    let run = |set: &[String], label: &str, arguments: &[&str]| {
        run_clean(runner, &house, set, &kioku, label, arguments)
    };
    run(&set, "admin init", &["admin", "init", "--owner", "owner"])?;
    run(&set, "admin agent add", &["admin", "agent", "add", "ana"])?;
    run(&with_agent, "brief", &["brief"])?;
    let body = "The keys of a rented bike stay in the shop until the deposit is paid";
    run(
        &with_agent,
        "save",
        &["save", "--kind", "lesson", "--", TITLE, body],
    )?;
    let found = run(&with_agent, "search", &["search", "marker"])?;
    if !found.contains(TITLE) {
        return Err("kioku search: did not find what save kept".to_owned());
    }
    run_clean(
        runner,
        &house,
        &set,
        &release.join("kioku-mcp"),
        "start",
        &[],
    )
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runner::fake::Fake;
    use crate::testutil::{PT_DYNAMIC, PT_INTERP, PT_LOAD, TempDir, dynamic, elf, static_elf};

    const TARGET: &str = "x86_64-unknown-linux-musl";

    #[test]
    fn a_static_executable_is_told_from_one_that_asks_for_a_loader_or_a_library() {
        assert_eq!(not_static(&static_elf()), None);
        let loader = elf(&[(PT_INTERP, b"/lib/ld.so\0".to_vec())]);
        assert!(not_static(&loader).is_some_and(|why| why.contains("loader")));
        let library = elf(&[(PT_LOAD, vec![0]), (PT_DYNAMIC, dynamic(&[1]))]);
        assert!(not_static(&library).is_some_and(|why| why.contains("librar")));
        assert!(not_static(b"#!/bin/sh\nexit 0\n").is_some());
    }

    #[test]
    fn a_folder_of_the_build_machine_inside_a_program_is_found_by_the_name_of_the_program() {
        let dir = TempDir::new();
        let mut leaky = static_elf();
        leaky.extend(b"panicked at /work/repo/src/lib.rs\0");
        dir.write_bytes("leaky", &leaky);
        dir.write_bytes("clean", &static_elf());
        let paths = [
            PathBuf::from("/work/repo"),
            PathBuf::from("/users/x/.cargo"),
        ];
        assert_eq!(inspect("clean", &dir.path().join("clean"), &paths).len(), 0);
        let found = inspect("kioku", &dir.path().join("leaky"), &paths);
        assert_eq!(found, vec!["kioku: holds the path /work/repo".to_owned()]);
        assert!(
            inspect("kioku", &dir.path().join("none"), &paths)[0].starts_with("kioku: cannot read")
        );
    }

    #[test]
    fn what_the_machine_lacks_is_said_in_one_line_that_names_it() {
        let both = Fake::new(&[
            ("target-libdir", Some((0, "/no/such/folder\n"))),
            ("musl-gcc", None),
        ]);
        let line = lacking(&both, Path::new("/work/repo"), TARGET).unwrap_or_default();
        assert!(!line.contains('\n'), "{line}");
        assert!(
            line.contains(TARGET) && line.contains("rust-musl"),
            "{line}"
        );
        assert!(line.contains("musl-gcc"), "{line}");
        let only_the_compiler =
            Fake::new(&[("target-libdir", Some((0, "/\n"))), ("musl-gcc", None)]);
        let line = lacking(&only_the_compiler, Path::new("/work/repo"), TARGET).unwrap_or_default();
        assert!(
            line.contains("musl-gcc") && !line.contains("rust-musl"),
            "{line}"
        );
        let all = Fake::new(&[("target-libdir", Some((0, "/\n")))]);
        assert_eq!(lacking(&all, Path::new("/work/repo"), TARGET), None);
    }
}
