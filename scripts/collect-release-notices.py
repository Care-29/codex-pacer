#!/usr/bin/env python3
"""Collect local, verified dependency notices without network access.

The graph is an attribution inventory, not a binary linkage report or license
compliance conclusion. Runtime candidates are conservative.
"""
import base64
from collections import Counter
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import shutil
import subprocess
import sys
import tarfile
import tomllib

ROOT = Path(__file__).resolve().parents[1]
OUT = Path(sys.argv[1])
OUT.mkdir(parents=True, exist_ok=False)
VENDORED = ROOT / "third-party/release-notices"
TARGET = "aarch64-apple-darwin"
MAX_NOTICE = 2_000_000
NOTICE = re.compile(r"^(LICENSE|LICENCE|COPYING|COPYRIGHT|NOTICE|UNLICENSE)(?:[._ -].*)?$", re.I)
SKIP_DIRS = {".git", "node_modules", "tests", "test", "testdata", "fixtures",
             "examples", "benches", "__pycache__"}
MANIFEST = str(ROOT / "desktop/Cargo.toml")
rows = []


def is_notice(path):
    p = PurePosixPath(path)
    if p.suffix.lower() in {'.rs', '.c', '.cpp', '.cc', '.m', '.mm', '.h', '.hpp', '.py', '.js', '.ts', '.jsx', '.tsx', '.json', '.toml', '.css', '.map', '.go', '.yaml', '.yml'}:
        return False
    return (NOTICE.fullmatch(p.name)
            or (len(p.parts) > 1 and p.parts[-2].casefold() in {"licenses", "licences"}))


def safe_relative(path):
    p = PurePosixPath(path)
    return not p.is_absolute() and len(p.parts) > 0 and ".." not in p.parts


def copy_text(dest, data):
    if len(data) > MAX_NOTICE or b"\0" in data:
        return False
    # Avoid copying binary files with a license-looking filename.
    try:
        data.decode("utf-8")
    except UnicodeDecodeError:
        return False
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(data)
    return True


def package_notices(directory, license_file=None):
    if directory is None or not directory.is_dir():
        return {}
    base = directory.resolve()
    candidates = []
    for parent, subdirs, files in os.walk(base, followlinks=False):
        here = Path(parent)
        subdirs[:] = sorted(d for d in subdirs if d.casefold() not in SKIP_DIRS
                            and not (here / d).is_symlink())
        if len(here.relative_to(base).parts) >= 5:
            subdirs[:] = []
        candidates.extend(here / f for f in files
                          if is_notice((here / f).relative_to(base).as_posix()))
    if license_file:
        candidates.append(base / license_file)
    found = {}
    for path in sorted(set(candidates)):
        if (path.is_file() and not path.is_symlink()
                and path.resolve().is_relative_to(base) and path.stat().st_size <= MAX_NOTICE):
            found[path.resolve().relative_to(base).as_posix()] = path.read_bytes()
    return found


def npm_cached_notices(pkg):
    """Read only exact lockfile-integrity-matched npm tarball, if available."""
    integrity = pkg.get("integrity", "").split()
    cache = Path(os.environ.get("npm_config_cache", Path.home() / ".npm")) / "_cacache/content-v2"
    for token in integrity:
        try:
            alg, digest = token.split("-", 1)
            if alg not in {"sha512", "sha384", "sha256", "sha1"}:
                continue
            expected = base64.b64decode(digest, validate=True).hex()
        except (ValueError, TypeError):
            continue
        p = cache / alg / expected[:2] / expected[2:4] / expected[4:]
        if not p.is_file() or p.stat().st_size > 100_000_000:
            continue
        if hashlib.new(alg, p.read_bytes()).hexdigest() != expected:
            continue
        found = {}
        try:
            with tarfile.open(p, "r:*") as archive:
                for m in archive:
                    name = PurePosixPath(m.name)
                    if (m.isfile() and m.size <= MAX_NOTICE and safe_relative(m.name)
                            and name.parts[0] == "package" and len(name.parts) > 1):
                        relative = PurePosixPath(*name.parts[1:])
                        if is_notice(relative.as_posix()) and not any(
                                part.casefold() in SKIP_DIRS for part in relative.parts[:-1]):
                            f = archive.extractfile(m)
                            if f:
                                found[relative.as_posix()] = f.read(MAX_NOTICE + 1)
        except (tarfile.TarError, OSError):
            continue
        return found
    return {}


