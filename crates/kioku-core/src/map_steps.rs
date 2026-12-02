//! The steps of an order of `wire`, so that what an order does does not depend on the place of its options in the line:
//! first the things that come with a kind and are not named like an alias of the order, then the aliases (in passes, until
//! one gives none), then the other things. What an order does in one line is what the same statements would do in two
//! orders one after the other. The mention of each thing is written after the steps, and each thing once.

use crate::error::{Error, Result};
use crate::map_alias::Given;
use crate::map_cabling::Cabling;
use crate::map_declare::{Bare, WireRequest, WiredThing};
use crate::map_name::{AliasSpec, ThingRef, kind_list};
use crate::map_resolve::{How, Mode, Resolved, Resolver};
use crate::render::escape_line;

/// A thing of the order with the place where it was written.
pub(crate) type Placed<'a> = (usize, &'a ThingRef);

/// Splits the things of the order: the first are those with a kind whose name is not the name of an alias of the order; the
/// others (with no kind, and those named like an alias of the order) come after the aliases.
pub(crate) fn split<'a>(request: &'a WireRequest<'_>) -> (Vec<Placed<'a>>, Vec<Placed<'a>>) {
    request.things.iter().enumerate().partition(|(_, thing)| {
        thing.thing.kind.is_some()
            && !request
                .aliases
                .iter()
                .any(|spec| spec.plain == thing.thing.plain)
    })
}

/// The first refusal that an order met while it was resolved. The order goes on after a refusal, so that the things it would make
/// are known and the alike things can be said next to the refusal; only the first refusal is said.
#[derive(Default)]
pub(crate) struct Failures {
    first: Option<Error>,
}

impl Failures {
    /// The value of a result that was not refused; a refusal is kept when it is the first one, and any other error goes on.
    pub(crate) fn keep<T>(&mut self, result: Result<T>) -> Result<Option<T>> {
        match result {
            Ok(value) => Ok(Some(value)),
            Err(Error::Refused(text)) => {
                if self.first.is_none() {
                    self.first = Some(Error::Refused(text));
                }
                Ok(None)
            }
            Err(other) => Err(other),
        }
    }

    /// Whether the order was refused.
    pub(crate) fn any(&self) -> bool {
        self.first.is_some()
    }

    /// The first refusal, if there was one.
    pub(crate) fn first(self) -> Option<Error> {
        self.first
    }
}

