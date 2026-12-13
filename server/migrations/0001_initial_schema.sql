-- LRCGallery Initial Schema (SQLite WAL + FTS5)

CREATE TABLE IF NOT EXISTS cameras (
    id    INTEGER PRIMARY KEY,
    make  TEXT NOT NULL,
    model TEXT NOT NULL,
    UNIQUE(make, model)
);

CREATE TABLE IF NOT EXISTS lenses (
    id   INTEGER PRIMARY KEY,
    name TEXT NOT NULL UNIQUE
);

CREATE TABLE IF NOT EXISTS folders (
    id          INTEGER PRIMARY KEY,
    path        TEXT NOT NULL UNIQUE,
    name        TEXT NOT NULL,
    year        INTEGER,
    cover_id    INTEGER,
    photo_count INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS collections (
    id        INTEGER PRIMARY KEY,
    lrc_id    TEXT NOT NULL UNIQUE,
    name      TEXT NOT NULL,
    parent_id INTEGER REFERENCES collections(id),
    is_smart  INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS keywords (
    id        INTEGER PRIMARY KEY,
    name      TEXT NOT NULL,
    full_path TEXT NOT NULL UNIQUE
);

CREATE TABLE IF NOT EXISTS photos (
    id                INTEGER PRIMARY KEY,
    lrc_uuid          TEXT NOT NULL UNIQUE,
    content_rev       INTEGER NOT NULL DEFAULT 1,
    meta_rev          INTEGER NOT NULL DEFAULT 1,
    develop_hash      TEXT,
    meta_hash         TEXT,
    is_deleted        INTEGER NOT NULL DEFAULT 0,

    -- Temporal & Geometry
    captured_at       INTEGER NOT NULL,
    captured_year     INTEGER NOT NULL,
    captured_ym       INTEGER NOT NULL,
    width             INTEGER NOT NULL,
    height            INTEGER NOT NULL,
    aspect_ratio      REAL NOT NULL,
    thumbhash         TEXT NOT NULL,
    dominant_hex      TEXT NOT NULL,

    -- Bi-Directional Curation
    rating            INTEGER NOT NULL DEFAULT 0 CHECK (rating BETWEEN 0 AND 5),
    rating_updated_at INTEGER NOT NULL DEFAULT 0,
    pick_flag         INTEGER NOT NULL DEFAULT 0 CHECK (pick_flag IN (-1, 0, 1)),
    color_label       TEXT,
    family_fav_count  INTEGER NOT NULL DEFAULT 0,

    -- Dictionary-Encoded Facets
    folder_id         INTEGER REFERENCES folders(id),
    camera_id         INTEGER REFERENCES cameras(id),
    lens_id           INTEGER REFERENCES lenses(id),

    -- Exposure & Location
    focal_length_mm   REAL,
    aperture          REAL,
    shutter_speed     TEXT,
    shutter_sec       REAL,
    iso               INTEGER,
    gps_lat           REAL,
    gps_lon           REAL,
    location_city     TEXT,
    location_country  TEXT,

    -- Display & Storage
    filename          TEXT NOT NULL,
    title             TEXT,
    caption           TEXT,
    full_long_edge    INTEGER NOT NULL,
    file_size_full    INTEGER NOT NULL DEFAULT 0,
    created_at        INTEGER NOT NULL,
    updated_at        INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS photo_collections (
    photo_id      INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
    collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    PRIMARY KEY (collection_id, photo_id)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS photo_keywords (
    photo_id   INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
    keyword_id INTEGER NOT NULL REFERENCES keywords(id) ON DELETE CASCADE,
    PRIMARY KEY (keyword_id, photo_id)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS users (
    id            INTEGER PRIMARY KEY,
    username      TEXT NOT NULL UNIQUE,
    display_name  TEXT NOT NULL,
    role          TEXT NOT NULL CHECK (role IN ('owner', 'family', 'tv')),
    password_hash TEXT NOT NULL,
    created_at    INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS user_favorites (
    user_id    INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    photo_id   INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (user_id, photo_id)
) WITHOUT ROWID;

CREATE TABLE IF NOT EXISTS device_tokens (
    id           INTEGER PRIMARY KEY,
    device_name  TEXT NOT NULL,
    user_id      INTEGER REFERENCES users(id) ON DELETE CASCADE,
    scope        TEXT NOT NULL CHECK (scope IN ('lrc_sync', 'client_tv', 'client_api')),
    token_hash   TEXT NOT NULL UNIQUE,
    pairing_code TEXT,
    expires_at   INTEGER,
    approved_at  INTEGER,
    last_used_at INTEGER,
    created_at   INTEGER NOT NULL
);

CREATE TABLE IF NOT EXISTS sync_outbox (
    seq_id       INTEGER PRIMARY KEY AUTOINCREMENT,
    lrc_uuid     TEXT NOT NULL,
    change_type  TEXT NOT NULL CHECK (change_type IN ('rating', 'pick_flag', 'color_label', 'family_favorite')),
    payload_json TEXT NOT NULL,
    created_at   INTEGER NOT NULL,
    acked_at     INTEGER
);

CREATE VIRTUAL TABLE IF NOT EXISTS photos_fts USING fts5(
    title, caption, filename, folder_name, keywords_text, location_text,
    content='', contentless_delete=1, prefix='2 3 4', tokenize='unicode61 remove_diacritics 2'
);

-- High-Selectivity Indexes for Keyset Pagination & Faceted Filtering
CREATE INDEX IF NOT EXISTS idx_photos_timeline       ON photos(is_deleted, captured_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS idx_photos_year           ON photos(is_deleted, captured_year DESC, captured_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS idx_photos_ym             ON photos(is_deleted, captured_ym DESC, captured_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS idx_photos_rating         ON photos(is_deleted, rating, captured_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS idx_photos_folder         ON photos(is_deleted, folder_id, captured_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS idx_photos_camera_lens    ON photos(is_deleted, camera_id, lens_id, captured_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS idx_photos_favs           ON photos(is_deleted, family_fav_count DESC, captured_at DESC, id DESC);
CREATE INDEX IF NOT EXISTS idx_photos_facets         ON photos(is_deleted, captured_year, folder_id, camera_id, lens_id, rating, color_label);
CREATE INDEX IF NOT EXISTS idx_photo_keywords_pid    ON photo_keywords(photo_id, keyword_id);
CREATE INDEX IF NOT EXISTS idx_photo_collections_pid ON photo_collections(photo_id, collection_id);
CREATE INDEX IF NOT EXISTS idx_outbox_pending        ON sync_outbox(acked_at, seq_id) WHERE acked_at IS NULL;