# Upstream notice files omitted from known crate tarballs, pinned to exact
# package VCS revisions. Standard texts are deliberately distinguished from
# copyright-bearing package notices, and never silently treated as clearance.
vendor = json.loads((VENDORED / "sources.json").read_text())
vendor_by_crate = {(x["name"], x["version"]): x for x in vendor["cargo"]}
vendor_by_npm = {(x["name"], x["version"]): x for x in vendor.get("npm", [])}
vendor_files = {}
for source in vendor["sources"]:
    filename = source["dest"]
    if not safe_relative(filename):
        raise ValueError("Invalid vendored notice path")
    data = (VENDORED / filename).read_bytes()
    blob = hashlib.sha1(b"blob " + str(len(data)).encode() + b"\0" + data).hexdigest()
    if blob != source["sha"]:
        raise ValueError(f"Vendored notice integrity failure: {filename}")
    vendor_files[filename] = data
vendor_urls = {x["dest"]: f"https://github.com/{x['repo']}/blob/{x['ref']}/{x['path']}"
               for x in vendor["sources"]}


def upstream(crate, version, directory):
    item = vendor_by_crate.get((crate, version))
    if not item or not directory:
        return {}, None, ""
    try:
        vcs = json.loads((directory / ".cargo_vcs_info.json").read_text())
        if vcs["git"]["sha1"] != item["ref"] or vcs["path_in_vcs"] != item["path"]:
            return {}, None, ""
    except (FileNotFoundError, KeyError, ValueError):
        return {}, None, ""
    kind = item["kind"]
    artifact = item["artifact"]
    files = {f"upstream/{artifact}": vendor_files[artifact]}
    url = f"https://github.com/{item['repo']}/blob/{item['ref']}/"
    if kind == "upstream-license-text":
        return files, "Pinned upstream license", url + "LICENSE"
    if kind == "upstream-policy-only":
        canonical = {"MIT": "LICENSE-MIT.txt", "Apache-2.0": "LICENSE-APACHE.txt",
                     "Zlib": "LICENSE-ZLIB.txt"}
        for option in re.findall(r"MIT|Apache-2\.0|Zlib", item["license"]):
            for candidate in (f"standard/{option}.txt",
                              f"objc2-canonical/{canonical[option]}"):
                files[f"upstream/{candidate}"] = vendor_files[candidate]
        # Retain the pre-2025 copyright-bearing MIT notice in this merged
        # upstream repository. Additional dispatch2 origin notices are
        # preserved separately. These are supplemental historical notices,
        # not claims that the old package tarball contained the newer files.
        historical = ["objc2-historical/rust-objc-LICENSE.txt"]
        if crate == "dispatch2":
            historical += ["objc2-historical/dispatch2-LICENSE-MIT",
                           "objc2-historical/dispatch2-LICENSE-APACHE"]
        for candidate in historical:
            files[f"upstream/{candidate}"] = vendor_files[candidate]
        provenance = url + "LICENSE.md; later canonical and historical notices: upstream-provenance.json"
        return files, "Pinned policy + later canonical + historical notices; contributor/SDK review", provenance
    if kind == "standard-text-and-source-header":
        source = (directory / "lib.rs").read_bytes()
        header = source.split(b"*/", 1)[0] + b"*/\n"
        if b"https://mozilla.org/MPL/2.0/" not in header or not header.startswith(b"/*"):
            return {}, None, ""
        files["upstream/source-license-header.txt"] = header
        return files, "Package source declaration + standard text", url + item["path"] + "/lib.rs; " + vendor_urls[artifact]
    raise ValueError("Unknown vendored notice kind")


def add(ecosystem, name, version, declared, key, graph, relevant, directory=None,
        license_file=None, npm_pkg=None, source_url=""):
    tag = re.sub(r"[^a-zA-Z0-9._-]", "_", f"{ecosystem}-{name}-{version}")
    tag += "-" + hashlib.sha256(key.encode()).hexdigest()[:8]
    notices = package_notices(directory, license_file)
    status = "Package notice(s)"
    provenance = "Installed registry package matching resolved version"
    if not notices and ecosystem == "Cargo":
        notices, status, provenance = upstream(name, version, directory)
    if not notices and npm_pkg:
        notices = npm_cached_notices(npm_pkg)
        if notices:
            status, provenance = "Cached npm notice(s)", "Exact lockfile integrity verified tarball"

    if not notices and npm_pkg:
        item = vendor_by_npm.get((name, version))
        if item and item["declared"] == declared:
            artifact = item["dest"]
            notices = {f"upstream/{artifact}": vendor_files[artifact]}
            status = "Pinned upstream license (release manifest matched)"
            provenance = vendor_urls[artifact]
    files = []
    for path, data in sorted(notices.items()):
        if safe_relative(path) and copy_text(OUT / tag / path, data):
            files.append(f"{tag}/{path}")
    if not files:
        status, provenance = "Not collected", "No verified notice text available"
    rows.append({
        "ecosystem": ecosystem, "name": name, "version": version,
        "declared": declared or "Unknown", "graph": graph, "relevant": relevant,
        "status": status, "provenance": provenance, "files": files, "source_url": source_url,
    })


