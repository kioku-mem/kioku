-- Schema version 23: allow updating `agent.personal` while keeping `name`, `kind`, and `created_at`
-- immutable, and enforce at the database level that a worker can never have `personal = 1` and the
-- owner always has `personal = 1`.

DROP TRIGGER agent_keep;

CREATE TRIGGER agent_keep BEFORE UPDATE OF name, kind, created_at ON agent
BEGIN
    SELECT RAISE(ABORT, 'an agent cannot be changed');
END;

CREATE TRIGGER agent_worker_not_personal_update BEFORE UPDATE OF personal ON agent
WHEN OLD.kind = 'worker' AND NEW.personal = 1
BEGIN
    SELECT RAISE(ABORT, 'a worker cannot be allowed in the personal drawer');
END;

CREATE TRIGGER agent_owner_always_personal BEFORE UPDATE OF personal ON agent
WHEN OLD.kind = 'owner' AND NEW.personal = 0
BEGIN
    SELECT RAISE(ABORT, 'the owner is always allowed in the personal drawer');
END;
