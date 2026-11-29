//! The handler of panics of the server: the default one writes on the error output, and nothing may.

/// Replaces the handler of panics by one that writes nothing.
pub fn silence() {
    std::panic::set_hook(Box::new(|_| {}));
}

#[cfg(test)]
mod tests {
    use super::silence;
    use std::process::Command;

    const CHILD: &str = "KIOKU_MCP_PANIC_CHILD";

    // runs this same test in a child process: with the handler installed a panic leaves nothing on the error output.
    #[test]
    fn a_panic_writes_nothing_on_the_error_output() {
        if std::env::var_os(CHILD).is_some() {
            silence();
            let joined = std::thread::spawn(|| panic!("boom with a message")).join();
            assert!(joined.is_err());
            return;
        }
        let me = std::env::current_exe().unwrap();
        let done = Command::new(me)
            .args([
                "--exact",
                "panics::tests::a_panic_writes_nothing_on_the_error_output",
                "--nocapture",
                "--test-threads",
                "1",
            ])
            .env(CHILD, "1")
            .output()
            .unwrap();
        assert!(
            done.status.success(),
            "{}",
            String::from_utf8_lossy(&done.stderr)
        );
        let said = String::from_utf8_lossy(&done.stderr);
        assert!(said.is_empty(), "the handler wrote: {said}");
    }
}
