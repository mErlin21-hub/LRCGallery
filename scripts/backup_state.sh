#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DB_DIR="${LRCGALLERY_DB_HOST_PATH:-${1:-}}"
BACKUP_ROOT="${LRCGALLERY_BACKUP_ROOT:-${2:-}}"

read_env_value() {
  local key="$1"
  local env_file="$ROOT_DIR/.env"
  [[ -f "$env_file" ]] || return 0
  sed -n "s/^${key}=//p" "$env_file" | tail -n 1
}

if [[ -z "$DB_DIR" ]]; then
  DB_DIR="$(read_env_value LRCGALLERY_DB_HOST_PATH)"
fi
if [[ -z "$BACKUP_ROOT" ]]; then
  BACKUP_ROOT="$(read_env_value LRCGALLERY_BACKUP_ROOT)"
fi

if [[ -z "$DB_DIR" || -z "$BACKUP_ROOT" ]]; then
  echo "Usage: LRCGALLERY_DB_HOST_PATH=/path/to/db LRCGALLERY_BACKUP_ROOT=/path/to/backups $0" >&2
  echo "   or: $0 /path/to/db /path/to/backups" >&2
  exit 2
fi

if [[ "$DB_DIR" != /* || "$BACKUP_ROOT" != /* ]]; then
  echo "DB and backup paths must be absolute." >&2
  exit 2
fi

if [[ ! -d "$DB_DIR" ]]; then
  echo "Persistent DB directory does not exist: $DB_DIR" >&2
  exit 1
fi

if [[ ! -f "$DB_DIR/gallery.db" ]]; then
  echo "No gallery.db yet in $DB_DIR (first deploy); skipping SQLite pre-deploy backup."
  exit 0
fi

command -v python3 >/dev/null 2>&1 || {
  echo "python3 is required for a consistent SQLite backup." >&2
  exit 1
}
command -v sha256sum >/dev/null 2>&1 || {
  echo "sha256sum is required." >&2
  exit 1
}

python3 - "$DB_DIR" "$BACKUP_ROOT" <<'PY'
import os
import sys

db_dir = os.path.realpath(sys.argv[1])
backup_root = os.path.realpath(sys.argv[2])
if backup_root == db_dir or backup_root.startswith(db_dir + os.sep):
    raise SystemExit("Backup root must not be inside the persistent DB directory")
PY

timestamp="$(date -u '+%Y%m%dT%H%M%SZ')"
mkdir -p "$BACKUP_ROOT"
partial_dir="$BACKUP_ROOT/.lrcgallery-db-$timestamp.partial"
final_dir="$BACKUP_ROOT/lrcgallery-db-$timestamp"

if [[ -e "$partial_dir" || -e "$final_dir" ]]; then
  echo "Backup destination already exists for timestamp $timestamp" >&2
  exit 1
fi

cleanup() {
  rm -rf "$partial_dir"
}
trap cleanup EXIT
mkdir -p "$partial_dir"

# Consistent online SQLite backup captures the WAL cleanly without copying the
# large derived WebP media cache (which Lightroom Classic can re-export).
python3 - "$DB_DIR" "$partial_dir" <<'PY'
import os
import sqlite3
import sys

db_dir, partial_dir = sys.argv[1:]
source_path = os.path.join(db_dir, "gallery.db")
source = sqlite3.connect(f"file:{source_path}?mode=ro", uri=True)
backup = sqlite3.connect(os.path.join(partial_dir, "gallery.db"))
try:
    source.backup(backup)
    result = backup.execute("PRAGMA integrity_check").fetchone()
    if result != ("ok",):
        raise SystemExit(f"SQLite integrity_check failed for gallery.db: {result!r}")
finally:
    backup.close()
    source.close()
PY

(
  cd "$partial_dir"
  find . -type f ! -name SHA256SUMS ! -name SHA256SUMS.new \
    -exec sha256sum {} + > SHA256SUMS.new
  mv SHA256SUMS.new SHA256SUMS
  sha256sum -c SHA256SUMS
)

mv "$partial_dir" "$final_dir"
trap - EXIT
echo "Backup complete: $final_dir"
