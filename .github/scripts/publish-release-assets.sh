#!/usr/bin/env bash
# Publish release assets safely: creates a draft release, uploads assets one
# at a time with retries, verifies sizes, then publishes the release.
#
# One-by-one upload is deliberate: uploading 20 ISOs in parallel with
# softprops/action-gh-release made the GitHub-hosted runner shut down in the
# middle of the upload and left a draft release with only SHA256SUMS.
#
# Usage: publish-release-assets.sh <staging-dir> <tag> <title>
#
# Expected files in staging-dir: *.iso, SHA256SUMS, RELEASE_NOTES.md
# Environment: GH_TOKEN (or GITHUB_TOKEN), GITHUB_REPOSITORY, optional GITHUB_SHA
set -euo pipefail

if [ "$#" -ne 3 ]; then
  echo "Usage: $0 <staging-dir> <tag> <title>" >&2
  exit 2
fi

STAGING="$1"
TAG="$2"
TITLE="$3"

: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"
: "${GH_TOKEN:=${GITHUB_TOKEN:-}}"
if [ -z "$GH_TOKEN" ]; then
  echo "ERROR: GH_TOKEN or GITHUB_TOKEN must be set." >&2
  exit 1
fi
export GH_TOKEN
REPO="$GITHUB_REPOSITORY"
API="repos/$REPO"
NOTES="$STAGING/RELEASE_NOTES.md"

for tool in gh jq curl; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "ERROR: '$tool' is required." >&2
    exit 1
  fi
done

for required in "$STAGING/SHA256SUMS" "$NOTES"; do
  if [ ! -s "$required" ]; then
    echo "ERROR: '$required' is missing or empty." >&2
    exit 1
  fi
done

shopt -s nullglob
assets=( "$STAGING"/*.iso "$STAGING"/SHA256SUMS )
if [ "${#assets[@]}" -eq 0 ] || [ ! -e "$STAGING/SHA256SUMS" ]; then
  echo "ERROR: no ISO or SHA256SUMS found in '$STAGING'." >&2
  exit 1
fi

# A previous interrupted run can leave a draft release for the same tag.
# Remove only drafts; never overwrite an already published release.
releases_json="$(gh api "$API/releases?per_page=100")"
existing="$(printf '%s' "$releases_json" | jq -r --arg tag "$TAG" '
  .[] | select(.tag_name == $tag) | "\(.id) \(.draft)"' | head -n 1)"
if [ -n "$existing" ]; then
  old_id="${existing%% *}"
  old_draft="${existing##* }"
  if [ "$old_draft" != "true" ]; then
    echo "ERROR: release $TAG is already published (id $old_id). Delete it first to republish." >&2
    exit 1
  fi
  echo "Deleting old draft release $TAG (id $old_id)."
  gh api --method DELETE "$API/releases/$old_id" >/dev/null
fi

target="${GITHUB_SHA:-main}"
jq -n --arg tag "$TAG" --arg title "$TITLE" --rawfile body "$NOTES" --arg target "$target" \
  '{tag_name: $tag, target_commitish: $target, name: $title, body: $body, draft: true, prerelease: false}' \
  > "$STAGING/.release.json"
gh api --method POST "$API/releases" --input "$STAGING/.release.json" >/dev/null

release_id="$(gh api "$API/releases?per_page=100" | jq -r --arg tag "$TAG" '
  .[] | select(.tag_name == $tag and .draft == true) | .id' | head -n 1)"
if [ -z "$release_id" ]; then
  echo "ERROR: could not find the new draft release for $TAG." >&2
  exit 1
fi
echo "Created draft release $TAG (id $release_id)."

list_assets() {
  gh api "$API/releases/$release_id/assets?per_page=100" | jq -r '.[] | "\(.id) \(.name) \(.size)"'
}

asset_state() {
  # Prints "<size>" if the named asset exists, otherwise nothing.
  list_assets | awk -v n="$1" '$2 == n { print $3; exit }'
}

asset_id() {
  list_assets | awk -v n="$1" '$2 == n { print $1; exit }'
}

upload_asset() {
  local file="$1" name="$2"
  curl -fsS --connect-timeout 30 --speed-time 180 --speed-limit 1024 \
    -X POST \
    -H "Authorization: Bearer $GH_TOKEN" \
    -H "Accept: application/vnd.github+json" \
    -H "X-GitHub-Api-Version: 2022-11-28" \
    -H "Content-Type: application/octet-stream" \
    -T "$file" \
    "https://uploads.github.com/repos/$REPO/releases/$release_id/assets?name=$name" \
    >/dev/null
}

for asset in "${assets[@]}"; do
  name="${asset##*/}"
  size="$(stat -c '%s' "$asset")"
  remote_size="$(asset_state "$name")"
  if [ "$remote_size" = "$size" ]; then
    echo "Already uploaded: $name ($size bytes)"
    continue
  fi
  if [ -n "$remote_size" ]; then
    echo "Removing incomplete asset $name (remote $remote_size bytes, local $size bytes)."
    gh api --method DELETE "$API/releases/$release_id/assets/$(asset_id "$name")" >/dev/null
  fi

  ok=0
  for attempt in 1 2 3 4; do
    echo "Uploading $name ($size bytes), attempt $attempt/4..."
    if upload_asset "$asset" "$name"; then
      ok=1
      break
    fi
    echo "WARNING: upload of $name failed, retrying after a pause." >&2
    sleep $((attempt * 15))
  done
  if [ "$ok" -ne 1 ]; then
    echo "ERROR: could not upload $name after 4 attempts. Draft release $release_id is kept for inspection." >&2
    exit 1
  fi
done

# Verify every file is present with the same size before publishing.
state="$(list_assets)"
missing=0
for asset in "${assets[@]}"; do
  name="${asset##*/}"
  size="$(stat -c '%s' "$asset")"
  remote_size="$(printf '%s\n' "$state" | awk -v n="$name" '$2 == n { print $3; exit }')"
  if [ "$remote_size" != "$size" ]; then
    echo "ERROR: asset '$name' is missing or has the wrong size (remote '${remote_size:-missing}', local $size)." >&2
    missing=1
  fi
done
if [ "$missing" -ne 0 ]; then
  echo "ERROR: draft release $release_id was not published." >&2
  exit 1
fi

gh api --method PATCH "$API/releases/$release_id" \
  -f name="$TITLE" -f make_latest=true -F draft=false >/dev/null

published="$(gh api "$API/releases/$release_id" | jq -r '.draft')"
if [ "$published" != "false" ]; then
  echo "ERROR: release $TAG (id $release_id) is still a draft." >&2
  exit 1
fi
rm -f "$STAGING/.release.json"
echo "Release $TAG published with ${#assets[@]} asset(s):"
printf '  - %s\n' "${assets[@]##*/}"
