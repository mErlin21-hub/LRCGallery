# LRCGallery — Technical Architecture & Phased Build Plan

## 1. Executive Summary & Scope

**LRCGallery** is a lean, high-performance, self-hosted Lightroom Classic companion platform built for **200,000+ photos** running on a **Synology DS918+** (Intel Celeron J3455, 8 GB RAM, DSM Container Manager). It delivers an effortless, fast browsing, filtering, presentation, export, and bi-directional rating experience across mobile phones, iPads, Macs, PCs, and **Apple TV 4K (`tvOS`)**—with an OpenAPI 3.1 contract ready for future native **Android TV** clients as well.

### Core Components
1. **Core Server & API (`server/`):** Single-binary **Rust** service (`axum` + `rusqlite` WAL/FTS5 + SIMD image pipeline + `utoipa` OpenAPI 3.1 + SSE + streaming ZIP + read-only WebDAV `/webdav/` + static asset server). Runs as a **single container** on the DS918+ at **~25–50 MB idle RAM**.
2. **Lightroom Classic Plugin (`plugin/LRCGallery.lrdevplugin/`):** Native **Lua** Publish Service plugin with Lightroom-selectable export resolution, two-channel sync (pixel uploads vs. fast metadata-only batches), newest-first chunked backfill, and bi-directional rating/favorite pulling.
3. **Responsive Web PWA (`web/`):** **React 19 + TypeScript + Vite + Tailwind CSS v4** installable PWA, compiled to static assets and served directly by the Rust container (zero Node.js SSR runtime footprint).
4. **Native Apple TV App (`tvos/LRCGalleryTV/`):** Native **SwiftUI (`tvOS 18.0+`)** 4K client featuring Hero & horizontal shelves, Events, Photos grid, Collections & Siri Voice Search, progressive `3840px` JPEG slideshow (Crossfade / Ken Burns), filter-wide Shuffle (`?sort=random`), and safe Favorite-only curation.

### Architectural Guarantees & Current Scope
* **Single Source of Truth:** Adobe Lightroom Classic on the Windows PC remains the authoritative Develop editor and master catalog. The NAS holds fast web/TV renditions, indexed metadata, and a transactional curation outbox (`sync_outbox`).
* **Zero Cloud Dependencies:** Runs strictly on LAN / Tailscale / Synology Reverse Proxy.
* **API-First Future-Proofing:** All client operations run over `/api/v1` documented via a compile-time generated **OpenAPI 3.1** schema (`/api/v1/openapi.json`), enabling direct code generation for TypeScript (Web), Swift (Apple TV), and Kotlin (Android TV).
* **Explicitly Out of Scope for v1:** Direct NAS RAW-archive filesystem scanning/culling and Canon EOS R5 FTP inbox import automation.

---

## 2. System Architecture

```mermaid
flowchart LR
    subgraph WIN["Windows PC — Adobe Lightroom Classic"]
        LRC["Catalog (200k+ photos & Virtual Copies)"]
        PLG["Component 2: LRCGallery.lrdevplugin\n• Pixel Publish (new / re-edited)\n• Fast Metadata Batch Sync\n• Bi-Directional Outbox Puller"]
        LRC <--> PLG
    end

    subgraph NAS["Synology DS918+ — Single Docker Container (~25–50 MB RAM idle)"]
        API["Component 1: lrcgallery-server (Rust)\n• Axum HTTP + Static PWA + /media/ Cache\n• OpenAPI 3.1 (utoipa) + SSE + Streaming ZIP\n• Bounded SIMD Image Pipeline (zune-jpeg + fast_image_resize)"]
        DB[("SQLite WAL + FTS5\n(~230 MB for 200k photos)")]
        MEDIA[("Sharded Media Store\nthumb / view / full")]

        API <--> DB
        API --> MEDIA
    end

    subgraph CLIENTS["Client Applications (Shared /api/v1 & /webdav/ Contracts)"]
        WEB["Component 3: Responsive Web PWA\n(iPhone, iPad, Mac, PC)"]
        TV["Component 4: Native Apple TV App\n(SwiftUI tvOS 4K) & WebDAV / Finder"]
    end

    PLG -- "HTTPS + Sync Bearer Token" --> API
    WEB <--> API
    TV <-- "4K REST / WebDAV + PIN Pair" --> API
```

---

## 3. Component 1 — Rust Core Server, Database & Rendition Engine (`server/`)

### 3.1 Crate Stack & Rationale

