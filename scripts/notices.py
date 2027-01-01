"""Write the release notices after npm ci and cargo fetch --locked. Python 3.11+."""

import argparse
import base64
import hashlib
import io
import json
import os
from pathlib import Path
import re
import tarfile
import tomllib
import urllib.request


ROOT = Path(__file__).resolve().parents[1]
NOTICE = re.compile(
    r"^(?:licen[sc]e|unlicense|copying|copyright|notice|third[-_ ]?party|attribution|patents)",
    re.IGNORECASE,
)


def notice_file(path):
    return NOTICE.match(path.name) and path.suffix.lower() not in {
        ".js", ".mjs", ".ts", ".rs", ".map", ".json",
    }


def archive(data, prefix, extra=()):
    """Read only regular files from a digest-checked archive. Never unpack paths."""
    files = {}
    with tarfile.open(fileobj=io.BytesIO(data), mode="r:gz") as tar:
        for member in tar:
            if not member.isfile() or not member.name.startswith(prefix + "/"):
                continue
            name = member.name.removeprefix(prefix + "/")
            if "node_modules" in Path(name).parts:
                continue
            if name in extra or notice_file(Path(name)):
                files[name] = tar.extractfile(member).read().decode("utf-8-sig")
    return files


def cargo_packages():
    cache = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/cache"
    crates = tomllib.loads((ROOT / "Cargo.lock").read_text())["package"]
    for dep in crates:
        if "source" not in dep:
            continue
        name = dep["name"]
        label = f"{name}-{dep['version']}"
        if dep["source"] != "registry+https://github.com/rust-lang/crates.io-index":
            raise ValueError(f"Review the source for {label}")
        for path in cache.glob(f"index.crates.io-*/{label}.crate"):
            data = path.read_bytes()
            if hashlib.sha256(data).hexdigest() == dep["checksum"]:
                break
        else:
            raise ValueError(f"Missing or mismatched {label}. Run cargo fetch --locked")
        files = archive(data, label, ("Cargo.toml", "AUTHORS", "sqlite3/sqlite3.c"))
        metadata = tomllib.loads(files.pop("Cargo.toml"))["package"]
        if "sqlite3/sqlite3.c" in files:
            source = files.pop("sqlite3/sqlite3.c")
            version = re.search(r'#define SQLITE_VERSION\s+"([\d.]+)"', source)[1]
            start = source.index("** The author disclaims copyright")
            end = source.index("\n**\n", source.index("**    May you share freely", start))
            files["SQLite " + version] = source[start:end]
        yield name, dep["version"], metadata["license"], files


def rust_notices():
    packages = list(cargo_packages())
    # These two crates ship from the same SQLite Wasm repository under one MIT licence.
    shared = next(files["LICENSE"] for name, _, _, files in packages if name == "sqlite-wasm-rs")
    for name, version, license_id, files in packages:
        if name == "rsqlite-vfs" and not files and license_id == "MIT":
            files["sqlite-wasm-rs/LICENSE"] = shared
        yield f"Cargo {name} {version} ({license_id})", files


# npm omits the binaries for other operating systems. Each is published with
# the notice files of the matching version of its parent package.
PLATFORMS = {
    "@rolldown/binding-": "rolldown",
    "@tailwindcss/oxide-": "@tailwindcss/oxide",
    "@typescript/typescript-": "typescript",
    "lightningcss-": "lightningcss",
}

# These archives declare their licence and author but omit the licence file.
# Use the published author name with the standard terms, without contact fields.
NO_FILE = {
    "@polka/url", "@napi-rs/wasm-runtime", "@tybys/wasm-util",
    "is-reference", "locate-character", "saxes", "sirv",
}


def terms(license_id):
    text = (ROOT / "THIRD_PARTY.md").read_text()
    if license_id == "MIT":
        return text[text.index("Permission is hereby granted"):].split("```")[0]
    if license_id == "ISC":
        return text[text.index("Permission to use, copy"):].split("\n---")[0]
    raise ValueError(f"Missing licence text for {license_id}")


