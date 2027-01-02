#!/usr/bin/env bash
# Run a packaged copy only on an empty hosted Mac, never against a user's Keychain.
set -euo pipefail
[[ ${GITHUB_ACTIONS:-} == true && ${RUNNER_ENVIRONMENT:-} == github-hosted && ${RUNNER_OS:-} == macOS ]]
export DAVANDI_DATA_DIR
DAVANDI_DATA_DIR=$(mktemp -d "$RUNNER_TEMP/davandi-smoke.XXXXXXXX")
if [[ ${DAVANDI_UPGRADE_TEST:-} == 1 ]]; then
    DAVANDI_DATA_DIR="$RUNNER_TEMP/davandi-upgrade"
    test -s "$DAVANDI_DATA_DIR/davandi.db"
    [[ $(sqlite3 "$DAVANDI_DATA_DIR/davandi.db" "SELECT value FROM meta WHERE key='running_version'") == 0.9.0 ]]
fi
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
[[ -n $version && $(davandi --version) == "davandi $version" ]]
[[ $(lipo -archs "$(command -v davandi)") == "$(uname -m)" ]]
codesign --verify "$(command -v davandi)"

# Use the default port and a fresh database. Don't open a browser on the runner.
davandi --no-open &
pid=$!
trap 'kill -TERM "$pid" 2>/dev/null || true' EXIT
url=http://127.0.0.1:4747
curl -fsS --retry 10 --retry-connrefused --retry-delay 1 "$url/api/status" > "$RUNNER_TEMP/status.json"
kill -0 "$pid"
jq -e --arg version "$version" --arg dir "$DAVANDI_DATA_DIR" \
    '.version == $version and .data_dir == $dir and .has_key == false and .youtube.connected == false and .keychain_blocked == []' \
    "$RUNNER_TEMP/status.json"
curl -fsSL "$url/" > "$RUNNER_TEMP/dashboard.html"
grep -Fq '<title>Davandi</title>' "$RUNNER_TEMP/dashboard.html"
test -s "$DAVANDI_DATA_DIR/davandi.db"
kill -TERM "$pid"
wait "$pid" || [[ $? == 143 ]]
trap - EXIT
[[ $(sqlite3 "$DAVANDI_DATA_DIR/davandi.db" "SELECT value FROM meta WHERE key='running_version'") == "$version" ]]
[[ $(sqlite3 "$DAVANDI_DATA_DIR/davandi.db" "SELECT count(*) FROM meta WHERE key IN ('last_try','youtube_last_try')") == 0 ]]
# --no-open must leave review for the user on upgrade and never request it on a fresh install.
pending=$(sqlite3 "$DAVANDI_DATA_DIR/davandi.db" "SELECT value FROM meta WHERE key='keychain_review_version'")
if [[ ${DAVANDI_UPGRADE_TEST:-} == 1 ]]; then
    [[ $pending == "$version" ]]
    [[ $(sqlite3 "$DAVANDI_DATA_DIR/davandi.db" "SELECT value FROM meta WHERE key='upgrade_fixture'") == kept ]]
    echo "Preserved the previous installation's data on $(uname -m)."
else
    [[ -z $pending ]]
fi
echo "Davandi $version started on $(uname -m) and served the dashboard and status API."