| Layer | Rust Crate(s) | Why It Fits 200k+ Photos on DS918+ |
| :--- | :--- | :--- |
| **HTTP, SSE & Static Files** | `axum`, `tokio`, `tower-http` | Sub-millisecond routing, zero GC pauses, zero-copy static serving (`ServeDir`) for both compiled Web PWA assets and `/media/` with immutable cache headers. |
| **OpenAPI 3.1 Contract** | `utoipa`, `utoipa-axum` | Derives `/api/v1/openapi.json` directly from Rust handler and DTO types at compile time; zero schema drift across Web, Apple TV, and Android TV clients. |
| **Database Engine** | `rusqlite` (bundled SQLite + FTS5), `r2d2` | Read connection pool against OS page cache (~1–4 ms queries across 200k rows) paired with a **single serialized write actor** (`tokio::sync::mpsc`) to eliminate `SQLITE_BUSY` completely. |
| **SIMD Image Pipeline** | `zune-jpeg`, `fast_image_resize`, `webp`, `thumbhash`, `img-parts` | Pure-Rust + `libwebp` pipeline with runtime SIMD (`SSE4.2` on Celeron J3455, `AVX2` on modern x86). Zero ImageMagick/Python overhead, predictable bounded memory. |
| **Streaming Export** | `async_zip` | Streams multi-photo and album ZIP archives directly from `/data/media/full/` over HTTP chunked transfer with **zero temporary disk files**. |
| **Auth & Serialization** | `argon2`, `jsonwebtoken`, `serde`, `serde_json` | Argon2id password hashing, JWT/cookie sessions, device PIN tokens, and strict LrC sync token verification. |

### 3.2 Lightroom-Selectable Resolution & Zero-Reencode Rendition Pipeline

Export resolution, JPEG quality, and Color Space (**sRGB** or **Display P3**) are **selectable directly in the Lightroom Classic Publish Service export settings** (presets: `2048 px`, `2560 px`, `3840 px (4K)`, or `Original`).

When LrC uploads a rendered master JPEG:

1. **Zero-Reencode `full` Pass-Through:** The uploaded master JPEG is atomically written verbatim to `/data/media/full/...` (zero generational JPEG quality loss, preserves Adobe color grading, ICC profile, and full EXIF/IPTC).
2. **Bounded SIMD Worker Pool (`INGEST_WORKERS=2`):** A semaphore caps concurrent image decoding/resizing to 2 workers so the Celeron J3455 keeps 2 cores responsive for UI queries and Synology DSM, holding peak RAM under **~250 MB**.
3. **Single-Decode Processing:**
   * `img-parts` extracts the embedded ICC profile (if Display P3 or custom profile).
   * `zune-jpeg` decodes the JPEG once into an RGB buffer via SIMD.
   * `fast_image_resize` (Lanczos3 SIMD) produces:
     * **`view`:** `min(2048px, uploaded_long_edge)` → WebP Q82 (ICC profile preserved).
     * **`thumb`:** `480px` long edge → WebP Q78 (metadata stripped for ~30 KB grid payloads).
     * **`placeholder`:** `100px` sample → `thumbhash` (~25-byte base64 string) + `dominant_hex` color.

#### Storage Math for 200,000 Photos

| Tier | Long Edge | Format & Quality | Avg Size / Photo | 200k Total (4K Preset) | 200k Total (2560px Preset) | 200k Total (2048px Preset) |
| :--- | :---: | :--- | :---: | :---: | :---: | :---: |
| **`thumb`** | 480 px | WebP Q78 (stripped) | ~30 KB | ~6 GB | ~6 GB | ~6 GB |
| **`view`** | ≤ 2048 px | WebP Q82 (ICC kept) | ~220 KB | ~44 GB | ~44 GB | ~44 GB |
| **`full`** | Selectable in LrC | Verbatim LrC JPEG | 250–750 KB | ~150 GB (`3840px`) | ~70 GB (`2560px`) | ~45 GB (`2048px`) |
| **Total Media** | | | | **~200 GB** | **~120 GB** | **~95 GB** |

#### Sharded Directory Layout & Immutable Caching
To avoid large flat directories on Synology Btrfs, media files are two-level sharded by decimal/padded photo ID and content-addressed by `content_rev`:

```text
/data/media/{tier}/{shard_a}/{shard_b}/{photo_id}_r{content_rev}.{ext}
# Example: /data/media/thumb/00/42/4219_r3.webp
```

* Static responses under `/media/` are served with `Cache-Control: public, max-age=31536000, immutable`.
* Pixel re-edits from LrC increment `content_rev` (`r1` → `r2`), immediately busting browser/PWA caches without invalidation races; superseded `r{old}` files are pruned once the SQLite transaction commits.

### 3.3 SQLite WAL + FTS5 Schema (200k-Scale Design)

The full database (200,000 photo rows + normalized facet tables + indexes + FTS5 index) occupies **~230 MB** on disk and fits comfortably inside the DS918+ OS page cache.

