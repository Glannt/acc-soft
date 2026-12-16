-- 0017 — bound the clock reset and keep blocks across sign-out (CR-020, LIC-007).
--
-- `max_issued_at` is the newest ticket issuedAt ever accepted; a server time
-- can never reset the watermark below it, and older tickets are refused.
-- `license_blocked` holds account ids the Worker blocked; sign-out keeps them,
-- only a successful login or refresh for that account removes the row.
ALTER TABLE license_clock ADD COLUMN max_issued_at TEXT;

CREATE TABLE license_blocked (
    account_id TEXT PRIMARY KEY,
    at         TEXT NOT NULL
) STRICT;
