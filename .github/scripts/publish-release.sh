#!/usr/bin/env bash
# Publish the artifacts staged by the build-iso.yml "release" job as a GitHub
# Release. Idempotent: re-running a matrix build for the same tag updates the
# existing release instead of failing.
#
# Usage: publish-release.sh <staging-dir> <tag> <prerelease: true|false>
#
# Environment:
#   GH_TOKEN / GITHUB_TOKEN  token with contents: write (the workflow passes it)
#   GITHUB_REPOSITORY        owner/repo (the workflow passes it)
set -euo pipefail

usage() {
  echo "Usage: $0 <staging-dir> <tag> <prerelease: true|false>" >&2
  echo "Example: $0 staging v2.0.0 true" >&2
  exit 2
}

[ "$#" -eq 3 ] || usage
STAGING="$1"
TAG="$2"
PRERELEASE="$3"

if [ ! -d "$STAGING" ]; then
  echo "ERROR: staging directory '$STAGING' does not exist." >&2
  exit 1
fi

case "$PRERELEASE" in
  true|false) ;;
  *)
    echo "ERROR: prerelease must be 'true' or 'false' (got '$PRERELEASE')." >&2
    exit 2
    ;;
esac

: "${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is not set}"
if [ -z "${GH_TOKEN:-}" ] && [ -z "${GITHUB_TOKEN:-}" ]; then
  echo "ERROR: GH_TOKEN or GITHUB_TOKEN must be set." >&2
  exit 1
fi
export GH_TOKEN="${GH_TOKEN:-${GITHUB_TOKEN:-}}"

if ! command -v gh >/dev/null 2>&1; then
  echo "ERROR: the GitHub CLI (gh) is required." >&2
  exit 1
fi

# Per-build checksum lists come out of the matrix jobs as
# SHA256SUMS.<arch>-<EDITION>; merge them into the single list that ships with
# the release.
shopt -s nullglob
checksum_parts=( "$STAGING"/SHA256SUMS.* )
if [ "${#checksum_parts[@]}" -gt 0 ]; then
  cat "${checksum_parts[@]}" > "$STAGING/SHA256SUMS"
  rm -f "${checksum_parts[@]}"
fi

assets=( "$STAGING"/*.iso "$STAGING"/*.iso.part-* "$STAGING/SHA256SUMS" )
if [ "${#assets[@]}" -eq 0 ]; then
  echo "ERROR: no ISO, ISO parts or SHA256SUMS found in '$STAGING'." >&2
  ls -l "$STAGING" >&2 || true
  exit 1
fi

# Keep the release body consistent between the two publishing workflows:
# release notes first, then the checksum list in a fenced block.
NOTES="$STAGING/RELEASE_NOTES.md"
if [ -f "RELEASE_NOTES.md" ]; then
  cp "RELEASE_NOTES.md" "$NOTES"
else
  {
    echo "# AetherOS ${TAG}"
    echo
    echo "Live ISO images and checksums for AetherOS ${TAG}."
  } > "$NOTES"
fi
if [ -s "$STAGING/SHA256SUMS" ]; then
  {
    echo
    echo "## SHA256 Checksums"
    echo
    echo '```'
    cat "$STAGING/SHA256SUMS"
    echo '```'
  } >> "$NOTES"
fi

TITLE="AetherOS ${TAG#v}"
echo "Publishing $TAG ($TITLE) to $GITHUB_REPOSITORY with ${#assets[@]} asset(s):"
printf '  - %s\n' "${assets[@]##*/}"

if gh release view "$TAG" --repo "$GITHUB_REPOSITORY" >/dev/null 2>&1; then
  echo "Release $TAG already exists; updating notes and assets."
  gh release edit "$TAG" --repo "$GITHUB_REPOSITORY" \
    --title "$TITLE" --notes-file "$NOTES"
  if [ "$PRERELEASE" = true ]; then
    gh release edit "$TAG" --repo "$GITHUB_REPOSITORY" --prerelease
  else
    gh release edit "$TAG" --repo "$GITHUB_REPOSITORY" --prerelease=false
  fi
  gh release upload "$TAG" "${assets[@]}" --repo "$GITHUB_REPOSITORY" --clobber
else
  create_args=(
    "$TAG"
    --repo "$GITHUB_REPOSITORY"
    --title "$TITLE"
    --notes-file "$NOTES"
  )
  if [ -n "${GITHUB_SHA:-}" ]; then
    create_args+=( --target "$GITHUB_SHA" )
  fi
  if [ "$PRERELEASE" = true ]; then
    create_args+=( --prerelease )
  else
    create_args+=( --latest )
  fi
  gh release create "${create_args[@]}" "${assets[@]}"
fi

# Fail loudly instead of reporting success for a partial upload.
published="$(gh release view "$TAG" --repo "$GITHUB_REPOSITORY" --json assets --jq '.assets[].name')"
missing=0
for asset in "${assets[@]}"; do
  name="${asset##*/}"
  if ! printf '%s\n' "$published" | grep -Fxq "$name"; then
    echo "ERROR: asset '$name' is missing from release $TAG." >&2
    missing=1
  fi
done
if [ "$missing" -ne 0 ]; then
  exit 1
fi

echo "Release $TAG published with ${#assets[@]} asset(s):"
while IFS= read -r name; do
  [ -n "$name" ] && echo "  - $name"
done <<< "$published"
