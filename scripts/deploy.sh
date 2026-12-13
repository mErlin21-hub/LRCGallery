#!/usr/bin/env bash
# Deploy LRCGallery to a NAS or Docker host over SSH and rebuild the container.
#
# Usage:
#   scripts/deploy.sh [--skip-tests] [--allow-dirty] [--skip-backup]
#   scripts/deploy.sh --rollback
#
# Designed for NAS hosts without git or rsync SSH access: streams source over
# one reusable SSH session into a clean staging directory. See docs/deployment.md.
set -euo pipefail

# Prevent macOS / IDE SSH_ASKPASS helpers from hijacking terminal password prompts.
unset SSH_ASKPASS SSH_ASKPASS_REQUIRE GIT_ASKPASS
export DISPLAY=""

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
if [[ -f "$ROOT_DIR/.deploy.env" ]]; then
  set -a
  # shellcheck disable=SC1091
  . "$ROOT_DIR/.deploy.env"
  set +a
fi

NAS_HOST="${LRCGALLERY_NAS_HOST:-user@your-nas-ip}"
NAS_DIR="${LRCGALLERY_NAS_DIR:-/volume1/docker/LRCGallery}"
NAS_URL="${LRCGALLERY_NAS_URL:-http://your-nas-ip:8090}"
COMPOSE="${LRCGALLERY_NAS_COMPOSE:-/usr/local/bin/docker-compose}"
DOCKER="${LRCGALLERY_NAS_DOCKER:-/usr/local/bin/docker}"
NAS_CTL="${LRCGALLERY_NAS_CTL:-/usr/local/sbin/lrcgallery-nas-ctl}"
SOCKET="${LRCGALLERY_SSH_SOCKET:-/tmp/lrcgallery-nas-ssh}"
KEEP_BACKUPS="${LRCGALLERY_KEEP_CODE_BACKUPS:-5}"

skip_tests=0
allow_dirty=0
skip_backup=0
rollback=0

for arg in "$@"; do
  case "$arg" in
    --skip-tests) skip_tests=1 ;;
    --allow-dirty) allow_dirty=1 ;;
    --skip-backup) skip_backup=1 ;;
    --rollback) rollback=1 ;;
    -h|--help)
      sed -n '2,10p' "$0"
      exit 0
      ;;
    *) echo "Unknown option: $arg" >&2; exit 2 ;;
  esac
done

cd "$ROOT_DIR"

if [[ -d "$HOME/.local/bin" ]]; then
  export PATH="$HOME/.local/bin:$PATH"
fi

ssh_nas() { ssh -S "$SOCKET" "$NAS_HOST" "$@"; }

open_ssh_session() {
  if ssh -S "$SOCKET" -O check "$NAS_HOST" 2>/dev/null; then
    return 0
  fi
  rm -f "$SOCKET"
  # Try passwordless SSH key auth first; fall back to interactive password prompt.
  if ssh -o BatchMode=yes -M -S "$SOCKET" -o ControlPersist=1800 -fN "$NAS_HOST" 2>/dev/null; then
    echo "==> Connected to $NAS_HOST via SSH key"
    return 0
  fi
  echo "==> Opening SSH session to $NAS_HOST (password prompt)"
  ssh -o PreferredAuthentications=password,keyboard-interactive \
    -M -S "$SOCKET" -o ControlPersist=1800 -fN "$NAS_HOST"
}

wait_healthy() {
  local label="$1"
  echo "==> Waiting for $NAS_URL/api/v1/health"
  for _ in $(seq 1 30); do
    if body="$(curl -fsS -m 5 "$NAS_URL/api/v1/health" 2>/dev/null)"; then
      python3 - "$body" <<'PY'
import json, sys
body = json.loads(sys.argv[1])
print(f"Health: {body.get('status')} (v{body.get('version', '?')}, photos={body.get('total_photos', '?')})")
PY
      echo "$label"
      return 0
    fi
    sleep 2
  done
  return 1
}

has_nas_ctl() {
  # Installed 0750 root:root, so non-root `test -x` is false even when `sudo -n` succeeds.
  ssh_nas "test -f '$NAS_CTL'" 2>/dev/null
}

