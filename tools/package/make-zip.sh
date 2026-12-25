#!/bin/bash
# Builds the Windows program and puts it in a zip with its notes.
# Usage: tools/package/make-zip.sh OUTPUT_FOLDER
set -euo pipefail
cd "$(dirname "$0")/../.."
out=${1:?"where should the zip go?"}
target=x86_64-pc-windows-gnu
cargo build --release --locked --target $target -p typing-test
built=$(cargo metadata --format-version 1 --no-deps | jq -r .target_directory)/$target/release/typing-test.exe
name="Controller typing test"
work=$(mktemp -d)
mkdir "$work/$name"
cp "$built" "$work/$name/$name.exe"
sed 's/$/\r/' tools/package/read-me-first.txt > "$work/$name/READ ME FIRST.txt"
python3 -I tools/package/licences.py > "$work/$name/LICENCES.txt"
(cd "$work" && zip -qr9 "controller-typing-test.zip" "$name")
mkdir -p "$out"
cp "$work/controller-typing-test.zip" "$out/"
ls -l "$out/controller-typing-test.zip"
