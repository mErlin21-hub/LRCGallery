# LRCGallery

Self-hosted, Dockerized photo gallery designed to mirror large **Adobe Lightroom Classic** catalogs (60k–200k+ photos) to a NAS or home server for fast multi-device browsing, curation, and Home Screen PWA viewing on iPhone, iPad, TV, and desktop.

## Stack

- **Backend (`server/`):** Rust (`axum`, `tokio`), SQLite in WAL mode (FTS5 full-text search, dedicated writer actor, nightly `VACUUM INTO` backups), and an in-process media pipeline (`zune-jpeg`, `fast_image_resize`, `libwebp`, `thumbhash`, ICC Display P3 preservation).
- **Frontend (`web/`):** React, Vite, TypeScript, Tailwind CSS, `@tanstack/react-virtual` justified grid, Events/Folders view, faceted Filter Drawer, EXIF Lightbox (pinch-to-zoom, swipe, keyboard shortcuts), slideshow mode, streaming ZIP downloads, and iPhone/iPad Home Screen PWA support.
- **Lightroom Classic Plugin (`plugin/LRCGallery.lrdevplugin/`):** Lua Publish Service plus **Smart Sync Catalog** and double-buffered **Fast Backfill** tools with manifest diffing so unchanged or already-uploaded photos are never re-rendered.

## Features

- **Large-Catalog Scale:** Tested with 60k+ real photos; virtualized scrolling and pre-indexed facet/timeline bucket queries keep browsing responsive even on low-power NAS hardware (e.g., Synology Intel Celeron).
- **Zero Duplicate Rendering:** `develop_hash` and `meta_hash` manifest checks skip unchanged photos on backfill and push star/flag/keyword/folder metadata changes without re-exporting JPEGs.
- **Double-Buffered Chunked Sync:** **Fast Backfill** and **Smart Sync** render chunk `N + 1` in Lightroom while chunk `N` uploads in parallel (`100`-photo chunks and `6` concurrent uploaders by default).
- **Opt-In Safe Back-Sync (OFF by default):** Curation from the web UI only syncs back to Lightroom Classic when **both** independent switches (`BACK_SYNC_ENABLED` on the server and `Allow pulling ratings & favorites` in the plugin) are enabled, with dry-run preview and a dedicated collection for family favorites.
- **Installable Mobile PWA:** Includes PNG `apple-touch-icon` assets, Web App Manifest, and standalone iOS/iPadOS layout handling.

## Quick Start (Docker Compose)

1. Copy `.env.example` to `.env` and generate a strong `SYNC_TOKEN`:

```bash
cp .env.example .env
openssl rand -hex 32
```

Set `SYNC_TOKEN` (and adjust `LRCGALLERY_PORT`, `LRCGALLERY_DB_HOST_PATH`, `LRCGALLERY_MEDIA_HOST_PATH`, `TZ`, and `INGEST_WORKERS`) in `.env`.

2. Build and start the container:

```bash
docker compose up -d --build
```

3. Open `http://localhost:8090` (or `http://your-nas-ip:8090`) in a browser.

For Synology NAS SSH deployment, automated pre-deploy SQLite backups, and instant rollbacks, see [docs/deployment.md](docs/deployment.md). Architecture details are in [ARCHITECTURE.md](ARCHITECTURE.md).

## Lightroom Classic Plugin Setup

See [plugin/LRCGallery.lrdevplugin/README.md](plugin/LRCGallery.lrdevplugin/README.md) for full instructions:

1. Copy `plugin/LRCGallery.lrdevplugin` to Lightroom's `Modules` folder and add it in **File → Plug-in Manager...**.
2. Configure your server URL and `SYNC_TOKEN` under **Publish Services → LRCGallery → Set Up...**, then click **Test Connection**.
3. Run **Library → Plug-in Extras → LRCGallery: Fast Backfill (Auto-Chunked)...** for your initial catalog upload, and **LRCGallery: Smart Sync Catalog...** for fast daily/recent syncs afterwards.

## Security Note

LRCGallery is built for trusted LANs, VPNs (such as Tailscale), or deployment behind an HTTPS reverse proxy. By default on a fresh install, browsing is open on your local network until you enable Owner authentication in the in-app **Admin** dialog (`Shield` icon). Keep `SYNC_TOKEN` private and never expose an unauthenticated instance directly to the public internet.

## License

[MIT](LICENSE)
