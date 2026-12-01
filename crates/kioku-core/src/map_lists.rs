//! The closed lists of the map: the kinds of a thing, the kinds of a cable and the states of a cable. Each list is written
//! here once, with what each value means and an invented example. The checks of the migration of the map list the same
//! values, and a test reads the checks of the database and compares them with these lists, in both directions.

/// One value of a closed list.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ListEntry {
    /// The word that is written and stored.
    pub value: &'static str,
    /// What it means, in a short phrase.
    pub meaning: &'static str,
    /// An invented example. For a kind of cable it says the cable as it is written: from, kind, to.
    pub example: &'static str,
}

const fn entry(value: &'static str, meaning: &'static str, example: &'static str) -> ListEntry {
    ListEntry {
        value,
        meaning,
        example,
    }
}

/// The kinds a thing can have, in the order of the check of the database. A thing may have none.
pub const THING_KINDS: [ListEntry; 13] = [
    entry("person", "someone of flesh and blood", "Maya Quinn"),
    entry(
        "agent",
        "an AI agent of the house, with its own name",
        "Scout",
    ),
    entry(
        "company",
        "a company, a brand, a supplier or an agency",
        "Northwind Traders",
    ),
    entry(
        "machine",
        "a device you can touch: a computer, a phone, and also a computer part (a graphics card, a disk, a flash drive)",
        "build server",
    ),
    entry(
        "program",
        "what is built and runs or is opened: a program, a system service, a code file of the repository (.py, .js, .sh, .sql), and also a web page or a screen, even a sketch",
        "invoice.py, Orders screen",
    ),
    entry(
        "data",
        "what is kept and read: a database, a table, a folder, a text or data file of the repository (.md, .json, .db)",
        "prices.db, HANDBOOK.md",
    ),
    entry(
        "paper",
        "a business document that goes back and forth with a client or a supplier",
        "delivery note",
    ),
    entry("flow", "a step or a process of the work", "order intake"),
    entry(
        "channel",
        "where people are talked to: a messaging app, e-mail, a phone, a social account",
        "support mailbox",
    ),
    entry(
        "site",
        "a real place, with its address or where one is; a website is not a site, it is a program",
        "front desk",
    ),
    entry(
        "rule",
        "a norm that is kept: of conduct (how the work is done), of the business or of design",
        "payment is taken at pickup",
    ),
    entry(
        "campaign",
        "what is sold or advertised: an offer, a pack, an ad, and also a service that is sold",
        "winter pack",
    ),
    entry(
        "publication",
        "what is published for others to see: a post, a story, a course, and also a PR",
        "story of the new shelf",
    ),
];

/// The kinds a cable can have, in the order of the check of the database. A cable is written from, kind, to, and the
/// example of each kind reads in that order.
pub const CABLE_KINDS: [ListEntry; 18] = [
    entry(
        "part_of",
        "the first is a piece of the second",
        "network chart part_of dashboard",
    ),
    entry(
        "lives_in",
        "the first is kept in the second",
        "invoice lives_in billing folder",
    ),
    entry(
        "runs_on",
        "the first works on the second, a machine",
        "Scout runs_on build server",
    ),
    entry(
        "uses",
        "the first makes use of the second",
        "dashboard uses Relay",
    ),
    entry(
        "produces",
        "the first makes the second",
        "count.py produces labels.db",
    ),
    entry(
        "leads_to",
        "after the first comes the second",
        "order intake leads_to estimate",
    ),
    entry(
        "marks",
        "the first signals the second",
        "receipt marks order intake",
    ),
    entry(
        "done_by",
        "it reads from a job to who does it, so the first is done by the second",
        "estimate done_by Maya Quinn",
    ),
    entry(
        "belongs_to",
        "the first is the second's",
        "laptop belongs_to Maya Quinn",
    ),
    entry(
        "replaces",
        "the first takes the place of the second: what is new, first",
        "Ledger replaces tally.sh",
    ),
    entry(
        "depends_on",
        "the first does not work without the second",
        "invoice depends_on estimate",
    ),
    entry(
        "notifies_via",
        "the first is sent to people through the second, a channel",
        "receipt notifies_via text messages",
    ),
    entry(
        "answers_via",
        "the first answers people through the second, a channel",
        "Scout answers_via text messages",
    ),
    entry(
        "notifies",
        "the first tells the second, a person or an agent",
        "alarm notifies Maya Quinn",
    ),
    entry(
        "links_to",
        "the first has a link that goes to the second",
        "map listing links_to Services page",
    ),
    entry(
        "located_in",
        "the first is at the second, a real place",
        "Maya Quinn located_in front desk",
    ),
    entry(
        "comes_from",
        "the first is taken out of the second",
        "service plan comes_from manual",
    ),
    entry(
        "works_with",
        "the first and the second work together, and it holds the other way round: it is declared once",
        "Northwind Traders works_with Contoso",
    ),
];

/// The states a cable can have, in the order of the check of the database: how much the link is worth.
pub const STATES: [ListEntry; 3] = [
    entry(
        "done",
        "the memory says it exists or that it happens today",
        "Scout runs_on build server, as the memory says it runs",
    ),
    entry(
        "decided",
        "the owner decided it, dictated it or agreed it, and the memory does not say it is done",
        "Ledger replaces tally.sh, as it was agreed and not yet done",
    ),
    entry(
        "trial",
        "it is being tried and can be undone",
        "alarm notifies_via text messages, as a test for a week",
    ),
];
