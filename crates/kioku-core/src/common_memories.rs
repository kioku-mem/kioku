//! The memories that a common area brings to a drawer: the tasks under each area that is common to the drawer, in the
//! drawer of the area, whether they are closed or not, so that a memory that hangs from one of them can be found.

use crate::common_area::COMMON_PAIR;

/// The start of a query: `reached (area, id, drawer)` holds each area that is common to the drawer `:drawer` and lives
/// where the agent `:caller` may see, and every task under it that lives in the drawer of the area, the area itself
/// included. The query binds `:drawer` and `:caller`, and no other name starts with those.
pub(crate) fn reached() -> String {
    format!(
        "WITH RECURSIVE reached (area, id, drawer) AS ( \
         SELECT t.id, t.id, t.drawer FROM task AS t, drawer AS d WHERE d.id = :drawer AND {COMMON_PAIR} \
         AND (NOT EXISTS (SELECT 1 FROM agent_drawer WHERE agent = :caller) \
              OR t.drawer IN (SELECT drawer FROM agent_drawer WHERE agent = :caller)) \
         UNION SELECT r.area, c.id, r.drawer FROM task AS c JOIN reached AS r ON c.parent = r.id \
         WHERE c.drawer = r.drawer)"
    )
}
