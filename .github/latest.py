"""Writes latest.json, which goes along with a release and says what api.github.com says about it.

GitHub answers only so many questions an hour from one address. The files of a release are not counted, so a copy of
Smooth that gets no answer reads this one instead; see `ask` in crates/shell/src/update.rs.

    python3 .github/latest.py v1.2.3 out
"""
import hashlib
import json
import os
import pathlib
import sys

tag, out = sys.argv[1], pathlib.Path(sys.argv[2])
page = f"https://github.com/{os.environ['GITHUB_REPOSITORY']}/releases"
assets = [
    {
        "name": f.name,
        "size": f.stat().st_size,
        "digest": "sha256:" + hashlib.sha256(f.read_bytes()).hexdigest(),
        "browser_download_url": f"{page}/download/{tag}/{f.name}",
    }
    for f in sorted(out.glob("smooth*.exe"))
]
if not assets:
    sys.exit("there is no program to tell about")
answer = {
    "tag_name": tag,
    "draft": False,
    "prerelease": False,
    "html_url": f"{page}/tag/{tag}",
    "body": (out / "notes.md").read_text(encoding="utf-8"),
    "assets": assets,
}
(out / "latest.json").write_text(json.dumps(answer, ensure_ascii=False, indent=1), encoding="utf-8")