def npm_files(path, dep):
    folder = ROOT / path
    if folder.exists():
        metadata = json.loads((folder / "package.json").read_text())
        files = {
            str(f.relative_to(folder)): f.read_text(encoding="utf-8-sig")
            for f in folder.rglob("*")
            if notice_file(f) and f.is_file() and "node_modules" not in f.relative_to(folder).parts
        }
    else:
        # This Windows-only package has no corresponding Mac variant.
        url = dep["resolved"]
        if not url.startswith("https://registry.npmjs.org/napi-windows-process-start-time/-/"):
            raise ValueError(f"Missing {path}. Run npm ci")
        with urllib.request.urlopen(url, timeout=45) as response:
            data = response.read(16 * 1024 * 1024)
        integrity = "sha512-" + base64.b64encode(hashlib.sha512(data).digest()).decode()
        if integrity != dep["integrity"]:
            raise ValueError(f"Integrity mismatch for {path}")
        files = archive(data, "package", ("package.json",))
        metadata = json.loads(files.pop("package.json"))
    name = path.split("node_modules/")[-1]
    if metadata["name"] != name or metadata["version"] != dep["version"]:
        raise ValueError(f"Wrong version of {path}. Run npm ci")
    if not files and name in NO_FILE:
        author = metadata["author"]
        author = author["name"] if isinstance(author, dict) else re.split(r"\s+[(<]", author)[0]
        files["package.json"] = f"Author: {author}\n\n{terms(dep['license'])}"
    return files


def npm_notices():
    packages = json.loads((ROOT / "package-lock.json").read_text())["packages"]
    for path, dep in packages.items():
        if "node_modules/" not in path or dep.get("link"):
            continue
        name = path.split("node_modules/")[-1]
        files = {}
        if (ROOT / path).exists():
            files = npm_files(path, dep)
        if not files and dep.get("optional"):
            for prefix, parent in PLATFORMS.items():
                if name.startswith(prefix):
                    source = "node_modules/" + parent
                    shared = packages[source]
                    if all(dep[k] == shared[k] for k in ("version", "license")):
                        files = {f"{parent}/{k}": v for k, v in npm_files(source, shared).items()}
                    break
        if not files and name == "napi-windows-process-start-time":
            files = npm_files(path, dep)
        yield f"npm {name} {dep['version']} ({dep['license']})", files


def write_notices(output):
    texts = {}
    packages = []
    for label, files in sorted([*rust_notices(), *npm_notices()]):
        if not files:
            raise ValueError(f"No notice found for {label}")
        refs = []
        for path, raw in sorted(files.items()):
            text = raw.replace("\r\n", "\n").strip()
            if not text or "\0" in text:
                raise ValueError(f"Invalid notice for {label}")
            number = texts.setdefault(text, len(texts) + 1)
            refs.append(f"  [{number}] {path}")
        packages.append("\n".join([label, *refs]))
    fonts = sorted((ROOT / "apps/ui/static/fonts").glob("*-license.txt"))
    if not fonts:
        raise ValueError("Missing font licences")
    sections = [
        "Davandi third-party notices",
        (ROOT / "THIRD_PARTY.md").read_text().strip(),
        *(f"{f.name}\n\n{f.read_text().strip()}" for f in fonts),
        "Locked dependencies\n\n"
        "This inventory includes build tools, tests and packages for other platforms.\n"
        "Numbers refer to the complete notice texts below. Identical texts appear once.",
        *packages,
        "Notice texts",
        *(f"[{i}]\n\n{text}" for text, i in texts.items()),
    ]
    output.write_text("\n\n".join(sections) + "\n", encoding="utf-8")
    print(f"Collected {len(packages)} locked dependencies and {len(texts)} distinct notices.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    write_notices(parser.parse_args().output)