if [[ $rollback -eq 1 ]]; then
  open_ssh_session
  echo "==> Rolling back lrcgallery container to lrcgallery:rollback"
  if has_nas_ctl; then
    ssh_nas "sudo -n '$NAS_CTL' rollback"
  else
    ssh -tt -S "$SOCKET" "$NAS_HOST" "cd '$NAS_DIR' && sudo sh -c '
      $DOCKER image inspect lrcgallery:rollback >/dev/null 2>&1 || { echo \"No lrcgallery:rollback image found.\" >&2; exit 1; }
      tag=\"\$($DOCKER inspect --format \"{{.Config.Image}}\" lrcgallery 2>/dev/null || true)\"
      [ -n \"\$tag\" ] || tag=\"lrcgallery_lrcgallery:latest\"
      $DOCKER tag lrcgallery:rollback \"\$tag\" && $COMPOSE up -d --no-deps --no-build lrcgallery
    '"
  fi
  wait_healthy "Rolled back to lrcgallery:rollback" && exit 0
  echo "Container did not become healthy within 60s after rollback." >&2
  exit 1
fi

is_git=0
if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  is_git=1
  if [[ $allow_dirty -eq 0 && -n "$(git status --porcelain --untracked-files=no)" ]]; then
    echo "Uncommitted changes to tracked files; commit first or pass --allow-dirty." >&2
    echo "(Only the committed HEAD is deployed with git archive.)" >&2
    exit 1
  fi
  revision="$(git rev-parse --short HEAD)"
else
  if [[ $allow_dirty -eq 0 ]]; then
    echo "LRCGallery is not a git repository yet." >&2
    echo "Run 'git init && git add . && git commit -m \"Initial commit\"' or pass --allow-dirty." >&2
    exit 1
  fi
  revision="working-tree-$(date +%Y%m%dT%H%M%S)"
fi

if [[ $skip_tests -eq 0 ]]; then
  echo "==> Rust tests"
  (cd "$ROOT_DIR/server" && cargo test)
  echo "==> Web typecheck and build"
  (cd "$ROOT_DIR/web" && npm run typecheck && npm run build)
fi

open_ssh_session

nas_ctl_ready=0
if has_nas_ctl; then
  nas_ctl_ready=1
fi

stamp="$(date +%Y%m%dT%H%M%S)"
echo "==> Backing up current NAS code to .deploy/code-before-$stamp.tgz"
ssh_nas "mkdir -p '$NAS_DIR/.deploy' && cd '$NAS_DIR' && \
  if [ -f docker-compose.yml ] || [ -d server ]; then \
    tar czf .deploy/code-before-$stamp.tgz --exclude=./data --exclude=./.env \
      --exclude=./.git --exclude=./.deploy --exclude=./backups --exclude=./@eaDir . && \
    ls -1t .deploy/code-before-*.tgz | tail -n +$((KEEP_BACKUPS + 1)) | xargs -r rm -f; \
  else \
    echo '(No existing NAS code yet; skipping code snapshot)'; \
  fi"

if [[ $skip_backup -eq 0 ]]; then
  echo "==> Backing up persistent NAS database (backup_state.sh)"
  if [[ $nas_ctl_ready -eq 1 ]]; then
    ssh_nas "sudo -n '$NAS_CTL' backup"
  elif ssh_nas "test -x '$NAS_DIR/scripts/backup_state.sh' && test -f '$NAS_DIR/.env'" 2>/dev/null; then
    ssh -tt -S "$SOCKET" "$NAS_HOST" "cd '$NAS_DIR' && sudo sh -c '. ./.env && LRCGALLERY_BACKUP_ROOT=\"\${LRCGALLERY_BACKUP_ROOT:-/volume1/docker/LRCGallery-backups}\" ./scripts/backup_state.sh'"
  else
    echo "    (First deploy or missing .env/backup_state.sh on NAS; skipping DB backup)"
  fi
fi

stream_archive() {
  if [[ $is_git -eq 1 ]]; then
    git archive --format=tar HEAD -- . ':(exclude)data' ':(exclude).env' ':(exclude).deploy.env'
  else
    COPYFILE_DISABLE=1 tar -cf - \
      --exclude='./.git' \
      --exclude='./.deploy' \
      --exclude='./.deploy.env' \
      --exclude='./data' \
      --exclude='./.env' \
      --exclude='./.env.*' \
      --exclude='./server/target' \
      --exclude='./web/node_modules' \
      --exclude='./web/dist' \
      --exclude='.DS_Store' \
      .
  fi
}

echo "==> Uploading $revision into clean staging dir"
stream_archive \
  | ssh_nas "cd '$NAS_DIR' && rm -rf .deploy/staging && mkdir -p .deploy/staging \
      && tar xf - -C .deploy/staging --no-same-owner \
      && rm -rf server web plugin scripts docs \
      && cp -a .deploy/staging/. . \
      && rm -rf .deploy/staging \
      && echo '$revision' > .deployment-revision"

echo "==> Rebuilding lrcgallery container"
if [[ $nas_ctl_ready -eq 1 ]]; then
  ssh_nas "sudo -n '$NAS_CTL' deploy"
else
  ssh -tt -S "$SOCKET" "$NAS_HOST" "cd '$NAS_DIR' && sudo sh -c '
    [ -f .env ] || { echo \"Missing $NAS_DIR/.env — copy .env.example to .env first (see docs/deployment.md).\" >&2; exit 1; }
    . ./.env && mkdir -p \"\$LRCGALLERY_DB_HOST_PATH\" \"\$LRCGALLERY_MEDIA_HOST_PATH\"
    prev_id=\"\$($DOCKER inspect --format \"{{.Image}}\" lrcgallery 2>/dev/null || true)\"
    [ -n \"\$prev_id\" ] && $DOCKER tag \"\$prev_id\" lrcgallery:rollback >/dev/null 2>&1 || true
    $COMPOSE up -d --build lrcgallery
    $DOCKER image prune -f >/dev/null 2>&1 || true
  '"
fi

if wait_healthy "Deployed $revision"; then
  exit 0
fi

echo "Container did not become healthy within 60s. Roll back with:" >&2
echo "  ./scripts/deploy.sh --rollback" >&2
echo "Or restore source tarball on NAS:" >&2
echo "  ssh $NAS_HOST 'cd $NAS_DIR && tar xzf .deploy/code-before-$stamp.tgz'" >&2
exit 1
