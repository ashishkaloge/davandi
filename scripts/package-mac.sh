#!/usr/bin/env bash
# Package the native build. No signing account, release token or publishing step.
set -euo pipefail
[[ $(uname -s) == Darwin ]]
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ && $(target/release/davandi --version) == "davandi $version" ]]
for package in apps/ui libs/ui; do
    [[ $(jq -r .version "$package/package.json") == "$version" ]]
done
name="davandi-$version-macos-$(uname -m)"
work=$(mktemp -d)
folder="$work/$name"
mkdir "$folder"
cp target/release/davandi LICENSE THIRD_PARTY.md README.md "$folder/"
python3 scripts/notices.py "$folder/NOTICES.txt"
test -s "$folder/NOTICES.txt"
codesign --force --sign - --identifier davandi "$folder/davandi"
codesign --verify --strict "$folder/davandi"
[[ $(lipo -archs "$folder/davandi") == "$(uname -m)" ]]

mkdir -p target/dist
COPYFILE_DISABLE=1 tar -czf "target/dist/$name.tar.gz" -C "$work" "$name"
shasum -a 256 "target/dist/$name.tar.gz"
