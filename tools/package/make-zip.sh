#!/bin/bash
# Builds the Windows program and puts it in a zip with its notes.
# Usage: tools/package/make-zip.sh OUTPUT_FOLDER
set -euo pipefail
cd "$(dirname "$0")/../.."
out=${1:?"where should the zip go?"}
target=x86_64-pc-windows-gnu
cargo build --release --locked --target $target -p typing-test -p controller
built=$(cargo metadata --format-version 1 --no-deps | jq -r .target_directory)/$target/release
name="Controller app"
work=$(mktemp -d)
mkdir "$work/$name"
cp "$built/controller.exe" "$work/$name/$name.exe"
cp "$built/typing-test.exe" "$work/$name/Controller typing test.exe"
sed 's/$/\r/' tools/package/read-me-first.txt > "$work/$name/READ ME FIRST.txt"
sed 's/$/\r/' tools/package/typing-test.txt > "$work/$name/About the typing test.txt"
sed 's/$/\r/' apps/controller/src/buttons.txt > "$work/$name/What the buttons do.txt"
python3 -I tools/package/licences.py > "$work/$name/LICENCES.txt"
(cd "$work" && zip -qr9 "controller-app.zip" "$name")
mkdir -p "$out"
cp "$work/controller-app.zip" "$out/"
ls -l "$out/controller-app.zip"