def cargo_tree(edges):
    result = subprocess.run(["cargo", "tree", "--locked", "--offline",
                             "--manifest-path", MANIFEST, "--target", TARGET,
                             "-e", edges, "--prefix", "none", "--format", "{p}"],
                            capture_output=True, check=True, text=True)
    return set(re.findall(r"^(\S+) v(\S+)", result.stdout, re.M))


lock = tomllib.loads((ROOT / "desktop/Cargo.lock").read_text())
lock_count = sum(bool(x.get("source")) for x in lock["package"])
try:
    result = subprocess.run(["cargo", "metadata", "--locked", "--offline",
                             "--filter-platform", TARGET, "--format-version", "1",
                             "--manifest-path", MANIFEST], capture_output=True, check=True)
    metadata = json.loads(result.stdout)
except (subprocess.CalledProcessError, OSError, ValueError):
    metadata = None

if metadata:
    try:
        runtime = cargo_tree("normal,no-proc-macro")
        build = cargo_tree("normal,build")
        test = cargo_tree("normal,build,dev")
        graph_available = True
    except (subprocess.CalledProcessError, OSError):
        runtime = build = test = set()
        graph_available = False
    for pkg in metadata["packages"]:
        if not pkg.get("source"):
            continue
        name, version = pkg["name"], pkg["version"]
        key = (name, version)
        scope = ("Runtime candidate" if key in runtime else "Build/proc-macro" if key in build
                 else "Dev/test only" if key in test else "Resolved metadata only"
                 if graph_available else "Resolved target; graph unavailable")
        source = (f"https://crates.io/crates/{name}/{version}" if
                  pkg.get("source", "").startswith("registry+https://github.com/rust-lang/crates.io-index") else "")
        add("Cargo", name, version, pkg.get("license"), pkg["id"], scope,
            key in runtime or not graph_available, Path(pkg["manifest_path"]).parent,
            pkg.get("license_file"), source_url=source)
    cargo_scope = (f"Cargo: {TARGET} target metadata is a conservative resolved inventory. "
                   "Runtime via cargo tree -e normal,no-proc-macro, additional build/proc-macro "
                   "via -e normal,build, additional test via -e normal,build,dev. "
                   "Metadata-only rows are not reached by those trees; package-name/version "
                   "matching is conservative, not proof that each package contributes bytes. "
                   f"The complete Cargo.lock has {lock_count} registry/git entries.")
    if not graph_available:
        cargo_scope += " Cargo tree unavailable: every resolved entry is conservatively release-relevant."
else:
    cache = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/src"
    for pkg in lock["package"]:
        if not pkg.get("source"):
            continue
        name, version = pkg["name"], pkg["version"]
        manifests = sorted(cache.glob(f"*/{name}-{version}/Cargo.toml"))
        manifest = manifests[0] if len(manifests) == 1 else None
        data = tomllib.loads(manifest.read_text()).get("package", {}) if manifest else {}
        add("Cargo", name, version, data.get("license"), f"{name}@{version}:{pkg['source']}",
            "Lockfile only; target unknown", True, manifest.parent if manifest else None,
            data.get("license-file"))
    cargo_scope = "Offline platform metadata unavailable; entire desktop Cargo.lock inventoried, conservative target scope."


def matches(values, actual):
    if not values:
        return True
    return f"!{actual}" not in values and (actual in values or all(v.startswith("!") for v in values))


for key, pkg in json.loads((ROOT / "package-lock.json").read_text())["packages"].items():
    if not key.startswith("node_modules/"):
        continue
    directory = ROOT / key
    manifest = directory / "package.json"
    local = json.loads(manifest.read_text()) if manifest.is_file() else {}
    version = pkg.get("version", "Unknown")
    name = pkg.get("name", key.rsplit("node_modules/", 1)[-1])
    valid = local.get("version") == version and local.get("name") == name
    license_text = local.get("license") if valid else pkg.get("license")
    if not isinstance(license_text, (str, type(None))):
        license_text = json.dumps(license_text, ensure_ascii=False)
    relevant = not pkg.get("dev") or name == "tailwindcss"  # ui/style.css imports Tailwind base/theme
    if relevant:
        graph = "Bundled UI candidate" if not pkg.get("dev") else "Generated CSS input"
    elif not matches(pkg.get("os"), "darwin") or not matches(pkg.get("cpu"), "arm64"):
        graph = "Other platform (build/dev)"
    elif pkg.get("optional"):
        graph = "Optional build/dev; installed" if valid else "Optional build/dev; absent"
    else:
        graph = "Build/dev; installed" if valid else "Build/dev; absent"
    source_url = f"https://www.npmjs.com/package/{name}/v/{version}"
    add("npm", name, version, license_text, key, graph, relevant, directory if valid else None,
        npm_pkg=pkg, source_url=source_url)


