//! A house with a small map written to it by hand, and the cases of the rules of the database.
#![allow(dead_code, reason = "each test file uses its own part of the helper")]

use crate::house::Temp;
use kioku_core::{AgentKind, Store};
use rusqlite::Connection;
use std::error::Error;
use std::sync::OnceLock;

pub type TestResult = Result<(), Box<dyn Error>>;

const HOUSE: &str = include_str!("../fixtures/map_house.sql");
const CASES: &str = include_str!("../fixtures/map_cases.sql");
const MORE_CASES: &str = include_str!("../fixtures/map_more_cases.sql");

/// The file of the database of the house of the cases, made once and copied for each case.
static TEMPLATE: OnceLock<Vec<u8>> = OnceLock::new();

fn build() -> Result<Vec<u8>, Box<dyn Error>> {
    let temp = Temp::new()?;
    let mut store = Store::create(temp.path(), "pat")?;
    store.add_agent("ana", AgentKind::Agent, false, &[])?;
    store.add_agent("kai", AgentKind::Agent, true, &[])?;
    store.add_agent("wil", AgentKind::Worker, false, &[])?;
    store.add_drawer("work", "work", None)?;
    store.add_drawer("other", "other", None)?;
    store.add_agent("tia", AgentKind::Agent, false, &["work".to_owned()])?;
    drop(store);
    let conn = temp.raw()?;
    conn.execute_batch(HOUSE)?;
    conn.close().map_err(|(_, error)| error)?;
    Ok(std::fs::read(temp.database())?)
}

/// A new house with the rows of `map_house.sql`, and a connection that skips every rule of the program.
pub fn world() -> Result<(Temp, Connection), Box<dyn Error>> {
    if TEMPLATE.get().is_none() {
        let bytes = build()?;
        TEMPLATE.get_or_init(|| bytes);
    }
    let bytes = TEMPLATE.get().ok_or("the template house is missing")?;
    let temp = Temp::new()?;
    std::fs::create_dir_all(temp.path().join(".kioku"))?;
    std::fs::write(temp.database(), bytes)?;
    let conn = temp.raw()?;
    Ok((temp, conn))
}

/// One case of the rules: the statements, and whether the database accepts them or refuses one with a text.
pub struct Case {
    pub id: &'static str,
    pub accepted: bool,
    pub needle: &'static str,
    pub what: &'static str,
    pub sql: &'static str,
}

fn parse(text: &'static str) -> Vec<Case> {
    text.split("\n-- CASE ")
        .skip(1)
        .filter_map(|chunk| {
            let (head, sql) = chunk.split_once('\n').unwrap_or((chunk, ""));
            let mut parts = head.splitn(4, " | ");
            Some(Case {
                id: parts.next()?,
                accepted: parts.next()? == "ok",
                needle: parts.next()?.trim(),
                what: parts.next()?,
                sql: sql.trim(),
            })
        })
        .collect()
}

/// Every case of `map_cases.sql`, in the order of the file.
pub fn cases() -> Vec<Case> {
    parse(CASES)
}

/// The case with this id, from `map_cases.sql` or from `map_more_cases.sql`.
pub fn case(id: &str) -> Result<Case, Box<dyn Error>> {
    parse(CASES)
        .into_iter()
        .chain(parse(MORE_CASES))
        .find(|case| case.id == id)
        .ok_or_else(|| format!("there is no case {id}").into())
}

impl Case {
    /// What is wrong with the answer of the database to the statements of the case, or nothing if it is the expected one.
    pub fn complaint(&self, answer: &rusqlite::Result<()>) -> Option<String> {
        match (self.accepted, answer) {
            (true, Ok(())) => None,
            (true, Err(error)) => Some(format!("{}: refused: {error}", self.id)),
            (false, Ok(())) => Some(format!("{}: accepted ({})", self.id, self.what)),
            (false, Err(error)) if error.to_string().contains(self.needle) => None,
            (false, Err(error)) => Some(format!(
                "{}: refused for another reason: wanted `{}`, got `{error}`",
                self.id, self.needle
            )),
        }
    }

    /// Runs the statements in a new house and says what is wrong with the answer, if anything.
    pub fn check(&self) -> Result<Option<String>, Box<dyn Error>> {
        let (_temp, conn) = world()?;
        Ok(self.complaint(&conn.execute_batch(self.sql)))
    }
}

/// Runs the cases whose id starts with `prefix` and fails with every complaint at once.
pub fn run_group(prefix: &str, count: usize) -> TestResult {
    let group: Vec<Case> = cases()
        .into_iter()
        .filter(|case| case.id.starts_with(prefix))
        .collect();
    assert_eq!(group.len(), count, "the cases {prefix}");
    let mut complaints = Vec::new();
    for case in &group {
        complaints.extend(case.check()?);
    }
    assert!(complaints.is_empty(), "{}", complaints.join("\n"));
    Ok(())
}