/// The things that these names stand for, in the order they are given, each with the place where it was written. A name that is
/// refused is left out and its refusal is kept.
pub(crate) fn settle(
    resolver: &Resolver<'_>,
    (here, bare): (bool, Bare),
    things: &[Placed<'_>],
    failures: &mut Failures,
) -> Result<Vec<(usize, Resolved)>> {
    let mut settled = Vec::new();
    for (index, thing) in things {
        if let Some(found) = failures.keep(resolver.settle(thing, here, bare))? {
            settled.push((*index, found));
        }
    }
    Ok(settled)
}

/// What an order resolved before it decides what to do: the things, the aliases, the cables, and the first refusal.
pub(crate) struct Resolution {
    /// The things that the names stood for, each with the place where it was written.
    pub(crate) settled: Vec<(usize, Resolved)>,
    /// The aliases that were given.
    pub(crate) aliases: Vec<Given>,
    /// The cables, when the order was not refused before them.
    pub(crate) cabling: Option<Cabling>,
    /// The first refusal.
    pub(crate) failures: Failures,
}

/// Resolves the whole order in its three steps and the cables, writing inside the transaction and going on after a refusal.
pub(crate) fn resolve(
    resolver: &Resolver<'_>,
    request: &WireRequest<'_>,
    bare: Bare,
) -> Result<Resolution> {
    let mut failures = Failures::default();
    let (first, last) = split(request);
    let mut settled = settle(resolver, (request.here, bare), &first, &mut failures)?;
    let aliases = give_aliases(resolver, request, &mut failures)?;
    settled.extend(settle(
        resolver,
        (request.here, bare),
        &last,
        &mut failures,
    )?);
    let cabling = if failures.any() {
        None
    } else {
        failures.keep(resolver.cabling(request))?
    };
    Ok(Resolution {
        settled,
        aliases,
        cabling,
        failures,
    })
}

/// How far each alias of the order has got: given, refused, or still to do.
struct Progress {
    /// The alias given at each place of the order.
    given: Vec<Option<Given>>,
    /// Whether the alias at each place was refused.
    refused: Vec<bool>,
}

impl Progress {
    fn new(count: usize) -> Self {
        Self {
            given: vec![None; count],
            refused: vec![false; count],
        }
    }

    /// Whether the alias at `index` is over: given or refused.
    fn over(&self, index: usize) -> bool {
        self.given.get(index).is_some_and(Option::is_some)
            || self.refused.get(index).copied().unwrap_or(false)
    }
}

/// Whether the alias at `index` names a thing by the name that another alias of the order, not over yet, is going to give.
fn waits(index: usize, all: &[AliasSpec], progress: &Progress) -> bool {
    let plain = all.get(index).map(|spec| spec.target.thing.plain.as_str());
    all.iter()
        .enumerate()
        .any(|(at, other)| at != index && !progress.over(at) && Some(other.plain.as_str()) == plain)
}

/// Gives the aliases in passes: one whose thing is not found yet waits when the name of that thing is an alias of the order that
/// is not over; the others are refused as always. An alias that is refused does not stop the rest: the first refusal is kept in
/// `failures` and the aliases that are good are given, so the answer does not depend on the place of each alias in the order. The
/// aliases come back in the order they were written.
pub(crate) fn give_aliases(
    resolver: &Resolver<'_>,
    request: &WireRequest<'_>,
    failures: &mut Failures,
) -> Result<Vec<Given>> {
    let mut progress = Progress::new(request.aliases.len());
    loop {
        let mut moved = false;
        for (index, spec) in request.aliases.iter().enumerate() {
            if progress.over(index) {
                continue;
            }
            let wait = waits(index, request.aliases, &progress);
            match failures.keep(resolver.give_alias(request.memory, spec, wait))? {
                Some(Some(done)) => {
                    if let Some(slot) = progress.given.get_mut(index) {
                        *slot = Some(done);
                    }
                    moved = true;
                }
                Some(None) => {}
                None => {
                    if let Some(slot) = progress.refused.get_mut(index) {
                        *slot = true;
                    }
                    moved = true;
                }
            }
        }
        if !moved {
            break;
        }
    }
    let left: Vec<String> = request
        .aliases
        .iter()
        .enumerate()
        .filter(|(index, _)| !progress.over(*index))
        .map(|(_, spec)| format!("'{}'", escape_line(&spec.alias)))
        .collect();
    if !left.is_empty() {
        failures.keep::<()>(Err(Error::Refused(format!(
            "the aliases {} name each other and no thing that exists: say a thing that exists for one of them",
            left.join(", ")
        ))))?;
    }
    Ok(progress.given.into_iter().flatten().collect())
}

/// What the order did to a thing, from the least to the most.
fn rank(how: How) -> u8 {
    match how {
        How::Used => 0,
        How::Adopted => 1,
        How::New => 2,
    }
}

/// Each thing once, in the place where it was first written, with the strongest of what the order did to it (`new` over
/// `adopted`, and `adopted` over `used`), the kind that it has when the order ends and the alias by which it was found only
/// when the order did not make it or give it a kind.
pub(crate) fn one_each(
    resolver: &Resolver<'_>,
    mut settled: Vec<(usize, Resolved)>,
) -> Result<Vec<(i64, WiredThing)>> {
    settled.sort_by_key(|(index, _)| *index);
    let mut named: Vec<(i64, WiredThing)> = Vec::new();
    for (_, found) in settled {
        if let Some((_, thing)) = named.iter_mut().find(|(id, _)| *id == found.id) {
            if rank(found.how) > rank(thing.how) {
                thing.how = found.how;
            }
            continue;
        }
        named.push((
            found.id,
            WiredThing {
                name: found.name,
                kind: found.kind,
                drawer: found.drawer,
                how: found.how,
                via: found.via,
            },
        ));
    }
    for (id, thing) in &mut named {
        if thing.how != How::Used {
            thing.via = None;
        }
        thing.kind = resolver.kind_now(*id)?;
    }
    Ok(named)
}

impl Resolver<'_> {
    /// The thing a name stands for, made when it does not exist.
    pub(crate) fn settle(&self, thing: &ThingRef, here: bool, bare: Bare) -> Result<Resolved> {
        if let Some(found) = self.search(thing, Mode::Declare { here })? {
            return Ok(found);
        }
        if thing.thing.kind.is_some() || bare == Bare::Makes {
            return self.create(&thing.thing, here);
        }
        Err(Error::Refused(format!(
            "'{}' needs a kind: it is not a thing yet, so say it as <name>:<kind> (the kinds are: {})",
            escape_line(&thing.thing.name),
            kind_list()
        )))
    }

    /// The kind that a thing has now.
    fn kind_now(&self, thing: i64) -> Result<Option<String>> {
        Ok(self
            .conn
            .query_row("SELECT kind FROM thing WHERE id = ?1", [thing], |row| {
                row.get(0)
            })?)
    }
}