def esc(s):
    return str(s).replace("|", "\\|").replace("\n", " ")


unknown = sum(r["declared"] == "Unknown" for r in rows)
missing = sum(r["status"] == "Not collected" for r in rows)
relevant = [r for r in rows if r["relevant"]]
relevant_missing = [r for r in relevant if r["status"] == "Not collected"]
review = [r for r in relevant if "review" in r["status"]]
counts = Counter((r["ecosystem"], r["graph"]) for r in rows)
content = [
    "# Dependency inventory and available notices", "", cargo_scope, "",
    "npm: full package-lock inventory. Production dependencies are UI bundle candidates; Tailwind",
    "is an explicit generated CSS input. Other npm entries are build/dev/optional (not node_modules",
    "distributed by the DMG recipe). Platform/installation scope reflects the Apple Silicon build.",
    "Apple system libraries/frameworks and separately installed ChatGPT/Codex are not bundled by",
    "the release recipe. No claim is made about toolchain runtime exact linkage.",
    "",
    f"{len(rows)} entries; {unknown} unknown declared licenses; {missing} without a collected notice file.",
    f"{len(relevant)} release-relevant candidates; {len(relevant_missing)} without a collected notice;",
    f"{len(review)} with explicit incomplete attribution/SDK review.", "",
    "NOT A LEGAL CLEARANCE. A collected file may be a license policy/notice, not a complete set",
    "of copyright notices or terms; declared SPDX identifiers do not certify coverage.",
    "Do not publish before reviewing obligations, including upstream objc2's stated Apple SDK",
    "derivative licensing uncertainty, remaining upstream contributor attribution uncertainty,",
    "and MPL executable source availability. The inventory does not change Pacer\'s separate",
    "project license. See README.md and upstream-provenance.json for exact upstream evidence.", "",
    "| Ecosystem | Scope | Entries |", "| --- | --- | ---: |",
]
content.extend(f"| {e} | {g} | {n} |" for (e, g), n in sorted(counts.items()))
content.extend(["", "| Ecosystem | Package | Version | Declared license | Scope | Notice status | Provenance | Collected paths | Public package source |",
                "| --- | --- | --- | --- | --- | --- | --- | --- | --- |"])
for row in sorted(rows, key=lambda r: (r["ecosystem"], r["name"], r["version"], r["graph"])):
    vals = [row[k] for k in ("ecosystem", "name", "version", "declared", "graph", "status", "provenance")]
    vals.extend([", ".join(row["files"]) or "—", row["source_url"] or "—"])
    content.append("| " + " | ".join(map(esc, vals)) + " |")
# MPL 2.0 source availability: include exact unmodified public registry
# source archive for the currently identified runtime candidate. Verify
# against the project's actual lock; a change in version requires a review.
source = VENDORED / "source/option-ext-0.2.0.crate"
expected = next(p["checksum"] for p in lock["package"]
                if p["name"] == "option-ext" and p["version"] == "0.2.0")
if hashlib.sha256(source.read_bytes()).hexdigest() != expected:
    raise ValueError("option-ext corresponding source checksum mismatch")
(OUT / "source").mkdir()
shutil.copyfile(source, OUT / "source" / source.name)
shutil.copyfile(VENDORED / "sources.json", OUT / "upstream-provenance.json")
# Keep the bundled README link relative to the adjacent project MIT license.
(OUT / "README.md").write_text((VENDORED / "README.md").read_text().replace("[MIT](../../LICENSE)", "[MIT](../LICENSE)"))
content.extend(["", "## MPL source availability", "",
                "The exact unmodified registry source archive for runtime candidate option-ext 0.2.0",
                "is included at source/option-ext-0.2.0.crate; checksum checked against Cargo.lock.",
                "See README.md and upstream-provenance.json for source URLs, scope and unresolved reviews."])
(OUT / "inventory.md").write_text("\n".join(content) + "\n")
(OUT / "inventory.json").write_text(json.dumps(rows, indent=2, sort_keys=True) + "\n")
print(f"Dependency inventory: {len(rows)} entries, {unknown} unknown licenses, {missing} without files; "
      f"release candidates: {len(relevant)}, {len(relevant_missing)} without files, "
      f"{len(review)} with explicit attribution/SDK review. Release review required.")
