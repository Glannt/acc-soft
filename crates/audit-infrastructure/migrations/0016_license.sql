-- 0016 — license ticket and clock watermark (CR-020, LIC-004).
--
-- One ticket in use per machine. Timestamps are RFC 3339 UTC with `Z`
-- (the ticket's own clock, not the Vietnam-time audit columns).
-- `license_clock.max_seen` only ever grows; sign-out does not clear it.
CREATE TABLE license_ticket (
    id          INTEGER PRIMARY KEY CHECK (id = 1),
    ticket      TEXT NOT NULL,
    account_id  TEXT NOT NULL,
    received_at TEXT NOT NULL,
    source      TEXT NOT NULL CHECK (source IN ('LOGIN', 'REFRESH', 'INBOX')),
    blocked     INTEGER NOT NULL DEFAULT 0 CHECK (blocked IN (0, 1))
) STRICT;

CREATE TABLE license_clock (
    id       INTEGER PRIMARY KEY CHECK (id = 1),
    max_seen TEXT NOT NULL
) STRICT;
