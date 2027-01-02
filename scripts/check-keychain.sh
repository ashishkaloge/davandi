#!/usr/bin/env bash
# Run after npm run release. Only the test executables access the synthetic item.
set -euo pipefail
[[ ${GITHUB_ACTIONS:-} == true && ${RUNNER_ENVIRONMENT:-} == github-hosted && ${RUNNER_OS:-} == macOS ]] || exit 1
result="Keychain upgrade test failed."
trap 'echo "$result" | tee -a "$GITHUB_STEP_SUMMARY"' EXIT
work=$(mktemp -d "$RUNNER_TEMP/davandi-keychain.XXXXXXXX")

build() {
    local binary
    binary=$(cargo test --release --locked -p davandi --bin davandi --no-run --message-format=json |
        jq -er 'select(.reason == "compiler-artifact" and .target.name == "davandi" and .executable) | .executable')
    mkdir "$work/$1"
    cp "$binary" "$work/$1/davandi"
    codesign --force --sign - --identifier davandi "$work/$1/davandi"
    codesign --verify "$work/$1/davandi"
    codesign -dv --verbose=4 "$work/$1/davandi" 2>&1 | sed -n 's/^CDHash=//p' > "$work/$1/hash"
}

unset DAVANDI_PROBE_UPDATE
build old
DAVANDI_PROBE_UPDATE=1 build new
[[ -s $work/old/hash && -s $work/new/hash && $(<"$work/old/hash") != "$(<"$work/new/hash")" ]]
export DAVANDI_PROBE_ID
DAVANDI_PROBE_ID=$(uuidgen | tr -d '-')

# Keep the synthetic value in its own unlocked keychain on this disposable runner.
chain="$work/test.keychain-db"
security create-keychain -p "" "$chain"
security unlock-keychain -p "" "$chain"
security list-keychains -d user -s "$chain"
security default-keychain -d user -s "$chain"

probe() {
    DAVANDI_PROBE_DB="$work/upgrade.db" DAVANDI_PROBE_STEP=$2 \
        "$work/$1/davandi" --ignored --exact key::tests::keychain_upgrade --nocapture
}

probe old save
probe old read
status=0
output=$(probe new new-upgrade) || status=$?
printf '%s\n' "$output"
# A fresh process must still read the original value even if macOS blocked the update.
probe old cleanup
[[ $status == 0 ]]
[[ $output == *"Recognised the same-version rebuild once."* ]]
# Distinguish a cross-build access restriction from a broken Keychain on the new build.
DAVANDI_PROBE_ID=$(uuidgen | tr -d '-')
probe new new-save
probe new new-cleanup
case "$output" in
    *"Keychain fixture verified"*) result="The updated ad hoc build read the saved test item without a prompt." ;;
    *"Keychain read blocked with prompts disabled. Recovery offered."*)
        result="Both builds read their own items silently. The update recognised blocked access without a prompt and offered manual recovery. The old item survived. Interactive consent requires a person."
        ;;
    *) exit 1 ;;
esac
