#!/bin/sh
# Builds the site for GitHub Pages. Needs Rust with the wasm32-unknown-unknown target, and Trunk.
set -eu
cd "$(dirname "$0")/.."
trunk build --release
cd dist
# Pages only serves files. Give each page a real file so that it answers 200,
# and let 404.html start the app for the rest, such as /details/projects/<id>.
for page in projects skills experience about contact chat; do
  mkdir -p "$page"
  cp index.html "$page/index.html"
done
cp index.html 404.html
