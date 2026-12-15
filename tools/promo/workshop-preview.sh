#!/bin/sh
# Serve only the finished export and stills, with byte-range playback.
set -eu
dir=target/reel/watch
mkdir -p "$dir"
cp tools/promo/workshop-preview.html "$dir/index.html"
cp tools/promo/jelly-physics-x.mp4 "$dir/"
ffmpeg -loglevel error -y -ss 9.46 -i "$dir/jelly-physics-x.mp4" -frames:v 1 -q:v 2 "$dir/poster.jpg"
ffmpeg -loglevel error -y -i "$dir/jelly-physics-x.mp4" -vf 'fps=2,scale=320:180:flags=area,tile=5x10:padding=3' -frames:v 1 -q:v 2 "$dir/frames.jpg"
cat > "$dir/frames.html" <<'EOF'
<!doctype html><html lang="en"><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Jelly Physics filmstrip</title><body style="margin:2%;background:#0b1016;font:16px system-ui">
<a style="color:#ffd158" href="./">Back to video</a>
<img style="display:block;width:100%;margin:16px auto" src="frames.jpg" alt="Jelly Physics, two frames per second, read left to right">
</body></html>
EOF
exec caddy file-server --listen 127.0.0.1:8797 --root "$dir"
