#!/bin/sh
# Keeps the views and clones of a repo in a CSV file.
set -eu
file="traffic-$(echo "$1" | tr / -).csv"
touch "$file"
cp "$file" "$file.new"
for what in views clones; do
  gh api "repos/$1/traffic/$what" \
    --jq ".$what[] | [.timestamp[:10], \"$what\", .count, .uniques] | @csv" \
    >> "$file.new"
done
# When a day comes twice, its latest line is the complete one.
awk -F, '{ day[$1 FS $2] = $0 } END { for (d in day) print day[d] }' \
  "$file.new" | sort > "$file.tmp"
mv "$file.tmp" "$file"
rm "$file.new"