```sql
-- Connection Pragmas (applied on every pooled connection / write actor):
-- PRAGMA journal_mode = WAL;
-- PRAGMA synchronous = NORMAL;
-- PRAGMA foreign_keys = ON;
-- PRAGMA cache_size = -131072;    -- 128 MB page cache
-- PRAGMA mmap_size = 536870912;   -- 512 MB mmap reads
-- PRAGMA temp_store = MEMORY;

CREATE TABLE cameras (
    id   INTEGER PRIMARY KEY,
    make TEXT NOT NULL,
    model TEXT NOT NULL,
    UNIQUE(make, model)
);

CREATE TABLE lenses (
    id    INTEGER PRIMARY KEY,
    name  TEXT NOT NULL UNIQUE
);

CREATE TABLE folders (
    id          INTEGER PRIMARY KEY,
    path        TEXT NOT NULL UNIQUE,   -- e.g. "2026/2026-08_Croatia"
    name        TEXT NOT NULL,          -- Display name: "2026-08 Croatia"
    year        INTEGER,
    cover_id    INTEGER,
    photo_count INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE collections (
    id         INTEGER PRIMARY KEY,
    lrc_id     TEXT NOT NULL UNIQUE,
    name       TEXT NOT NULL,
    parent_id  INTEGER REFERENCES collections(id),
    is_smart   INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE keywords (
    id        INTEGER PRIMARY KEY,
    name      TEXT NOT NULL,
    full_path TEXT NOT NULL UNIQUE       -- e.g. "Places|Europe|Croatia"
);

CREATE TABLE photos (
    id                INTEGER PRIMARY KEY,
    lrc_uuid          TEXT NOT NULL UNIQUE,  -- Stable LrC UUID (supports Virtual Copies & moves)
    content_rev       INTEGER NOT NULL DEFAULT 1,
    meta_rev          INTEGER NOT NULL DEFAULT 1,
    develop_hash      TEXT,                  -- Skip pixel upload when only metadata changed
    meta_hash         TEXT,                  -- Skip metadata sync when unchanged
    is_deleted        INTEGER NOT NULL DEFAULT 0,

    -- Temporal & Geometry
    captured_at       INTEGER NOT NULL,      -- Unix epoch ms (primary timeline key)
    captured_year     INTEGER NOT NULL,      -- YYYY
    captured_ym       INTEGER NOT NULL,      -- YYYYMM (timeline scrubber bucket)
    width             INTEGER NOT NULL,
    height            INTEGER NOT NULL,
    aspect_ratio      REAL NOT NULL,
    thumbhash         TEXT NOT NULL,         -- ~25-byte base64 placeholder
    dominant_hex      TEXT NOT NULL,         -- "#RRGGBB" ambient color for lightbox/TV

    -- Bi-Directional Curation
    rating            INTEGER NOT NULL DEFAULT 0 CHECK (rating BETWEEN 0 AND 5),
    rating_updated_at INTEGER NOT NULL DEFAULT 0,
    pick_flag         INTEGER NOT NULL DEFAULT 0 CHECK (pick_flag IN (-1, 0, 1)),
    color_label       TEXT,                  -- Red | Yellow | Green | Blue | Purple | NULL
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
    full_long_edge    INTEGER NOT NULL,      -- Actual LrC-exported long edge (e.g. 2048/2560/3840)
    file_size_full    INTEGER NOT NULL DEFAULT 0,
    created_at        INTEGER NOT NULL,
    updated_at        INTEGER NOT NULL
);

CREATE TABLE photo_collections (
    photo_id      INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
    collection_id INTEGER NOT NULL REFERENCES collections(id) ON DELETE CASCADE,
    PRIMARY KEY (collection_id, photo_id)
) WITHOUT ROWID;

CREATE TABLE photo_keywords (
    photo_id   INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
    keyword_id INTEGER NOT NULL REFERENCES keywords(id) ON DELETE CASCADE,
    PRIMARY KEY (keyword_id, photo_id)
) WITHOUT ROWID;

CREATE TABLE users (
    id            INTEGER PRIMARY KEY,
    username      TEXT NOT NULL UNIQUE,
    display_name  TEXT NOT NULL,
    role          TEXT NOT NULL CHECK (role IN ('owner', 'family', 'tv')),
    password_hash TEXT NOT NULL,
    created_at    INTEGER NOT NULL
);

CREATE TABLE user_favorites (
    user_id    INTEGER NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    photo_id   INTEGER NOT NULL REFERENCES photos(id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL,
    PRIMARY KEY (user_id, photo_id)
) WITHOUT ROWID;

CREATE TABLE device_tokens (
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

-- Transactional Outbox: Web/iPad/TV mutations queued for LrC Plugin
CREATE TABLE sync_outbox (
    seq_id        INTEGER PRIMARY KEY AUTOINCREMENT,
    lrc_uuid      TEXT NOT NULL,
    change_type   TEXT NOT NULL CHECK (change_type IN ('rating', 'pick_flag', 'color_label', 'family_favorite')),
    payload_json  TEXT NOT NULL,
    created_at    INTEGER NOT NULL,
    acked_at      INTEGER
);

-- Full-Text Search
CREATE VIRTUAL TABLE photos_fts USING fts5(
    title, caption, filename, folder_name, keywords_text, location_text,
    content='', tokenize='unicode61 remove_diacritics 2'
);

-- High-Selectivity Indexes for Keyset Pagination & Faceted Filtering
CREATE INDEX idx_photos_timeline    ON photos(is_deleted, captured_at DESC, id DESC);
CREATE INDEX idx_photos_ym          ON photos(is_deleted, captured_ym DESC, captured_at DESC, id DESC);
CREATE INDEX idx_photos_rating      ON photos(is_deleted, rating, captured_at DESC, id DESC);
CREATE INDEX idx_photos_folder      ON photos(is_deleted, folder_id, captured_at DESC, id DESC);
CREATE INDEX idx_photos_camera_lens ON photos(is_deleted, camera_id, lens_id, captured_at DESC, id DESC);
CREATE INDEX idx_photos_favs        ON photos(is_deleted, family_fav_count DESC, captured_at DESC, id DESC);
CREATE INDEX idx_outbox_pending     ON sync_outbox(acked_at, seq_id) WHERE acked_at IS NULL;
```

