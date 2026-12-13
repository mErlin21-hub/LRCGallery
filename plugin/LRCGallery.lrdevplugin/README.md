# LRCGallery Lightroom Classic Plugin (`LRCGallery.lrdevplugin`)

## Installation (Windows Lightroom Classic)
1. Copy the entire `LRCGallery.lrdevplugin` folder onto your Windows PC (for example, `C:\Users\<You>\AppData\Roaming\Adobe\Lightroom\Modules\LRCGallery.lrdevplugin`).
2. Open **Adobe Lightroom Classic** → **File → Plug-in Manager...** → **Add** → select `LRCGallery.lrdevplugin`.
3. In the **Library** module left sidebar under **Publish Services**, click **Set Up...** next to **LRCGallery**.
4. Enter your NAS/server URL (e.g. `http://your-nas-ip:8090`) and `SYNC_TOKEN`, then click **Test Connection**.
5. Pick your preferred **Long Edge Resolution** (`2048 px`, `2560 px`, `3840 px (4K)`, `Original`, or `Custom`), JPEG quality, and Color Space (`sRGB` or `Display P3`), then click **Save**.

## Recommended Full-Library Workflow

### Daily Two-Way Sync: Sync Now (Push & Pull)
1. Run **Library → Plug-in Extras → LRCGallery: Sync Now (Push & Pull)...**.
2. Choose your scope (`Last 7 Days` or `Last 30 Days` for instant daily syncs after importing/editing, `Currently Selected Photos`, or `Entire Catalog`).
3. When **Pull pending web ratings, flags & favorites first** is checked (default when Back-Sync is enabled in Publish Manager), LRCGallery applies any web stars, flags, and favorites to your catalog **first** so web edits are never overwritten, then checks `/api/v1/ingest/check` against both `develop_hash` and `meta_hash`, uploads only new or Develop-edited photos in double-buffered chunks (`100` photos & `6` parallel uploads by default), pushes star/flag/keyword/folder metadata changes with **zero pixel rendering**, and optionally prunes deleted photos from the NAS (only after confirmation on Entire Catalog scope).

### Initial Backfill: Fast Backfill (Auto-Chunked, Best for 5k–200k First Run)
1. Run **Library → Plug-in Extras → LRCGallery: Fast Backfill (Auto-Chunked)...**.
2. Keep **Skip already-uploaded photos on NAS (zero re-render)** checked, choose chunk size (`100` recommended for fastest render/upload overlap) and upload workers (`6` recommended), and click **Start Backfill**.
3. The plugin queries `/api/v1/ingest/check` **before** rendering so photos already on the NAS are skipped immediately with zero RAW rendering, then exports & overlaps chunk uploads (`N + 1` renders while chunk `N` uploads, cleaning each temp folder after every chunk so Lightroom stays fast).

### Option B: Incremental Smart Publish Collection (Best for Ongoing Edits & Deletions)
1. Right-click your **LRCGallery** Publish Service → **Create Published Smart Collection...**.
2. Name it `Full Library` with rules:
   * **File Type** `is not` `Video`
   * **Capture Date** `is after` `1900-01-01`
   * **Pick Flag** `is not` `Rejected` *(optional, keeps rejects out of family view)*
3. Sort the collection by **Capture Time Descending** (`Z → A`) so your newest trips publish first.
4. Click **Publish** to sync ongoing new photos, develop re-edits, or deletions.

## Safe Bi-Directional Back-Sync (Two Kill Switches, OFF by Default)
By default, **nothing** flows back from the web gallery into your Lightroom Classic catalog. Back-sync only runs when **both** independent switches are enabled:
1. **NAS Server Switch:** In the LRCGallery Web **Admin** modal, turn **Back-Sync to Lightroom** **ON** (defaults to `OFF`).
2. **Lightroom Plugin Switch:** In the LRCGallery Publish Service settings, check **Allow pulling ratings & favorites back into this catalog** (defaults to `OFF`), and choose which fields are permitted:
   * **Star Ratings & Color Labels** (Owner only)
   * **Pick / Reject Flags** (Owner only, OFF by default)
   * **Family Favorites** → safely adds/removes photos in a dedicated **`LRCGallery — Family Favorites`** collection without altering your personal star ratings.

### Safety Guarantees
* **Zero destructive capability:** The plugin never deletes files, moves folders, or touches Develop settings/crops.
* **Dry-Run Preview:** Run **Library → Plug-in Extras → LRCGallery: Preview Pending Back-Sync (Dry Run)** to inspect every queued change before applying anything.
* **Manual or Auto Pull:** Run **LRCGallery: Pull Pending Ratings from Server** on demand, or optionally enable the 60-second background poller in Publish Manager.

## Fast Metadata-Only Sync (No Pixel Re-Render)
When you change star ratings, titles, keywords, or move photos between folders in Lightroom without editing Develop sliders:
* Run **Library → Plug-in Extras → LRCGallery: Sync Metadata Changes Now**.
* The plugin compares `develop_hash` vs `meta_hash` and pushes JSON metadata batches (`500` photos per request) without re-exporting JPEGs.
