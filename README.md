# LRCGallery

**Self-hosted photo gallery for Adobe Lightroom Classic** — mirror your entire Lightroom Classic catalog (60k–200k+ photos) to a **Synology NAS**, Raspberry Pi, or Docker server for fast multi-device browsing, EXIF inspection, slideshow presentation, **iPhone & iPad Home Screen PWA** viewing, and native **Apple TV 4K (`tvOS`)** & **Google TV / Android TV** slideshows.

![LRCGallery Desktop Timeline Grid](docs/screenshots/desktop-grid.png)

## Why LRCGallery?

- **Built for Massive Lightroom Classic Catalogs:** Virtualized justified timeline (`@tanstack/react-virtual`) plus pre-indexed SQLite WAL facet and timeline queries keep 60k–200k+ photo libraries fast even on low-power NAS CPUs.
- **Zero Duplicate RAW Rendering:** `develop_hash` and `meta_hash` manifest checks skip already-uploaded photos on backfill and sync star ratings, flags, keywords, and folders with **zero JPEG re-export**.
- **Double-Buffered Chunked Sync:** **Fast Backfill** and **Smart Sync** render chunk `N + 1` in Lightroom while chunk `N` uploads across parallel workers (`100`-photo chunks & `6` parallel uploads by default).
- **Rich Multi-Device Viewing:** Events/Folders browser, faceted filter drawer (year, camera, lens, keyword, star rating, color label, pick flag), EXIF Lightbox with pinch-to-zoom & swipe, fullscreen slideshow, streaming ZIP downloads, and iOS/iPadOS Home Screen PWA support.
- **Safe Opt-In Back-Sync (OFF by Default):** Curation from the web UI never touches your Lightroom catalog unless **both** independent switches (`BACK_SYNC_ENABLED` on the server and `Allow pulling ratings & favorites` in the plugin) are turned on, with dry-run preview and a separate collection for family favorites.

## Screenshots

| EXIF Lightbox & Inspector | Events & Folders View | Mobile PWA (3-Column Grid) |
| --- | --- | --- |
| ![Lightbox EXIF Inspector](docs/screenshots/desktop-lightbox.png) | ![Events and Folders](docs/screenshots/desktop-events.png) | ![Mobile Grid PWA](docs/screenshots/mobile-grid.png) |

## Architecture & Tech Stack

- **Backend (`server/`):** Rust (`axum`, `tokio`), SQLite in WAL mode (FTS5 full-text search, dedicated writer actor, automatic nightly `VACUUM INTO` backups), read-only WebDAV (`/webdav/`), server-side filter shuffle (`?sort=random`), and an in-process media pipeline (`zune-jpeg`, `fast_image_resize`, `libwebp`, `thumbhash`, Display P3 ICC preservation).
- **Frontend (`web/`):** React, Vite, TypeScript, Tailwind CSS, TanStack Query & Virtual, plus PNG `apple-touch-icon` & standalone iOS/iPadOS PWA support.
- **Lightroom Classic Plugin (`plugin/LRCGallery.lrdevplugin/`):** Lua Publish Service + **Sync Now (Push & Pull)** + **Fast Backfill** using batch catalog metadata calls and resilient error isolation.
- **Apple TV App (`tvos/LRCGalleryTV/`):** Native SwiftUI `tvOS 18.0+` 4K client (Home hero & shelves, Events, Photos, Collections & Siri Search, progressive `3840px` JPEG slideshow with Crossfade/Ken Burns, filter-wide Shuffle, and safe Favorite-only curation).
- **Google TV / Android TV App (`androidtv/LRCGalleryTV/`):** Native Kotlin + Jetpack Compose for TV 4K client with full feature parity (rotating Home hero & shelves, Events, Photos with sort & quick filters, Collections & Search, Crossfade/Ken Burns/Cut slideshow, filter-wide Shuffle, and Favorite-only curation — no 7-day sideload expiry).

See [ARCHITECTURE.md](ARCHITECTURE.md) for the full technical design.

## Quick Start (Docker Compose)