**Pagination Rule:** All list queries strictly use **keyset cursors** `(captured_at, id) < (cursor_ts, cursor_id)`—never `OFFSET`, guaranteeing constant <10 ms latency at page 1 or page 2,000.

### 3.4 REST & SSE API Contract (`/api/v1`)

#### A. Lightroom Sync Endpoints (Scope: `lrc_sync` Bearer Token)
* `GET /api/v1/ingest/health` — Plugin connection test & server capabilities/version check.
* `POST /api/v1/ingest/check` — Manifest check for up to 1,000 `{lrc_uuid, develop_hash, meta_hash}` tuples; returns `{need_upload: [...], need_metadata: [...], up_to_date: [...]}`.
* `PUT` / `POST /api/v1/ingest/photos/{lrc_uuid}` — Multipart upload (`metadata` JSON part + `image` JPEG part); saves `full` verbatim, runs SIMD `view`/`thumb`/`thumbhash` pipeline, upserts DB & FTS5, emits SSE event. *(Accepts `POST` in addition to `PUT` because Lightroom's `LrHttp.postMultipart` only issues `POST`.)*
* `PATCH` / `POST /api/v1/ingest/metadata/batch` — Up to 500 JSON metadata records per call (folder moves, ratings, flags, labels, keywords, collections, titles/captions) with **zero pixel re-render**. *(Accepts `POST` in addition to `PATCH` because Lightroom's `LrHttp.post` only issues `POST`.)*
* `POST /api/v1/ingest/deletions` — Soft-deletes `{lrc_uuids: [...]}` and queues background media cleanup.
* `GET /api/v1/sync/outbox?after_seq=N&limit=500` — Fetches unacknowledged Web/iPad/TV curation changes.
* `POST /api/v1/sync/outbox/ack` — Marks `{seq_ids: [...]}` applied by LrC.

#### B. Client Browsing, Filtering, Curation, WebDAV & Export Endpoints (Web PWA & Apple TV)
* `GET /api/v1/timeline/buckets` — Returns `[{ym: 202608, count: 412}, ...]` matching active filters (~15 KB across 20 years) for the instant Timeline Scrubber.
* `GET /api/v1/photos` — Keyset-paginated grid (`cursor`, `limit`, `min_rating`, `max_rating`, `pick_flag`, `color_label`, `fav_only`, `year`, `ym`, `folder_id`, `collection_id`, `camera_id`, `lens_id`, `keyword_id`, `focal_min`, `focal_max`, `iso_min`, `iso_max`, `q`, `sort`). Supports `sort=random` for filter-wide random slideshow sampling (excluding Lightroom Rejected photos) alongside normal `captured_at DESC` keyset paging. Returns compact DTOs (`id`, `aspect_ratio`, `thumbhash`, `dominant_hex`, `rating`, `pick_flag`, `color_label`, `family_fav_count`, `captured_at`, `thumb_url`, `view_url`, `full_url`).
* `GET /api/v1/photos/{id}` — Full attributes payload (EXIF, camera/lens, folder, collections, hierarchical keywords, `full_url`, `full_long_edge`, file size, family favorite names).
* `GET /api/v1/facets` — Dynamic counts for Years, Folders, Collections, Cameras, Lenses, Ratings, Color Labels, and Top Keywords (in-memory LRU cached per filter signature, invalidated on write).
* `GET /api/v1/folders` & `GET /api/v1/collections` — Folder/Event and Collection trees with cover photo IDs & ThumbHashes.
* `PATCH /api/v1/photos/{id}/curation` — Role-aware curation:
  * **Owner:** updates `rating (0–5)`, `pick_flag`, `color_label` → writes `photos` + `sync_outbox` + broadcasts SSE.
  * **Family:** toggles `favorite` (`♥`) → writes `user_favorites` + updates `family_fav_count` + writes `sync_outbox` (`family_favorite`) + broadcasts SSE.
* `GET /api/v1/photos/{id}/download?size=full|view&strip_gps=false` — Single download with friendly filename (`YYYY-MM-DD_filename.jpg` / `.webp`).
* `POST /api/v1/exports/zip` — Streams ZIP archive for `{photo_ids: [...]}` or `{folder_id}` at `size=view|full` with zero temp disk usage.
* `GET /api/v1/events` — SSE stream emitting `photo_upserted`, `photo_deleted`, `curation_updated`, `sync_status`.
* `OPTIONS / PROPFIND / GET / HEAD /webdav/` *(plus root `OPTIONS /` and `PROPFIND /` discovery probes)* — Read-only RFC 4918 WebDAV Class 1 endpoint organizing non-deleted, non-rejected full-resolution JPEGs into virtual folders (`Events/<Year>/<Event>/`, `Favorites/`, `5 Stars/`, `4+ Stars/`, `Recent/`) with HTTP Basic Auth when user accounts exist.
* `POST /api/v1/auth/login`, `POST /api/v1/auth/logout`, `GET /api/v1/auth/me` — Session cookie / JWT auth.
* `POST /api/v1/auth/device/code`, `POST /api/v1/auth/device/poll`, & `POST /api/v1/auth/device/approve` — 6-digit PIN pairing for native Apple TV (`tvOS`) and future Android TV clients.
* `GET /api/v1/openapi.json` — Compile-time OpenAPI 3.1 schema.

---

## 4. Component 2 — Lightroom Classic Plugin (`plugin/LRCGallery.lrdevplugin/`)

Built in **Lua** using the official Adobe Lightroom Classic SDK, engineered specifically to stay stable and responsive on a **200,000-photo catalog**.

### 4.1 Publish Service Configuration UI (Dialog)
* **Connection:** NAS Server URL + LrC Sync Bearer Token + *"Test Connection"* button (calls `/api/v1/ingest/health`).
* **Export Settings (User-Selectable in LrC):**
  * **Long Edge Resolution Preset:** `2048 px (Web Fast)`, `2560 px (Retina / Balanced)`, `3840 px (4K TV & Crisp Export)`, `Original (Full Size)`, or custom pixel value.
  * **JPEG Quality:** Slider `60–100` (default `84`).
  * **Color Space:** `sRGB` (default) or `Display P3`.
  * **Metadata Stripping Option:** Keep full EXIF / optionally strip GPS on publish.
* **Sync Behavior:**
  * **Chunk Batch Size:** Default `50` photos per publish cycle (prevents LrC low-memory spikes).
  * **Order:** `Newest Capture Date First` (default, so recent shoots appear in minutes during 200k backfill).
  * **Idle Auto-Publish:** Toggle + idle delay (e.g., 120s after last catalog edit) + manual *"Pause Sync"* menu action.

### 4.2 Two-Channel Sync & Stability Safeguards

```text
┌─────────────────────────────────────────────────────────────────────────┐
│ LRCGallery.lrdevplugin (Windows Lightroom Classic)                      │
│                                                                         │
│  Channel 1: Pixel Publish Service (LrExportServiceProvider)             │
│   • Smart Publish Collection (e.g. Capture Date > 1900, Flag != Reject) │
│   • Computes develop_hash (Develop settings only) + meta_hash           │
│   • Only renders & PUTs pixels when photo is new or develop_hash changed│
│   • Handles removals via deletePhotosFromPublishedCollection            │
│                                                                         │
│  Channel 2: Background Coordinator (LrTasks + Session Guard)            │
│   • Metadata Delta Batcher -> PATCH /ingest/metadata/batch (no render!) │
│   • Outbox Puller (every 60s when idle) -> GET /sync/outbox             │
│     - Owner ratings/flags -> photo:setRawMetadata inside write txn      │
│     - Family ♥ favorites  -> add/remove in "LRCGallery — Family Favs"   │
│   • Global _G.LRCGALLERY_SESSION_ID stops stale loops on plugin reload  │
└─────────────────────────────────────────────────────────────────────────┘
```

* **Zero Redundant Re-Renders:** Standard LrC Publish Services mark a photo dirty on *any* metadata edit. Separating `develop_hash` from `meta_hash` ensures keywording, folder renames, or star-rating edits sync in milliseconds via JSON batch without touching pixels.
* **Zero Echo Loops:** When `OutboxPuller` applies `{lrc_uuid, rating: 5}` inside `catalog:withWriteAccessDo`, it updates the local `last_synced_meta` cache and calls `/sync/outbox/ack` immediately so the change never bounces back to the NAS.
* **Automatic Folder & Collection Mapping:** Every photo transmits its relative catalog folder path (`2026/2026-08_Croatia`) and all LrC Collection memberships so Event/Trip browsing works automatically.

---

## 5. Component 3 — Responsive Web PWA (`web/`)

### 5.1 Frontend Stack
* **React 19 + TypeScript + Vite + Tailwind CSS v4** (zero runtime dependencies on Node.js; built `dist/` is embedded/mounted into the Rust server).
* **TanStack Query** (optimistic curation updates, background cache invalidation via SSE) + **TanStack Virtual** (windowed layout engine for 200k+ items at 60 fps).
* **`openapi-typescript` + `openapi-fetch`:** Client SDK generated directly from Rust's `/api/v1/openapi.json`.
* **Installable PWA:** Web app manifest + offline shell so iPhone, iPad, Android, and Mac/PC users launch it full-screen from the Home Screen / Dock.

### 5.2 Core User Experience (Mobile, iPad & PC)

1. **Virtualized Justified Masonry Grid + Timeline Scrubber:**
   * Pre-computes exact row geometry using `aspect_ratio` and renders **ThumbHash** color placeholders instantly before WebP thumbnails load—zero layout shift while scrolling.
   * Touch- and mouse-draggable right-edge **Date Scrubber** powered by `/timeline/buckets` lets users jump cleanly to any year/month across 200,000 photos.
2. **Dual-Mode Filtering (Family-Simple + Photographer-Deep):**
   * **Always-Visible Quick Bar:** Instant FTS5 search, Year / Folder (Event) selector, **Favorites (`♥`)**, **Min Stars (`≥3★`, `≥4★`, `5★`)**.
   * **Expandable Pro Filter Drawer:** Camera, Lens, Focal Length, Aperture, ISO, Hierarchical Keywords, Collections, Color Labels, Pick/Reject flags.
   * All filters persist in URL search params for bookmarkable/shareable views.
3. **Tactile Lightbox & Attributes Sheet:**
   * Displays `view` (2K WebP) immediately; loads `full` JPEG seamlessly on pinch-zoom or 1:1 inspect.
   * **Touch (Mobile/iPad):** Horizontal swipe between photos, pinch-to-zoom, swipe-up for slide-over **Attributes Sheet** (exposure strip, camera/lens, event link, keywords, interactive 1–5★ / `♥` controls), swipe-down to return to grid.
   * **Keyboard (iPad w/ keyboard & Mac/PC):** `←/→` navigate, `1–5` / `0` rate, `F` favorite, `P`/`X` pick/reject (owner), `I` toggle attributes drawer, `Space` play/pause slideshow, `D` download.
4. **Presentation / Slideshow Mode:**
   * Full-screen, distraction-free presentation from any active filter, folder, or collection (configurable interval, chronological or shuffle, gentle crossfade, optional minimal date/caption overlay—ideal on an iPad stand or AirPlay/HDMI to a TV prior to native TV apps).
5. **Export & Share:**
   * **iOS / iPadOS Native Share Sheet:** Uses the browser **Web Share API** (`navigator.share({ files })`) so family members can save any photo straight to Apple Photos or share to Messages/WhatsApp in two taps.
   * **Desktop / Batch Export:** Single download (`view` WebP or `full` JPEG) and multi-select / entire-album **Streaming ZIP Download** (`POST /api/v1/exports/zip`).
6. **Role Separation:**
   * **Owner:** Sees full library (optionally including unrated/rejected), rates `1–5★` + Pick/Reject (synced to LrC), manages users/device PINs, views LrC Sync Status dashboard.
   * **Family:** Clean view of curated photos, Events, Search, Slideshow, Export/Share, and **Favorite (`♥`)** (synced to `"LRCGallery — Family Favorites"` in LrC without altering Owner star ratings).

---

## 6. Monorepo Repository Layout

```text
LRCGallery/
├── ARCHITECTURE.md                     # This specification
├── docker-compose.yml                  # Synology DSM Container Manager deployment
├── Dockerfile                          # Multi-stage build (Node PWA + cargo-chef Rust)
├── .env.example
├── server/                             # Component 1: Rust Core Server
│   ├── Cargo.toml
│   ├── Cargo.lock
│   ├── migrations/
│   │   └── 0001_initial_schema.sql
│   ├── benches/
│   │   └── seed_and_bench_200k.rs      # Synthetic 200k-row query & facet benchmark
│   └── src/
│       ├── main.rs                     # Config, pool/actor init, graceful shutdown
│       ├── config.rs
│       ├── error.rs
│       ├── openapi.rs                  # utoipa OpenAPI 3.1 assembly
│       ├── db/
│       │   ├── mod.rs                  # r2d2 read pool + SQLite WAL pragmas
│       │   ├── writer.rs               # Single serialized SQLite write actor
│       │   ├── queries.rs              # Keyset pagination, facets, FTS5, buckets
│       │   └── backup.rs               # Nightly atomic VACUUM INTO backup task
│       ├── media/
│       │   ├── mod.rs                  # Sharded path resolution + atomic write/prune
│       │   └── pipeline.rs             # Bounded SIMD decode/resize/WebP/ThumbHash
│       ├── auth/
│       │   ├── mod.rs                  # Argon2id, JWT/cookies, bearer token middleware
│       │   └── device.rs               # TV PIN/QR device pairing flow
│       └── routes/
│           ├── ingest.rs               # /ingest/* & /sync/outbox/*
│           ├── photos.rs               # /photos, /timeline/buckets, /facets, /folders
│           ├── curation.rs             # PATCH /photos/{id}/curation -> outbox + SSE
│           ├── exports.rs              # Single download & async_zip streaming ZIP
│           ├── events.rs               # SSE /events broadcaster
│           └── auth.rs                 # Login, me, users, device pairing
├── plugin/
│   └── LRCGallery.lrdevplugin/         # Component 2: Lightroom Classic Lua Plugin
│       ├── Info.lua
│       ├── ServiceProvider.lua         # Publish service settings (resolution, quality, URL)
│       ├── ExportTask.lua              # Chunked newest-first render & PUT /ingest/photos
│       ├── MetadataSync.lua            # develop_hash vs meta_hash diff + batch PATCH
│       ├── OutboxPuller.lua            # Bi-directional rating & Family Favorites sync
│       ├── ApiClient.lua               # LrHttp wrapper + auth + retry/backoff
│       └── Init.lua                    # Shutdown/reload guard (_G.LRCGALLERY_SESSION_ID)
└── web/                                # Component 3: React 19 + TypeScript PWA
    ├── package.json
    ├── vite.config.ts
    ├── index.html
    └── src/
        ├── api/
        │   ├── schema.d.ts             # Auto-generated from /api/v1/openapi.json
        │   └── client.ts
        ├── features/
        │   ├── grid/                   # Virtualized masonry + ThumbHash + Date Scrubber
        │   ├── filters/                # Quick bar + Pro EXIF/keyword/collection drawer
        │   ├── lightbox/               # Touch/keyboard lightbox + EXIF attributes sheet
        │   ├── slideshow/              # Full-screen presentation mode
        │   ├── export/                 # Web Share API + single & ZIP download manager
        │   └── auth/                   # Login & Owner Sync Status / User management
        └── main.tsx
```

---

## 7. Synology DS918+ Deployment & Operations

```yaml
# docker-compose.yml (Synology DSM Container Manager)
services:
  lrcgallery:
    build: .
    container_name: lrcgallery
    ports:
      - "${LRCGALLERY_PORT:-8090}:8090" # Behind NAS Reverse Proxy / Tailscale
    volumes:
      - ${LRCGALLERY_DB_HOST_PATH:?}:/data/db       # e.g. /volume1/docker/LRCGallery-state/db
      - ${LRCGALLERY_MEDIA_HOST_PATH:?}:/data/media # e.g. /volume1/docker/LRCGallery-state/media
    environment:
      - TZ=${TZ:-UTC}
      - LISTEN_ADDR=0.0.0.0:8090
      - DB_PATH=/data/db/gallery.db
      - BACKUP_DIR=/data/db/backups
      - MEDIA_ROOT=/data/media
      - INGEST_WORKERS=2                # Leaves 2 J3455 cores free for DSM & browsing
      - BACKUP_RETENTION_DAYS=14
      - BACK_SYNC_ENABLED=false
    restart: unless-stopped
```

* **Zero Idle NVMe Cache Wear:** SQLite WAL only writes during active LrC syncs or curation taps; family browsing performs pure in-RAM/read-cached operations.
* **Consistent Backups:** Built-in nightly background job runs `VACUUM INTO '/data/db/backups/gallery-YYYY-MM-DD.db'` (retaining 14 days) so Synology Hyper Backup backs up a point-in-time consistent database alongside `/data/media`.
* **Build Pipeline (`Dockerfile`):** Multi-stage build using Node 22 (builds `web/dist`), `cargo-chef` (caches Rust dependencies separately from source edits), and `debian:bookworm-slim` runtime containing only the single binary + static `web/dist` (and `cargo-zigbuild` or `docker buildx --platform linux/amd64` when building from Apple Silicon Mac or directly on the Windows PC).

---

## 8. Phased Build & Verification Plan

### Phase 1 — Core Rust Engine + MVP Lightroom Plugin
**Goal:** Stand up the Rust server, validate 200,000-row query performance, and push/delete real photos from Windows Lightroom Classic with selectable export resolution.
1. **Rust Workspace & Migrations (`server/`):** Initialize Cargo project, SQLite WAL + FTS5 schema migration (`0001_initial_schema.sql`), `r2d2` read pool, and single serialized write actor.
2. **SIMD Media Pipeline:** Implement `img-parts` + `zune-jpeg` + `fast_image_resize` + `webp` + `thumbhash` bounded worker pool (`INGEST_WORKERS=2`) + verbatim `full` storage + sharded atomic file writer.
3. **Ingest & Core Browse API:** Implement `/ingest/health`, `/ingest/check`, `PUT /ingest/photos/{lrc_uuid}`, `PATCH /ingest/metadata/batch`, `/ingest/deletions`, keyset-paginated `GET /photos`, `GET /photos/{id}`, `GET /timeline/buckets`, `GET /facets`, and `utoipa` `/api/v1/openapi.json`.
4. **MVP Lightroom Plugin (`plugin/LRCGallery.lrdevplugin/`):** Implement `Info.lua`, `ServiceProvider.lua` (URL, sync token, selectable export resolution `2048`/`2560`/`3840`/`Original`, JPEG quality, sRGB/Display P3, batch size), `ExportTask.lua` (newest-first chunked render & upload), folder/collection/EXIF extraction, and deletion handling.
* **Phase 1 Verification:**
  * Run `cargo test` unit/integration tests for ingest, re-edit `content_rev` cache busting, metadata-only batch update (confirming zero pixel re-encode), and deletion cleanup.
  * Run `seed_and_bench_200k` synthetic benchmark: seed 200,000 photo rows and assert p95 latency **< 20 ms** for timeline cursor scroll, multi-faceted filter (`year + camera + lens + min_rating`), FTS5 search, and `/timeline/buckets`.
  * Push 1,000+ real photos from Windows LrC at multiple selectable resolutions and verify verbatim `full` size + generated `view`/`thumb` WebP files.

### Phase 2 — Modern Responsive Web PWA
**Goal:** Deliver a fast, polished mobile, iPad, and PC web experience covering browsing, filtering, presentation, and export.
1. **Scaffold & Typed Client (`web/`):** Set up Vite + React 19 + Tailwind CSS v4 + TanStack Query + `openapi-typescript` generated types from `/api/v1/openapi.json` + PWA manifest.
2. **200k Grid & Date Scrubber:** Build virtualized justified masonry grid with `aspect_ratio` + instant ThumbHash decoding + touch/mouse sticky Timeline Scrubber.
3. **Filters & Search:** Build Quick Filter bar (FTS5 search, Year/Folder, `♥`, Min Stars) + expandable Pro EXIF/Keyword/Collection drawer synced to URL search params.
4. **Lightbox, Slideshow & Export:** Build swipe/pinch/keyboard Lightbox (`view` → `full` zoom), EXIF attributes sheet, full-screen Presentation/Slideshow mode, iOS/iPad Web Share API, single download, and multi-select/album streaming ZIP export (`async_zip`).
* **Phase 2 Verification:**
  * Verify 60 fps scrolling and jump-scrubbing against a 200k-row test database in desktop Chrome/Safari and mobile/iPad viewports.
  * Verify streaming ZIP export memory ceiling and end-to-end Web Share API on iOS/iPadOS.

### Phase 3 — Bi-Directional Curation, Auth Roles & DS918+ Hardening
**Goal:** Complete Owner/Family workflows, bi-directional rating/favorite sync, and production Synology deployment.
1. **Auth, Roles & TV Pairing:** Implement `users` (Owner / Family / TV), Argon2id login/sessions, Owner sync dashboard, and `POST /auth/device/code` + `/approve` (for future Apple TV / Android TV apps).
2. **Bi-Directional Curation & SSE:** Implement `PATCH /photos/{id}/curation`, `sync_outbox`, and `GET /events` SSE live UI updates.
3. **LrC OutboxPuller & Idle Auto-Sync:** Implement `OutboxPuller.lua` (Owner `1–5★`/Pick/Reject → `photo:setRawMetadata`; Family `♥` → `LRCGallery — Family Favorites` collection) with echo-loop suppression, plus debounced idle auto-publish and `_G.LRCGALLERY_SESSION_ID` reload guard.
4. **Synology DS918+ Deployment:** Build `linux/amd64` container image via multi-stage `Dockerfile`, deploy via DSM Container Manager + Reverse Proxy / Tailscale, verify nightly `VACUUM INTO` backup, and run full backfill soak test.
* **Phase 3 Verification:**
  * End-to-end loop test: rate a photo 5★ as Owner in Web PWA → confirm LrC updates to 5★ without triggering pixel re-upload; tap `♥` as Family → confirm addition to `LRCGallery — Family Favorites` in LrC; re-edit crop in LrC → confirm Web PWA updates immediately via SSE + new `content_rev`.
