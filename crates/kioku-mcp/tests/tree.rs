//! The tree of packages: the server brings its own packages and the terminal and the core load none of them. The terminal
//! loads `serde_json` for the hooks, so that package is not one of the server's alone; the core still loads none of it.

use serde_json::Value;
use std::collections::BTreeSet;
use std::error::Error;
use std::process::Command;

type TestResult = Result<(), Box<dyn Error>>;

fn cargo(args: &[&str]) -> Result<String, Box<dyn Error>> {
    let program = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let done = Command::new(program)
        .args(args)
        .current_dir(env!("CARGO_MANIFEST_DIR"))
        .output()?;
    if !done.status.success() {
        return Err(format!("cargo {args:?}: {}", String::from_utf8_lossy(&done.stderr)).into());
    }
    Ok(String::from_utf8_lossy(&done.stdout).into_owned())
}

/// The names of the packages a package loads, for this platform, without versions.
fn tree(package: &str) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let text = cargo(&[
        "tree",
        "--locked",
        "--offline",
        "-p",
        package,
        "-e",
        "normal,build",
        "--prefix",
        "none",
        "--format",
        "{p}",
    ])?;
    Ok(text
        .lines()
        .filter_map(|line| line.split_whitespace().next())
        .map(str::to_owned)
        .collect())
}

fn metadata() -> Result<Value, Box<dyn Error>> {
    Ok(serde_json::from_str(&cargo(&[
        "metadata",
        "--locked",
        "--offline",
        "--no-deps",
        "--format-version",
        "1",
    ])?)?)
}

/// What a package of the workspace asks of one of its dependencies.
fn dependency(meta: &Value, package: &str, name: &str) -> Result<Value, Box<dyn Error>> {
    meta.get("packages")
        .and_then(Value::as_array)
        .and_then(|list| {
            list.iter()
                .find(|entry| entry.get("name") == Some(&Value::from(package)))
        })
        .and_then(|entry| entry.get("dependencies"))
        .and_then(Value::as_array)
        .and_then(|list| {
            list.iter()
                .find(|entry| entry.get("name") == Some(&Value::from(name)))
        })
        .cloned()
        .ok_or_else(|| format!("{package} does not depend on {name}").into())
}

const OF_THE_SERVER: [&str; 11] = [
    "rmcp",
    "tokio",
    "tokio-util",
    "mio",
    "socket2",
    "schemars",
    "pastey",
    "uuid",
    "tracing",
    "futures",
    "tokio-macros",
];

// the terminal and the core load nothing that belongs to the server: only the server pays for its packages.
#[test]
fn the_terminal_and_the_core_load_none_of_the_packages_of_the_server() -> TestResult {
    for package in ["kioku-cli", "kioku-core"] {
        let loaded = tree(package)?;
        for name in OF_THE_SERVER {
            assert!(!loaded.contains(name), "{package} loads {name}");
        }
    }
    Ok(())
}

// the hooks of the terminal read JSON, the core does not: `serde_json` belongs to the terminal and the server, not to the core.
#[test]
fn the_core_loads_no_json_package() -> TestResult {
    let core = tree("kioku-core")?;
    assert!(!core.contains("serde_json"), "the core loads serde_json");
    assert!(tree("kioku-cli")?.contains("serde_json"));
    Ok(())
}

// the server asks for `serde_json` the way the terminal does, so both share one build of it.
#[test]
fn the_server_asks_for_serde_json_as_the_terminal_does() -> TestResult {
    let meta = metadata()?;
    let terminal = dependency(&meta, "kioku-cli", "serde_json")?;
    let server = dependency(&meta, "kioku-mcp", "serde_json")?;
    for key in ["req", "uses_default_features", "features"] {
        assert_eq!(server.get(key), terminal.get(key), "{key}");
    }
    Ok(())
}

// the server hangs from the terminal library and not from the core.
#[test]
fn the_server_depends_on_the_terminal_and_not_on_the_core() -> TestResult {
    let meta = metadata()?;
    dependency(&meta, "kioku-mcp", "kioku-cli")?;
    assert!(
        dependency(&meta, "kioku-mcp", "kioku-core").is_err(),
        "the server depends on the core"
    );
    Ok(())
}

// the library is pinned to one version with only the features that are used, and the engine has only two features.
#[test]
fn the_library_and_the_engine_ask_for_no_more_than_they_use() -> TestResult {
    let meta = metadata()?;
    let rmcp = dependency(&meta, "kioku-mcp", "rmcp")?;
    assert_eq!(rmcp.get("req"), Some(&Value::from("=3.12.0")));
    assert_eq!(rmcp.get("uses_default_features"), Some(&Value::from(false)));
    assert_eq!(
        rmcp.get("features"),
        Some(&serde_json::json!(["server", "transport-io"]))
    );
    let tokio = dependency(&meta, "kioku-mcp", "tokio")?;
    assert_eq!(
        tokio.get("uses_default_features"),
        Some(&Value::from(false))
    );
    let mut features: Vec<&str> = tokio
        .get("features")
        .and_then(Value::as_array)
        .map_or_default(|list| list.iter().filter_map(Value::as_str).collect());
    features.sort_unstable();
    assert_eq!(features, ["rt", "time"]);
    Ok(())
}

// what the server adds to the terminal is at most the 57 packages measured, and none of them reaches the network.
#[test]
fn the_server_adds_at_most_57_packages_and_none_of_the_network() -> TestResult {
    let terminal = tree("kioku-cli")?;
    let server = tree("kioku-mcp")?;
    let added: Vec<&String> = server
        .difference(&terminal)
        .filter(|name| name.as_str() != "kioku-mcp")
        .collect();
    assert!(
        added.len() <= 57,
        "{} packages enter: {added:?}",
        added.len()
    );
    for banned in [
        "reqwest",
        "hyper",
        "hyper-util",
        "h2",
        "ureq",
        "isahc",
        "curl",
        "surf",
        "attohttpc",
        "axum",
        "tower",
        "tower-http",
        "rustls",
        "openssl",
        "openssl-sys",
        "native-tls",
        "chrono",
        "base64",
        "tiny_http",
        "tungstenite",
        "tokio-tungstenite",
        "warp",
        "actix-web",
        "actix-http",
        "rocket",
    ] {
        assert!(!server.contains(banned), "the server loads {banned}");
    }
    Ok(())
}
