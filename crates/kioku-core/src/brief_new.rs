//! The new house: whether nothing is in it yet, and the first interview that the brief carries while it is new. The
//! state is read from the database each time; nothing is stored for an interview done.

use crate::connection::Store;
use crate::error::Result;

/// The first line of the brief of a new house.
pub const NEW_HOUSE: &str = "new house | nothing is saved yet | the first interview follows";

/// The text of the first interview, for the agent, line by line; it comes after the opening.
const INTERVIEW: &str = concat!(
    "first interview | for the agent | the house is new: before other work, run this interview with the owner, in this order\n",
    "1. look, and open nothing:\n",
    "  - look only below the house folder, at most three levels deep\n",
    "  - read the names of folders; do not list or open files; a folder with a .git folder is a repository: say so and no more (no remote, history or branch)\n",
    "  - do not go into folders that start with a dot (except to test for .git), or into node_modules, target, vendor, dist, build or a virtual environment\n",
    "  - never open .env, secrets, .secrets, private or anything that looks like a key; never print or save a value\n",
    "  - if something is not clear from names, ask the owner; do not open a file to find out\n",
    "2. ask the owner one question at a time, in the language the owner answers in:\n",
    "  - what is this house for? (one sentence)\n",
    "  - show the folders you found and ask which of them are projects of the owner; the owner corrects the list and does not write it\n",
    "  - is there anything personal to keep apart? (yes or no; the drawer personal is already there for it)\n",
    "3. show the owner one command for each project, ready to paste in a terminal of the owner that has no KIOKU_AGENT; you cannot run them:\n",
    "  kioku admin drawer add <id> --path <folder, relative to the house> --name \"<name>\"\n",
    "  the owner runs them from the house folder; the id is lowercase letters, digits, - and _; a repository inside the house needs its own command\n",
    "4. save the description of the house: kioku describe --drawer home \"<what the house is for>\"\n",
    "  once it is saved, this interview does not come back\n",
    "if the owner does not want the interview: propose a one-line description of the house, and save it as in 4 when the owner says yes\n",
);

/// Whether the house is new: no memory, task or jot in any state, no drawer besides `home`, `personal` and the internal
/// one, and `home` without a description.
const IS_NEW: &str = "SELECT NOT EXISTS (SELECT 1 FROM memory) \
    AND NOT EXISTS (SELECT 1 FROM task) \
    AND NOT EXISTS (SELECT 1 FROM jot) \
    AND NOT EXISTS (SELECT 1 FROM drawer WHERE id NOT IN ('home', 'personal', 'system')) \
    AND EXISTS (SELECT 1 FROM drawer WHERE id = 'home' AND description IS NULL)";

impl Store {
    /// Whether the house is new, read from the database and from no other file.
    ///
    /// # Errors
    /// Returns an error when the database cannot be read.
    pub fn is_new_house(&self) -> Result<bool> {
        Ok(self.conn.query_row(IS_NEW, [], |row| row.get(0))?)
    }
}

/// The brief of a new house: the line that says so, the brief as it is, and the interview after it.
#[must_use]
pub fn with_interview(brief: &str) -> String {
    format!("{NEW_HOUSE}\n{brief}{INTERVIEW}")
}
