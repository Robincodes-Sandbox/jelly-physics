#!/bin/sh
# Stages the public demo of the viewer for `ship` (deploy.json): index.html and viewer/ only, without
# the dev links, recorder and notes. Live at https://jelly.smallmill.app
set -e
cd "$(dirname "$0")/.."
rm -rf .demo && mkdir -p .demo/public
cp -R public/viewer .demo/public/viewer
rm -f .demo/public/viewer/notes.html
sed -e 's#</style>#header a,\#rec,\#csv,\#note,\#branch-notes{display:none!important}\n</style>#' public/index.html > .demo/public/index.html
