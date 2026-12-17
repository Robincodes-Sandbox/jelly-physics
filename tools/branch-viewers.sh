#!/bin/bash
# A viewer for each branch at public/b/<branch>/ (ignored), listed at public/b/index.html; the working copy's own
# build stays at public/viewer/. By default a branch's viewer is its committed public/index.html and public/viewer/
# (the wasm builds are committed), and public/demo/ where the branch has one, at /b/<branch>/demo/. With --build, the branch is checked out detached in /tmp/pg4-view-<branch>, its
# target/ linked to target/branches/<branch>/ here so rebuilds are incremental, and built there with its own
# tools/build-web.sh --single (no threaded CPU build): for parked branches that never committed a build. A branch
# that fails to build gets its committed viewer.
# Each viewer gets docs/branches.md's notes for its branch, from the working copy, at the bottom of the page.
# usage: tools/branch-viewers.sh [--build] [branch ...]   (no branch: every local branch)
cd "$(dirname "$0")/.." || exit 1
here=$PWD
set -o pipefail
build=0
[ "$1" = "--build" ] && { build=1; shift; }
branches=("$@")
if [ ${#branches[@]} -eq 0 ]; then
  while read -r r; do branches+=("$r"); done < <(git for-each-ref --format='%(refname:short)' refs/heads)
fi
# Served without its closing slash (/b/x), a page's relative paths would resolve one level up, where Caddy's
# fallback answers every miss with the working copy's page. Each page here sends itself to the slashed address first.
SLASH='<script>if(!location.pathname.endsWith("/"))location.replace(location.pathname+"/"+location.search+location.hash)</script>'
slash() { [ -f "$1" ] && python3 - "$1" "$SLASH" <<'PY'
import sys
p, tag = sys.argv[1], sys.argv[2]
s = open(p).read()
if tag not in s:
    i = s.find('\n') + 1 if s.lower().startswith('<!doctype') else 0
    s = s[:i] + tag + '\n' + s[i:]
# The info panel's report, cases and compare are the working copy's harness pages; a branch has none of its own.
for d in ('report', 'cases', 'compare'):
    s = s.replace(f'href="{d}/"', f'href="/{d}/"')
open(p, 'w').write(s)
PY
}
mkdir -p public/b
for b in "${branches[@]}"; do
  slug=${b//\//-}
  dir="public/b/$slug"
  if ! git cat-file -e "$b:public/viewer/viewer.js" 2>/dev/null; then echo "$b: no viewer on the branch, skipped"; continue; fi
  if [ $build = 1 ]; then
    wt="/tmp/pg4-view-$slug"
    # The scratch checkout's own build rewrites the tracked wasm; a plain checkout would refuse the next build.
    if [ -d "$wt" ]; then git -C "$wt" checkout -q -f --detach "$b" || exit 1
    else git worktree add -q --detach "$wt" "$b" || exit 1; fi
    mkdir -p "target/branches/$slug"
    [ -e "$wt/target" ] || ln -s "$here/target/branches/$slug" "$wt/target"
  fi
  if [ $build = 1 ] && (cd "$wt" && tools/build-web.sh --single); then
    rm -rf "$dir" && mkdir -p "$dir"
    cp "$wt/public/index.html" "$dir/" && cp -R "$wt/public/viewer" "$dir/"
    [ -d "$wt/public/demo" ] && cp -R "$wt/public/demo" "$dir/"
    stamp="$(git rev-parse --short "$b") built"
  else
    [ $build = 1 ] && echo "$b: build failed, the committed viewer instead"
    rm -rf "$dir" && mkdir -p "$dir"
    demo=; git cat-file -e "$b:public/demo" 2>/dev/null && demo=public/demo
    git archive "$b" public/index.html public/viewer $demo | tar -x -C "$dir" --strip-components 1 || exit 1
    stamp="$(git rev-parse --short "$b") committed"
  fi
  if git cat-file -e "$b:public/game/index.html" 2>/dev/null; then
    git archive "$b" public/game | tar -x -C "$dir" --strip-components 1 || exit 1
  fi
  ln -s ../../notes "$dir/notes"
  echo "$stamp $(date +%s)" > "$dir/viewer/build.txt"
  python3 tools/branch-notes.py "$b" "$dir" || exit 1
  slash "$dir/index.html"; slash "$dir/demo/index.html"
  echo "$b: $stamp, $(git log -1 --format=%s "$b" | cut -c1-80)"
done
{
  echo '<!doctype html><meta charset="utf-8"><title>jelly physics v4: branches</title>'
  echo "$SLASH"
  echo '<style>body{font:12px/1.6 ui-monospace,Menlo,monospace;background:#121316;color:#c9cbd0;margin:20px}a{color:#9fb6c8}td{padding:2px 14px 2px 0;vertical-align:top}.dim{color:#6c6f77}.hot{color:#e8894a}</style>'
  echo "<p><a href=\"/\">working copy</a> <span class=\"dim\">$(git branch --show-current), the build in public/viewer/</span></p><table>"
  for d in public/b/*/; do
    d=${d%/}
    # A link here is someone's own (a worktree served live): unlink it, never rm -rf through it (it emptied a worktree).
    [ -L "$d" ] && { rm "$d"; continue; }
    slug=$(basename "$d")
    ref=$(git for-each-ref --format='%(refname:short)' refs/heads | while read -r r; do [ "${r//\//-}" = "$slug" ] && echo "$r"; done)
    [ -z "$ref" ] && { rm -rf "$d"; continue; }
    # The commit the viewer was made from, and a warning when the branch has since changed what it would show.
    built=$(cut -d' ' -f1 "$d/viewer/build.txt")
    stale=$(git diff --name-only "$built" "$ref" -- public/index.html public/viewer public/demo public/game crates 2>/dev/null | wc -l | tr -d ' ')
    [ "$stale" -gt 0 ] && stale=" <span class=\"hot\">$(git rev-list --count "$built..$ref") commits behind, rebuild</span>" || stale=
    echo "<tr><td><a href=\"$slug/\">$ref</a></td><td class=\"dim\">$(cut -d' ' -f2 "$d/viewer/build.txt") $built $(git log -1 --format='%cd' --date=format:'%Y-%m-%d %H:%M' "$built")$stale</td><td>$(python3 tools/branch-notes.py "$ref" --line)</td></tr>"
    if [ -f "$d/game/index.html" ]; then
      echo "<tr><td><a href=\"$slug/game/\">High Meadow</a></td><td colspan=\"2\">Standalone game on $ref</td></tr>"
    fi
  done
  echo '</table>'
} > public/b/index.html
