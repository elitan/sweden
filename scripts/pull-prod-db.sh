#!/usr/bin/env bash
set -euo pipefail

# Pulls a fresh, consistent SQLite snapshot (VACUUM INTO) from production on Frost
# into this worktree's local data/dev.db.

FROST_URL="${FROST_URL:-https://frost.j4.se}"
FROST_TOKEN_FILE="${FROST_TOKEN_FILE:-$HOME/.frost}"
FROST_SERVICE_ID="${FROST_SERVICE_ID:-svc_ekxawv8xmk7lxaz8quo9}"
PROD_URL="${PROD_URL:-https://regeringskollen.apps.j4.se}"
TARGET_DB="${TARGET_DB:-data/dev.db}"

if [[ ! -f .env && -f .env.example ]]; then
  cp .env.example .env
fi

if [[ ! -f "$FROST_TOKEN_FILE" ]]; then
  echo "error: Frost API token not found at $FROST_TOKEN_FILE" >&2
  exit 1
fi

FROST_TOKEN="$(tr -d '\r\n' < "$FROST_TOKEN_FILE")"
if [[ -z "$FROST_TOKEN" ]]; then
  echo "error: Frost API token file $FROST_TOKEN_FILE is empty" >&2
  exit 1
fi

SERVICE_JSON="$(curl -fsS -H "X-Frost-Token: $FROST_TOKEN" "$FROST_URL/api/services/$FROST_SERVICE_ID")"

ADMIN_TOKEN="$(printf '%s' "$SERVICE_JSON" | python3 -c '
import json, sys
svc = json.load(sys.stdin)
for raw in (svc.get("envVars"), (svc.get("latestDeployment") or {}).get("envVarsSnapshot")):
    if not raw:
        continue
    items = json.loads(raw) if isinstance(raw, str) else raw
    for item in items:
        if item.get("key") == "ADMIN_TOKEN" and item.get("value"):
            print(item["value"])
            sys.exit(0)
sys.exit(1)
')" || {
  echo "error: ADMIN_TOKEN not found on Frost service $FROST_SERVICE_ID" >&2
  exit 1
}

echo "Creating consistent production snapshot on $PROD_URL..."
BACKUP_JSON="$(curl -fsS -X POST \
  -H "Authorization: Bearer $ADMIN_TOKEN" \
  "$PROD_URL/_admin/api/backups/run")"

BACKUP_ID="$(printf '%s' "$BACKUP_JSON" | python3 -c 'import json, sys; print(json.load(sys.stdin)["id"])')"
BACKUP_BYTES="$(printf '%s' "$BACKUP_JSON" | python3 -c 'import json, sys; print(json.load(sys.stdin).get("sizeBytes", 0))')"

mkdir -p "$(dirname "$TARGET_DB")"
TMP_DB="${TARGET_DB}.tmp.$$"
trap 'rm -f "$TMP_DB"' EXIT

echo "Downloading snapshot #$BACKUP_ID ($BACKUP_BYTES bytes) -> $TARGET_DB..."
curl -fsS \
  -H "Authorization: Bearer $ADMIN_TOKEN" \
  -o "$TMP_DB" \
  "$PROD_URL/_admin/api/backups/$BACKUP_ID/download"

# Verify SQLite magic header before replacing local DB
python3 - "$TMP_DB" <<'PY'
import sys
with open(sys.argv[1], "rb") as f:
    header = f.read(16)
if header != b"SQLite format 3\x00":
    print("error: downloaded file is not a valid SQLite database", file=sys.stderr)
    sys.exit(1)
PY

rm -f "${TARGET_DB}-wal" "${TARGET_DB}-shm"
mv "$TMP_DB" "$TARGET_DB"
trap - EXIT

echo "Ready: $TARGET_DB updated from production snapshot #$BACKUP_ID."
