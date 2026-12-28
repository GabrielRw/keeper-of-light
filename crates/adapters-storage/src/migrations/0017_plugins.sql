-- Third-party plugins (ADR 0018). The packages themselves live as files in
-- the app's data folder; the library keeps what was installed, the author key
-- pinned at first install, the permissions the owner granted, and each
-- plugin's own key-value data (encrypted with the rest of the library).
--
-- Numbered 0017: Save Wisdom (PR #51) also adds a 0017; whichever merges
-- second is renumbered after the other.

CREATE TABLE plugins (
    id                  TEXT PRIMARY KEY,
    version             TEXT NOT NULL,
    author_key          TEXT NOT NULL,
    -- Permission strings separated by spaces, e.g. `storage ui.sidebar`.
    granted             TEXT NOT NULL,
    installed_at_ms     INTEGER NOT NULL,
    installed_at_offset INTEGER NOT NULL,
    updated_at_ms       INTEGER NOT NULL,
    updated_at_offset   INTEGER NOT NULL
) STRICT;

CREATE TABLE plugin_data (
    plugin_id TEXT NOT NULL REFERENCES plugins (id) ON DELETE CASCADE,
    key       TEXT NOT NULL,
    value     TEXT NOT NULL,
    PRIMARY KEY (plugin_id, key)
) STRICT, WITHOUT ROWID;
