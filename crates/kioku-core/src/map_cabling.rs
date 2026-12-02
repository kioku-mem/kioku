//! The step of a declaration that deals with cables: the retirements, then the new cables, once the things and the aliases of the
//! order are settled. Its mentions are written after the ones that `--thing` asks for, and the cleanup of the mentions that a
//! retired cable held is the very last thing the order does.

use crate::error::Result;
use crate::map_cable::{MemoryText, WiredCable, Written};
use crate::map_declare::WireRequest;
use crate::map_resolve::Resolver;
use crate::map_retire::{Retired, RetiredCable};

/// What the cables of an order did.
pub(crate) struct Cabling {
    /// The cables retired, by union in the order they were written.
    pub(crate) retired: Retired,
    /// The cables said, and the things on their sides.
    pub(crate) written: Written,
}

/// What the cables of an order left to report once their mentions are done.
pub(crate) struct Cabled {
    /// The cables retired.
    pub(crate) retired: Vec<RetiredCable>,
    /// The cables said.
    pub(crate) cables: Vec<WiredCable>,
    /// The things whose mention was retired because only a retired cable held it.
    pub(crate) mentions_retired: Vec<String>,
}

impl Resolver<'_> {
    /// Retires and then says the cables of the order. The sides are looked for like the sides of a thing named by hand, so this
    /// goes after the things and the aliases of the order are settled.
    pub(crate) fn cabling(&self, request: &WireRequest<'_>) -> Result<Cabling> {
        let retired = self.retire(request.memory, request.retires)?;
        let written = if request.cables.is_empty() {
            Written::none()
        } else {
            let memory = MemoryText::read(self.conn, request.memory)?;
            self.write_cables(&memory, request.cables)?
        };
        Ok(Cabling { retired, written })
    }

    /// Writes the mentions that the sides of the cables ask for and retires the ones that no live cable holds now. It goes after
    /// the mentions of the things named by hand, so that a thing said both ways is a mention said by hand.
    pub(crate) fn cabling_mentions(&self, memory: i64, cabling: Cabling) -> Result<Cabled> {
        for side in &cabling.written.sides {
            self.mention_by_cable(memory, *side)?;
        }
        let mentions_retired = self.retire_unheld_mentions(memory, &cabling.retired.sides)?;
        Ok(Cabled {
            retired: cabling.retired.cables,
            cables: cabling.written.cables,
            mentions_retired,
        })
    }
}
