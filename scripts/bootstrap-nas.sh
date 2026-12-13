#!/usr/bin/env bash
# One-time interactive NAS bootstrap for LRCGallery (run from your local terminal).
# Sets up SSH key auth to your NAS host, host directories, .env, and
# /usr/local/sbin/lrcgallery-nas-ctl so automated deploys run with zero prompts.
set -euo pipefail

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
NAS_IP="${NAS_HOST#*@}"
NAS_USER="${NAS_HOST%@*}"
NAS_DIR="${LRCGALLERY_NAS_DIR:-/volume1/docker/LRCGallery}"
STATE_DIR="${LRCGALLERY_STATE_DIR:-/volume1/docker/LRCGallery-state}"
BACKUP_ROOT="${LRCGALLERY_BACKUP_ROOT:-/volume1/docker/LRCGallery-backups}"
KEY_PATH="${LRCGALLERY_SSH_KEY:-$HOME/.ssh/id_ed25519_nas}"

echo "==> Checking SSH key authentication to $NAS_HOST"
if ssh -o BatchMode=yes -o ConnectTimeout=5 "$NAS_HOST" true 2>/dev/null; then
  echo "    Passwordless SSH already working."
else
  mkdir -p "$HOME/.ssh"
  chmod 700 "$HOME/.ssh"

  if [[ ! -f "$KEY_PATH" ]]; then
    echo "==> Generating dedicated SSH key: $KEY_PATH"
    ssh-keygen -t ed25519 -N "" -f "$KEY_PATH" -C "synology-nas-deploy"
  fi

  touch "$HOME/.ssh/config"
  chmod 600 "$HOME/.ssh/config"
  if ! grep -Eq "^[[:space:]]*Host[[:space:]]+$NAS_IP([[:space:]]|$)" "$HOME/.ssh/config"; then
    echo "==> Adding Host $NAS_IP entry to ~/.ssh/config"
    cat >> "$HOME/.ssh/config" <<EOF

Host $NAS_IP
    User $NAS_USER
    IdentityFile $KEY_PATH
    IdentitiesOnly yes
EOF
  fi

  echo "==> Installing public key on $NAS_HOST (enter your NAS password when prompted)"
  ssh-copy-id -i "${KEY_PATH}.pub" "$NAS_HOST"

  echo "==> Fixing DSM ~/.ssh directory permissions (may prompt once more if needed)"
  ssh "$NAS_HOST" 'chmod 755 ~ && chmod 700 ~/.ssh && chmod 600 ~/.ssh/authorized_keys'

  echo "==> Verifying passwordless SSH"
  ssh -o BatchMode=yes -o ConnectTimeout=5 "$NAS_HOST" echo "SSH key auth OK"
fi

echo "==> Uploading nas-ctl.sh helper"
scp -q "$ROOT_DIR/scripts/nas-ctl.sh" "$NAS_HOST:/tmp/lrcgallery-nas-ctl.sh"

echo "==> Creating NAS folders, .env, and /usr/local/sbin/lrcgallery-nas-ctl (enter sudo password once)"
ssh -t "$NAS_HOST" "
  set -e
  sudo mkdir -p '$NAS_DIR' '$STATE_DIR/db' '$STATE_DIR/media' '$BACKUP_ROOT' /usr/local/sbin &&
  sudo chown -R '$NAS_USER:users' '$NAS_DIR' '$STATE_DIR' '$BACKUP_ROOT' &&
  if [ ! -f '$NAS_DIR/.env' ]; then
    token=\$(openssl rand -hex 32 2>/dev/null || python3 -c 'import secrets; print(secrets.token_hex(32))')
    cat > '$NAS_DIR/.env' <<ENVEOF
LRCGALLERY_PORT=8090
LRCGALLERY_DB_HOST_PATH=$STATE_DIR/db
LRCGALLERY_MEDIA_HOST_PATH=$STATE_DIR/media
LRCGALLERY_BACKUP_ROOT=$BACKUP_ROOT
TZ=UTC
SYNC_TOKEN=\$token
BACK_SYNC_ENABLED=false
INGEST_WORKERS=2
MAX_UPLOAD_MB=64
BACKUP_RETENTION_DAYS=14
RUST_LOG=lrcgallery_server=info,tower_http=info
ENVEOF
    chmod 600 '$NAS_DIR/.env'
    echo 'Created $NAS_DIR/.env with fresh SYNC_TOKEN'
  else
    echo 'Keeping existing $NAS_DIR/.env'
  fi &&
  sudo install -o root -g root -m 750 /tmp/lrcgallery-nas-ctl.sh /usr/local/sbin/lrcgallery-nas-ctl &&
  rm -f /tmp/lrcgallery-nas-ctl.sh &&
  echo '$NAS_USER ALL=(root) NOPASSWD: /usr/local/sbin/lrcgallery-nas-ctl' | sudo tee /etc/sudoers.d/lrcgallery >/dev/null &&
  sudo chmod 440 /etc/sudoers.d/lrcgallery &&
  (sudo -n /usr/local/sbin/lrcgallery-nas-ctl 2>&1 || true) | sed -n '1p'
"

echo ""
echo "Bootstrap complete! Now run:"
echo "  cd \"$ROOT_DIR\" && ./scripts/deploy.sh --allow-dirty"