1. Clone the repo and create `.env` with a strong `SYNC_TOKEN`:

```bash
git clone https://github.com/mErlin21-hub/LRCGallery.git
cd LRCGallery
cp .env.example .env
openssl rand -hex 32
```

Set `SYNC_TOKEN` (and optionally `LRCGALLERY_PORT`, `LRCGALLERY_DB_HOST_PATH`, `LRCGALLERY_MEDIA_HOST_PATH`, `TZ`, and `INGEST_WORKERS`) in `.env`.

2. Build and start the container:

```bash
docker compose up -d --build
```

3. Open `http://localhost:8090` (or `http://your-nas-ip:8090`) in a browser.

For Synology NAS SSH deployment, automated pre-deploy SQLite snapshots, and instant rollbacks, see [docs/deployment.md](docs/deployment.md).

## Lightroom Classic Plugin Setup

1. Download **`LRCGallery.lrdevplugin.zip`** from the [Latest GitHub Release](https://github.com/mErlin21-hub/LRCGallery/releases/latest) (or copy `plugin/LRCGallery.lrdevplugin` from this repo).
2. Unzip it into Lightroom's `Modules` folder (for example, `C:\Users\<You>\AppData\Roaming\Adobe\Lightroom\Modules\LRCGallery.lrdevplugin` on Windows or `~/Library/Application Support/Adobe/Lightroom/Modules/LRCGallery.lrdevplugin` on macOS).
3. In **Adobe Lightroom Classic**, go to **File → Plug-in Manager... → Add** and select `LRCGallery.lrdevplugin`.
4. Under **Publish Services → LRCGallery → Set Up...**, enter your server URL and `SYNC_TOKEN`, then click **Test Connection**.
5. Run **Library → Plug-in Extras → LRCGallery: Fast Backfill (Auto-Chunked)...** for your initial catalog upload, and **LRCGallery: Sync Now (Push & Pull)...** for fast incremental two-way syncs afterwards.

See [plugin/LRCGallery.lrdevplugin/README.md](plugin/LRCGallery.lrdevplugin/README.md) for all plugin workflows and options.

## TV Apps (Apple TV & Google TV) & Finder Access

LRCGallery gives you three ways to view your catalog on the big screen:

- **Native Apple TV App (`tvos/LRCGalleryTV`):** Built-in SwiftUI `tvOS` app streaming true **3840px 4K** JPEGs with Home hero & shelves, Events, Search, filter-wide **Shuffle**, and a Crossfade / Ken Burns slideshow engine — completely free via Xcode. See [tvos/LRCGalleryTV/README.md](tvos/LRCGalleryTV/README.md) for wireless installation steps.
- **Native Google TV / Android TV App (`androidtv/LRCGalleryTV`):** Built-in Kotlin + Jetpack Compose for TV app with full 4K playback, D-pad remote controls, filter-wide **Shuffle**, and permanent sideloaded installation via `adb`. See [androidtv/LRCGalleryTV/README.md](androidtv/LRCGalleryTV/README.md) for build and sideload steps.
- **Read-Only WebDAV (`/webdav/`):** Exposes `Events/<Year>/<Event>/`, `Favorites/`, `5 Stars/`, `4+ Stars/`, and `Recent/` at `http://<your-server>:8090/webdav/` for third-party Apple TV WebDAV photo viewers (**Pixette**, **Owlfiles**, **FE File Explorer**) or **macOS Finder (`⌘K`)**.
- **Authentication:** If Owner/Family accounts are configured in Web **Admin**, enter your LRCGallery username & password for WebDAV HTTP Basic Auth or use **TV Pairing** 6-digit PINs for the native `tvOS` and Android TV apps.

## Security Note

LRCGallery is built for trusted LANs, VPNs (such as Tailscale), or deployment behind an HTTPS reverse proxy. By default on a fresh install, browsing is open on your local network until you enable Owner authentication in the in-app **Admin** dialog (`Shield` icon). Keep `SYNC_TOKEN` private and never expose an unauthenticated instance directly to the public internet.

## License

[MIT](LICENSE)
