//! The folders where the tools keep their settings, as the installer and `kioku sync` find them for one user.

use crate::admin_detect::given_folder;
use crate::install_agents::{Platform, Under};
use std::path::{Path, PathBuf};

/// The configuration folder of `OpenCode`: `OPENCODE_CONFIG_DIR` when set and not empty (resolved from `cwd`), else
/// `$XDG_CONFIG_HOME/opencode` when `XDG_CONFIG_HOME` is an absolute path on Unix, else `<home>/.config/opencode`.
pub(crate) fn opencode_dir(home: Option<&Path>, cwd: &Path) -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("OPENCODE_CONFIG_DIR").filter(|value| !value.is_empty()) {
        return Some(cwd.join(dir));
    }
    if !cfg!(windows)
        && let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|dir| dir.is_absolute())
    {
        return Some(xdg.join("opencode"));
    }
    home.map(|dir| dir.join(".config").join("opencode"))
}

/// The folders where the platforms keep their settings.
pub(crate) struct Folders {
    pub(crate) claude: PathBuf,
    /// The folder of Claude Code when the owner or `CLAUDE_CONFIG_DIR` gave it, which its command needs to be told.
    pub(crate) claude_given: Option<PathBuf>,
    pub(crate) gemini: PathBuf,
    pub(crate) opencode: PathBuf,
    /// The home folder of the user, where the folders of the other tools are.
    pub(crate) user: PathBuf,
    /// The folder of the data of the applications of the user, which only Windows has.
    pub(crate) app_data: Option<PathBuf>,
    /// The folder of the command, from which a relative folder of a variable is made absolute.
    pub(crate) cwd: PathBuf,
}

impl Folders {
    /// The folder of the settings of a tool: the one that its variable gives, else its first configuration folder.
    pub(crate) fn of(&self, row: &Platform) -> Option<PathBuf> {
        if let Some(dir) = given_folder(row, &self.cwd) {
            return Some(dir);
        }
        let base = match row.config_under {
            Under::Home => Some(&self.user),
            Under::AppData => self.app_data.as_ref(),
            Under::LocalAppData => None,
        };
        Some(base?.join(row.config_dirs.first()?))
    }
}
