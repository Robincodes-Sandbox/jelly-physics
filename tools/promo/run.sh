#!/bin/sh
# usage: run.sh out.mp4  -> films, then writes a contact sheet sheet/<out>.png
cd "$(dirname "$0")"
NODE_EXTRA_CA_CERTS="$HOME/Library/Application Support/Caddy/pki/authorities/local/root.crt" node film.mjs "$1" || exit 1
mkdir -p sheet; ffmpeg -loglevel error -y -i "$1" -vf "fps=1/2,scale=400:-1,tile=4x5" -frames:v 1 "sheet/$1.png"
