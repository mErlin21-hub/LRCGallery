#!/usr/bin/env bash
# Root-owned control helper installed on the Synology NAS at:
#   /usr/local/sbin/lrcgallery-nas-ctl
# Paired with /etc/sudoers.d/lrcgallery so scripts/deploy.sh can run backup,
# container rebuild, and rollback without NOPASSWD: ALL or interactive sudo prompts.
set -euo pipefail

NAS_DIR="${LRCGALLERY_NAS_DIR:-/volume1/docker/LRCGallery}"
COMPOSE="${LRCGALLERY_NAS_COMPOSE:-/usr/local/bin/docker-compose}"
DOCKER="${LRCGALLERY_NAS_DOCKER:-/usr/local/bin/docker}"

if [[ ! -d "$NAS_DIR" || ! -f "$NAS_DIR/.env" ]]; then
  echo "Invalid LRCGallery NAS directory: $NAS_DIR" >&2
  exit 1
fi

cd "$NAS_DIR"
set -a
# shellcheck disable=SC1091
. ./.env
set +a

BACKUP_ROOT="${LRCGALLERY_BACKUP_ROOT:-/volume1/docker/LRCGallery-backups}"

cmd="${1:-}"
shift || true

case "$cmd" in
  backup)
    if [[ ! -x "$NAS_DIR/scripts/backup_state.sh" ]]; then
      echo "No backup_state.sh yet in $NAS_DIR (first deploy); skipping backup."
      exit 0
    fi
    exec "$NAS_DIR/scripts/backup_state.sh" "$LRCGALLERY_DB_HOST_PATH" "$BACKUP_ROOT"
    ;;
  deploy)
    if [[ ! -f "$NAS_DIR/docker-compose.yml" ]]; then
      echo "Missing $NAS_DIR/docker-compose.yml" >&2
      exit 1
    fi
    if [[ -n "${1:-}" ]]; then
      echo "Unknown deploy option: $1" >&2
      exit 2
    fi

    mkdir -p "$LRCGALLERY_DB_HOST_PATH" "$LRCGALLERY_MEDIA_HOST_PATH"

    # Tag the currently running image so --rollback can restore without rebuilding.
    prev_id="$("$DOCKER" inspect --format '{{.Image}}' lrcgallery 2>/dev/null || true)"
    if [[ -n "$prev_id" ]]; then
      "$DOCKER" tag "$prev_id" lrcgallery:rollback >/dev/null 2>&1 || true
    fi

    "$COMPOSE" up -d --build lrcgallery
    "$DOCKER" image prune -f >/dev/null 2>&1 || true
    ;;
  rollback)
    if [[ ! -f "$NAS_DIR/docker-compose.yml" ]]; then
      echo "Missing $NAS_DIR/docker-compose.yml" >&2
      exit 1
    fi
    if ! "$DOCKER" image inspect lrcgallery:rollback >/dev/null 2>&1; then
      echo "No lrcgallery:rollback image found on NAS." >&2
      exit 1
    fi
    target_tag="$("$DOCKER" inspect --format '{{.Config.Image}}' lrcgallery 2>/dev/null || true)"
    [[ -n "$target_tag" ]] || target_tag="lrcgallery_lrcgallery:latest"
    "$DOCKER" tag lrcgallery:rollback "$target_tag"
    "$COMPOSE" up -d --no-deps --no-build lrcgallery
    ;;
  *)
    echo "Usage: $0 {backup|deploy|rollback}" >&2
    exit 2
    ;;
esac
