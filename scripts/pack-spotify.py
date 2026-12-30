"""Package the Spotify binary for a station using the official Rust plugin layout."""
import json
from pathlib import Path
import sys
import zipfile

out, arch, binary = sys.argv[1:]
manifest = json.loads(Path("plugins/spotify/plugin.json").read_text(encoding="utf-8"))
if manifest["id"] != "spotify" or manifest["kind"] != "rust" or manifest["provides"] != ["spotify"]:
    raise SystemExit("Unexpected Spotify manifest")
manifest["arch"] = arch
with zipfile.ZipFile(Path(out, f"plugin-spotify-{arch}.zip"), "w", zipfile.ZIP_DEFLATED) as package:
    package.writestr("plugin.json", json.dumps(manifest, ensure_ascii=False))
    package.write(binary, manifest["main"])
