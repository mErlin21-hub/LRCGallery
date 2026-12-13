# Synology NAS / Docker SSH Deployment & Backup Guide

This document covers deploying **LRCGallery** to a Synology NAS (or any Docker host over SSH, defaulting to port **`8090`**).

---

## Architecture on the NAS

| Path | Contents | Managed By |
| --- | --- | --- |
| `/volume1/docker/LRCGallery` | Code, `Dockerfile`, `docker-compose.yml`, `.env`, `.deploy/` | `scripts/deploy.sh` |
| `$LRCGALLERY_DB_HOST_PATH` (`/volume1/docker/LRCGallery-state/db`) | `gallery.db`, WAL files, nightly `backups/` (`VACUUM INTO`) | Runtime container (`lrcgallery`) |
| `$LRCGALLERY_MEDIA_HOST_PATH` (`/volume1/docker/LRCGallery-state/media`) | Sharded JPEG `full/`, WebP `view/` & `thumb/` derivatives | Runtime container (`lrcgallery`) |
| `$LRCGALLERY_BACKUP_ROOT` (`/volume1/docker/LRCGallery-backups`) | Timestamped, SHA-256 verified SQLite snapshots (`lrcgallery-db-*`) | `scripts/backup_state.sh` |
| `/usr/local/sbin/lrcgallery-nas-ctl` | Root-owned helper for passwordless backup, deploy, rollback | Copied from `scripts/nas-ctl.sh` |

`scripts/deploy.sh` streams an archive over SSH (`git archive HEAD` when committed, or `--allow-dirty` clean `tar`) into `.deploy/staging` and replaces `server/`, `web/`, `plugin/`, `scripts/`, and `docs/` cleanly without touching `.env`, `.deploy/`, or external state directories.

---

## One-Time NAS Bootstrap

1. Create a local, gitignored `.deploy.env` at the repo root with your NAS SSH target and paths:

```bash
LRCGALLERY_NAS_HOST=user@your-nas-ip
LRCGALLERY_NAS_DIR=/volume1/docker/LRCGallery
LRCGALLERY_NAS_URL=http://your-nas-ip:8090
LRCGALLERY_STATE_DIR=/volume1/docker/LRCGallery-state
LRCGALLERY_BACKUP_ROOT=/volume1/docker/LRCGallery-backups
```

2. Run the interactive bootstrap script from your workstation (or execute the steps manually below):

```bash
./scripts/bootstrap-nas.sh
```

Or configure the NAS directories and `.env` manually:

```bash
ssh -t user@your-nas-ip '
  sudo mkdir -p /volume1/docker/LRCGallery \
                /volume1/docker/LRCGallery-state/db \
                /volume1/docker/LRCGallery-state/media \
                /volume1/docker/LRCGallery-backups &&
  sudo chown -R user:users /volume1/docker/LRCGallery \
                           /volume1/docker/LRCGallery-state \
                           /volume1/docker/LRCGallery-backups
'
```

Upload `.env.example` or create `/volume1/docker/LRCGallery/.env` on the NAS with a strong random `SYNC_TOKEN`:

```bash
ssh -t user@your-nas-ip 'cat > /volume1/docker/LRCGallery/.env <<EOF
LRCGALLERY_PORT=8090
LRCGALLERY_DB_HOST_PATH=/volume1/docker/LRCGallery-state/db
LRCGALLERY_MEDIA_HOST_PATH=/volume1/docker/LRCGallery-state/media
LRCGALLERY_BACKUP_ROOT=/volume1/docker/LRCGallery-backups
TZ=UTC
SYNC_TOKEN=$(openssl rand -hex 32)
BACK_SYNC_ENABLED=false
INGEST_WORKERS=2
MAX_UPLOAD_MB=64
BACKUP_RETENTION_DAYS=14
RUST_LOG=lrcgallery_server=info,tower_http=info
EOF
chmod 600 /volume1/docker/LRCGallery/.env'
```

### Run initial deploy

```bash
cd /path/to/LRCGallery
./scripts/deploy.sh --allow-dirty
```

> [!NOTE]
> The **first** Docker build compiles Rust dependencies inside `cargo-chef` (`CARGO_BUILD_JOBS=2` in the `Dockerfile` to keep memory safe on 8 GB NAS devices) and typically takes **6–10 minutes** once. Subsequent deploys reuse the cached `cargo-chef` dependency layer and build much faster.

### Install scoped passwordless helper (`lrcgallery-nas-ctl`)

After the first deploy puts `scripts/nas-ctl.sh` on the NAS, install it once so future deploys require zero `sudo` password prompts:

```bash
ssh -t user@your-nas-ip '
  sudo mkdir -p /usr/local/sbin &&
  sudo install -o root -g root -m 750 /volume1/docker/LRCGallery/scripts/nas-ctl.sh /usr/local/sbin/lrcgallery-nas-ctl &&
  echo "user ALL=(root) NOPASSWD: /usr/local/sbin/lrcgallery-nas-ctl" | sudo tee /etc/sudoers.d/lrcgallery >/dev/null &&
  sudo chmod 440 /etc/sudoers.d/lrcgallery &&
  sudo -n /usr/local/sbin/lrcgallery-nas-ctl --help 2>&1 || true
'
```

Once installed, future deploys from clean Git commits run with:

```bash
./scripts/deploy.sh
```

Once healthy, LRCGallery is reachable at `http://your-nas-ip:8090` (or behind DSM Reverse Proxy / Tailscale HTTPS).

---

## Rollback & Safety Defaults

- **Instant container rollback (~5s):** `./scripts/deploy.sh --rollback` re-tags `lrcgallery:rollback` and restarts without rebuilding.
- **Pre-deploy SQLite backups:** `scripts/backup_state.sh` takes an online read-only SQLite snapshot (`PRAGMA integrity_check` + `SHA256SUMS`) of `gallery.db` into `$LRCGALLERY_BACKUP_ROOT/lrcgallery-db-<UTC>/`. It intentionally skips the multi-GB `/media` cache since Lightroom Classic remains the source of truth for re-exporting derivatives (back up `$LRCGALLERY_MEDIA_HOST_PATH` via Synology Hyper Backup / Snapshots as desired).
- **Back-sync safety:** `.env` sets `BACK_SYNC_ENABLED=false` by default, paired with the plugin's own default `enableBackSync = false` switch.
