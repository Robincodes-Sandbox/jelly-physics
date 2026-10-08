#!/bin/bash
# A viewer for each branch, as committed: public/b/<branch>/ holds that branch's public/index.html and public/viewer/
# taken from git (the wasm builds are committed), with build.txt naming its commit and the session notes linked back
# to the one public/notes/. public/b/index.html lists them. The working copy's own build stays at public/viewer/.
# usage: tools/branch-viewers.sh [branch ...]   (no branch: every local branch)
cd "$(dirname "$0")/.." || exit 1
set -o pipefail
branches=("$@")
if [ ${#branches[@]} -eq 0 ]; then
  while read -r r; do branches+=("$r"); done < <(git for-each-ref --format='%(refname:short)' refs/heads)
fi
mkdir -p public/b
for b in "${branches[@]}"; do
  dir="public/b/${b//\//-}"
  if ! git cat-file -e "$b:public/viewer/viewer.js" 2>/dev/null; then echo "$b: no viewer committed, skipped"; continue; fi
  rm -rf "$dir" && mkdir -p "$dir"
  git archive "$b" public/index.html public/viewer | tar -x -C "$dir" --strip-components 1 || exit 1
  ln -s ../../notes "$dir/notes"
  echo "$(git rev-parse --short "$b") $(git log -1 --format=%ct "$b")" > "$dir/viewer/build.txt"
  echo "$b: $(git log -1 --format='%h %s' "$b" | cut -c1-90)"
done
{
  echo '<!doctype html><meta charset="utf-8"><title>jelly physics v4: branches</title>'
  echo '<style>body{font:13px/1.6 ui-monospace,monospace;background:#111;color:#ccc;margin:24px}a{color:#9cf}td{padding:2px 14px 2px 0;vertical-align:top}</style>'
  echo '<p><a href="/">working copy</a> ('"$(git branch --show-current)"', the build in public/viewer/)</p><table>'
  for d in public/b/*/; do
    b=$(basename "$d"); ref=$(git for-each-ref --format='%(refname:short)' refs/heads | while read -r r; do [ "${r//\//-}" = "$b" ] && echo "$r"; done)
    [ -z "$ref" ] && { rm -rf "$d"; continue; }
    echo "<tr><td><a href=\"$b/\">$ref</a></td><td>$(git log -1 --format='%h %cd' --date=format:'%Y-%m-%d %H:%M' "$ref")</td><td>$(git log -1 --format=%s "$ref" | cut -c1-100 | sed 's/&/\&amp;/g;s/</\&lt;/g')</td></tr>"
  done
  echo '</table>'
} > public/b/index.html
