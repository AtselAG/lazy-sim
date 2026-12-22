#!/bin/sh
# Puts dist/site on the gh-pages branch, which GitHub serves at https://atselag.github.io/lazy-sim/
# Run node tools/build.mjs first. The branch keeps a single commit: the built page is 18 MB.
set -e
cd "$(dirname "$0")/.."
[ -f dist/site/index.html ] || { echo "Primero: node tools/build.mjs"; exit 1; }
url=$(git remote get-url origin); name=$(git config user.name); mail=$(git config user.email); rev=$(git rev-parse --short HEAD)
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
cp dist/site/* "$tmp"; touch "$tmp/.nojekyll"
cd "$tmp"
git init -q -b gh-pages
git add -A
git -c user.name="$name" -c user.email="$mail" commit -qm "Lazy Sim $rev"
git push -f "$url" gh-pages
