//! What the brief tells besides the work and the commits: where the caller wrote last, what waits for the owner, the
//! owner's oks, the areas, the tasks with every part closed, the tasks that come from a memory that no longer counts and
//! the quiet tasks.

/// A task as a line of a section that says more than a row of work: who closed it, how long it was quiet, or why it
/// is there.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Pick {
    /// The id of the task.
    pub id: String,
    /// The id of its drawer.
    pub drawer: String,
    /// Its title, as written.
    pub title: String,
    /// The agent that closed it, when the section says so.
    pub who: Option<String>,
    /// What the section says of it, as written or as the program counted it.
    pub text: String,
}

/// An alive task where the caller wrote not long ago, as a line of the brief.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Last {
    /// The id of the task.
    pub id: String,
    /// The id of its drawer.
    pub drawer: String,
    /// Its title, as written.
    pub title: String,
    /// Its state: `open`, `active` or `parked`.
    pub state: String,
    /// The agent that holds it.
    pub holder: Option<String>,
    /// The UTC day the caller wrote in it last.
    pub day: String,
    /// The newest note that a person wrote on it.
    pub note: Option<String>,
}

/// The lines of one section and how many more the section had no room for.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Picks {
    /// The lines that fit.
    pub rows: Vec<Pick>,
    /// How many more there are.
    pub more: usize,
}

/// An area as a line of the brief.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AreaLine {
    /// Its short name.
    pub name: String,
    /// Its id.
    pub id: String,
    /// What lives under it and is held.
    pub active: i64,
    /// What lives under it, is open and waits for nothing.
    pub ready: i64,
    /// What lives under it, is alive and is neither held nor ready.
    pub waiting: i64,
}

/// An area of another drawer that is common to the drawer, with the memories that count under it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CommonLine {
    /// Its short name.
    pub name: String,
    /// Its id.
    pub id: String,
    /// The drawer it lives in.
    pub drawer: String,
    /// The current memories that hang from it, in its drawer, at any level.
    pub memories: i64,
}

/// What the brief says of the areas of a drawer.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Areas {
    /// The areas that fit, by short name.
    pub lines: Vec<AreaLine>,
    /// How many more areas there are.
    pub more: usize,
    /// How many alive tasks of the drawer hang from no area; only counted when the drawer has areas.
    pub loose: usize,
    /// How many alive tasks of the drawer hang from an area of another drawer.
    pub crossing: usize,
    /// Those areas, each as the drawer and the short name.
    pub crossing_names: Vec<String>,
    /// The areas of other drawers that are common to the drawer and have memories, by short name.
    pub common: Vec<CommonLine>,
    /// The drawer the brief is of, empty for the whole house.
    pub drawer: String,
}

impl Areas {
    /// Whether the brief has nothing to say of areas.
    #[must_use]
    pub fn is_blank(&self) -> bool {
        self.lines.is_empty() && self.crossing == 0 && self.common.is_empty()
    }
}

/// What a quiet section ends its header with.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Tail {
    /// Who writes is told whom to ask; the questions are to be written.
    Ask,
    /// Who does not write is only told how many.
    CountOnly,
    /// The questions could not be written.
    NotWritten,
}

/// The quiet tasks.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Quiet {
    /// How many tasks are quiet, the ones shown and the ones that are not.
    pub total: usize,
    /// The ones shown, the quietest first; the text is how many whole days.
    pub rows: Vec<Pick>,
    /// How the header ends.
    pub tail: Tail,
    /// Whether another session wrote the question for some of the ones that were to be shown.
    pub by_another: bool,
}

impl Default for Quiet {
    fn default() -> Self {
        Self {
            total: 0,
            rows: Vec::new(),
            tail: Tail::Ask,
            by_another: false,
        }
    }
}

/// The sections of the brief that come after the rows of work.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Extra {
    /// The alive tasks where the caller wrote last that the rows of work do not show, of any drawer.
    pub last: Vec<Last>,
    /// Whether the task the caller wrote in last is one of those, so that they are told before the rows of work.
    pub last_first: bool,
    /// The tasks that wait for the owner.
    pub waiting: Picks,
    /// The tasks the owner said yes to in the last day; the text is the first line of the phrase.
    pub oks: Picks,
    /// The areas of the drawer.
    pub areas: Areas,
    /// The tasks whose parts are all closed.
    pub mothers: Picks,
    /// The tasks that come from a memory that no longer counts; the text says why.
    pub stale: Picks,
    /// The quiet tasks.
    pub quiet: Quiet,
}
