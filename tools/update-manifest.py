"""Assemble the Tauri feed only when every advertised installer has a release signature."""
import json
import re
import sys
from pathlib import Path


TARGETS = {
    "darwin-aarch64": "_aarch64.app.tar.gz",
    "darwin-x86_64": "_x86_64.app.tar.gz",
    "windows-x86_64-msi": ".msi",
    "windows-x86_64-nsis": "-setup.exe",
    "linux-x86_64-appimage": ".AppImage",
    "linux-x86_64-deb": ".deb",
    "linux-x86_64-rpm": ".rpm",
}


def manifest(folder, tag):
    if not re.fullmatch(r"v\d+\.\d+\.\d+", tag):
        raise ValueError(f"Unexpected release tag {tag}")
    platforms = {}
    for platform, suffix in TARGETS.items():
        assets = list(folder.glob(f"*{suffix}"))
        if len(assets) != 1:
            raise ValueError(f"Expected one installer for {platform}, found {len(assets)}")
        asset = assets[0]
        if not re.fullmatch(r"[\w.-]+", asset.name, re.ASCII) or not asset.stat().st_size:
            raise ValueError(f"Invalid installer {asset.name}")
        signature = (folder / (asset.name + ".sig")).read_text().strip()
        if not signature:
            raise ValueError(f"Missing signature for {platform}")
        platforms[platform] = {
            "url": f"https://github.com/fabiodalez-dev/pinakes-desktop/releases/download/{tag}/{asset.name}",
            "signature": signature,
        }
    return {"version": tag[1:], "platforms": platforms}


if __name__ == "__main__":
    destination = Path(sys.argv[1])
    data = manifest(destination, sys.argv[2])
    (destination / "latest.json").write_text(json.dumps(data, indent=2) + "\n")
