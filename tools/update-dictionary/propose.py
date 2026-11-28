"""Create review-only SHA-256 proposals from allowed GitHub releases."""

import argparse
import hashlib
import json
import os
import re
import sys
import tempfile
import urllib.error
import urllib.parse
import urllib.request
import zipfile
from datetime import datetime, timezone
from pathlib import Path

SOURCES = {
    "MeteorDevelopment/meteor-client": ("Meteor Client", "meteor-client", "meteor-client"),
    "Wurst-Imperium/Wurst7": ("Wurst", "wurst", "wurst"),
    "CCBlueX/LiquidBounce": ("LiquidBounce", "liquidbounce", "liquidbounce"),
    "BleachDev/BleachHack": ("BleachHack", "bleachhack", "bleachhack"),
}
MAX_JSON = 4 * 1024 * 1024
MAX_ASSET = 64 * 1024 * 1024
DOWNLOAD_HOSTS = {"github.com", "release-assets.githubusercontent.com", "objects.githubusercontent.com"}


class ReleaseRedirects(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        target = urllib.parse.urlsplit(newurl)
        if target.scheme != "https" or target.hostname not in DOWNLOAD_HOSTS:
            raise ValueError("redirección fuera de los hosts de releases permitidos")
        return super().redirect_request(req, fp, code, msg, headers, newurl)


class NoRedirects(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None


def official_releases(repo, limit):
    url = f"https://api.github.com/repos/{repo}/releases?per_page={limit}"
    headers = {"User-Agent": "EZCatch-dictionary-maintenance", "Accept": "application/vnd.github+json"}
    if token := os.environ.get("EZCATCH_GITHUB_TOKEN"):
        headers["Authorization"] = f"Bearer {token}"
    # GitHub API endpoints are fixed. Reject redirects so the token cannot cross hosts.
    opener = urllib.request.build_opener(NoRedirects())
    with opener.open(urllib.request.Request(url, headers=headers), timeout=20) as response:
        data = response.read(MAX_JSON + 1)
    if len(data) > MAX_JSON:
        raise ValueError("respuesta de GitHub demasiado grande")
    return json.loads(data)


def reviewed_asset(repo, asset, expected_mod):
    url = asset["browser_download_url"]
    parts = urllib.parse.urlsplit(url)
    if parts.scheme != "https" or parts.netloc != "github.com" or not parts.path.startswith(f"/{repo}/releases/download/"):
        raise ValueError("artefacto fuera de la release autorizada")
    size = asset["size"]
    if not 0 < size <= MAX_ASSET:
        raise ValueError("tamaño de artefacto fuera del límite")
    opener = urllib.request.build_opener(ReleaseRedirects())
    request = urllib.request.Request(url, headers={"User-Agent": "EZCatch-dictionary-maintenance"})
    digest = hashlib.sha256()
    with opener.open(request, timeout=30) as response, tempfile.TemporaryFile() as temporary:
        total = 0
        while chunk := response.read(65536):
            total += len(chunk)
            if total > size or total > MAX_ASSET:
                raise ValueError("tamaño recibido incoherente")
            digest.update(chunk)
            temporary.write(chunk)
        if total != size:
            raise ValueError("descarga incompleta")
        with zipfile.ZipFile(temporary) as jar:
            info = jar.getinfo("fabric.mod.json")
            if info.file_size > 65536 or info.file_size > info.compress_size * 128:
                raise ValueError("metadatos JAR fuera de los límites")
            with jar.open(info) as entry:
                if json.loads(entry.read(65537)).get("id") != expected_mod:
                    raise ValueError("el ID Fabric del artefacto no concuerda")
    hexdigest = digest.hexdigest()
    if asset.get("digest") and asset["digest"] != f"sha256:{hexdigest}":
        raise ValueError("el hash no coincide con el digest de GitHub")
    return hexdigest


def propose(repos, limit, selected_tag=None):
    proposals = []
    errors = []
    checked = datetime.now(timezone.utc).date().isoformat()
    for repo in repos:
        family, mod_id, prefix = SOURCES[repo]
        try:
            releases = official_releases(repo, limit)
        except (ValueError, OSError) as error:
            errors.append(f"{repo}: {error}")
            continue
        for release in releases:
            if release.get("draft") or release.get("prerelease"):
                continue
            if selected_tag and release["tag_name"] != selected_tag:
                continue
            assets = [item for item in release.get("assets", []) if item.get("state") == "uploaded"
                      and re.fullmatch(rf"{re.escape(prefix)}(?:[-_.][a-zA-Z0-9+_.-]+)?\.jar", item["name"], re.I)
                      and not re.search(r"[-_.](?:sources|javadoc|dev)(?:[-_.]|$)", item["name"], re.I)]
            for asset in assets[:4]:
                try:
                    sha256 = reviewed_asset(repo, asset, mod_id)
                    proposals.append({
                        "family": family, "source_url": release["html_url"],
                        "release_tag": release["tag_name"], "artifact_name": asset["name"],
                        "sha256": sha256, "verified_at": checked,
                        "confidence": "confirmed", "enabled": False,
                        "notes": f"ID Fabric comprobado: {mod_id}. Revisar y aprobar antes de publicar.",
                    })
                except (KeyError, ValueError, OSError, zipfile.BadZipFile, RuntimeError) as error:
                    errors.append(f"{repo}/{asset['name']}: {error}")
    return proposals, errors


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", choices=SOURCES, action="append")
    parser.add_argument("--limit", type=int, choices=range(1, 11), default=3)
    parser.add_argument("--tag")
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    proposals, errors = propose(args.repo or SOURCES, args.limit, args.tag)
    output = {"needs_human_review": True, "proposals": proposals, "errors": errors}
    args.output.write_text(json.dumps(output, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(f"{len(proposals)} propuestas y {len(errors)} errores; publicación deshabilitada.")
    return 1 if errors and not proposals else 0


if __name__ == "__main__":
    sys.exit(main())
