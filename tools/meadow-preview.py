"""Install a built branch preview beside existing controls evidence, without rebuilding controls."""
from pathlib import Path
from shutil import copytree
import sys

root = Path(__file__).resolve().parents[1]
source = root / "public/b/feat-game-engine"
host = Path(sys.argv[1]).resolve()
assert host.parts[-2:] == ("public", "b")
controls = host / "controls/index.html"
catalogue = host / "index.html"
assert controls.is_file() and catalogue.is_file() and (source / "game/index.html").is_file()
destination = host / source.name
assert not destination.is_symlink()
if destination != source:
    copytree(source, destination, dirs_exist_ok=True, ignore=lambda *_: {"notes"})
receipt = root / "docs/receipts/GAME-1"
if receipt.exists():
    copytree(receipt, destination / "receipt", dirs_exist_ok=True)

review = root / "docs/receipts/GAME-2"
if review.exists():
    copytree(review, destination / "ledge", dirs_exist_ok=True)
    # Render the short Markdown plan as escaped text for a local browser.
    from html import escape
    plan = (root / "docs/game/gameplay-review-1.md").read_text()
    (destination / "ledge/plan.html").write_text(
        '<!doctype html><meta charset="utf-8"><title>Gameplay review 1</title>'
        '<pre style="white-space:pre-wrap;max-width:80ch;margin:4vw auto;font:16px/1.6 monospace">'
        + escape(plan) + '</pre>'
    )

gameplay = root / "docs/receipts/GAME-3"
if (gameplay / "index.html").exists():
    copytree(gameplay, destination / "review", dirs_exist_ok=True)

# Only the ignored branch previews get navigation. No changes to public/index.html.
link = '<a href="../feat-game-engine/game/" style="color:#aedcf8">Play High Meadow</a>'
html = controls.read_text()
if link not in html:
    heading = '<strong>Workshop controls</strong>'
    assert heading in html
    controls.write_text(html.replace(heading, heading + '<p>' + link + '</p>', 1))
html = catalogue.read_text()
if 'href="feat-game-engine/game/"' not in html:
    row = '<tr><td><a href="feat-game-engine/game/">High Meadow</a></td><td>feat/game-engine</td><td>Seed 487 · standalone game</td></tr>'
    assert '</table>' in html
    catalogue.write_text(html.replace('</table>', row + '\n</table>', 1))
