#!/usr/bin/env python3
"""Check offline Markdown destinations in a frozen Windows package, without extracting it."""
import argparse
import hashlib
import os
from pathlib import Path
import re
import runpy
import stat
import sys
from urllib.parse import unquote, urlsplit
import zipfile
import zlib

stage = runpy.run_path(str(Path(__file__).with_name("stage-steam.py")))
MANIFEST = stage["EDITION_MANIFEST"]
PORTABLE = stage["PORTABLE"]
TERMS = next(name for name in stage["POLYFORM_COMPANIONS"] if name.endswith(".md"))
GUIDE = "Quick start.md"
LINK = re.compile(r"!?\[[^\[\]\n]*\]\((<[^<>\n]+>|[^()\s<>]+)\)")
DOC_LIMIT = 256 * 1024


def require(condition, message):
    if not condition:
        raise ValueError(message)


def ordinary(path, directory=False):
    info = path.lstat()
    require(not (getattr(info, "st_file_attributes", 0) & stat.FILE_ATTRIBUTE_REPARSE_POINT)
            and (stat.S_ISDIR if directory else stat.S_ISREG)(info.st_mode), "linked or unexpected file type")


def check_marker(names, edition):
    # Windows path lookups can accept a different spelling. Inspect the actual root names.
    markers = [name for name in names if name.split("/")[0].rstrip(" .").casefold() == PORTABLE.casefold()]
    expected = [PORTABLE] if edition == "standalone" else []
    require(markers == expected, "unexpected portable marker count or spelling")


def inventory(raw, edition):
    record = stage["configurable"].read_manifest(raw)
    files = record.get("files")
    require(record.get("edition") == edition and isinstance(files, dict) and 0 < len(files) < 2048
            and MANIFEST not in files,
            "wrong edition or inventory")
    check_marker(files, edition)
    seen = {}
    for name, entry in files.items():
        require(isinstance(entry, dict) and type(entry.get("bytes")) is int and entry["bytes"] >= 0
                and isinstance(entry.get("sha256"), str) and re.fullmatch("[0-9a-f]{64}", entry["sha256"]), "invalid file record")
        for part in name.split("/"):
            require(part and not part.endswith((" ", "."))
                    and not re.match(r"^(CON|PRN|AUX|NUL|(?:LPT|COM)[1-9¹²³])(?:\.|$)", part, re.I)
                    and not re.search(r'[<>:"\\|?*\x00-\x1f]', part), "unsafe inventory path")
        folded = name.casefold()
        require(folded not in seen and folded != MANIFEST.casefold(), "duplicate member")
        require(name.split("/")[0].casefold() != "player data", "player data in package")
        seen[folded] = name
    require({TERMS, GUIDE} <= files.keys(), "missing player guide or terms")
    return files


def documents(edition, read, available):
    files = inventory(read(MANIFEST, 2 * 1024**2), edition)
    names = set(files) | {MANIFEST}
    require(available is None or available == names, "ZIP differs from inventory")
    docs = {}
    budget = DOC_LIMIT
    for name, record in sorted(files.items()):
        if name.lower().endswith(".md") and not name.startswith(("NOTICES/", "SOURCES/")):
            require(0 < record["bytes"] <= budget, "Markdown size limit")
            blob = read(name, record["bytes"])
            require(len(blob) == record["bytes"] and hashlib.sha256(blob).hexdigest() == record["sha256"],
                    f"Markdown inventory mismatch: {name}")
            docs[name] = blob.decode("utf-8-sig")
            budget -= len(blob)
    return names, docs


def destination(source, raw):
    if raw.startswith("<"):
        raw = raw[1:-1]
    require(raw and raw == raw.strip() and raw.isprintable() and "\\" not in raw, "invalid target")
    url = urlsplit(raw)
    if url.scheme or url.netloc:
        require(url.scheme == "https" and raw.lower().startswith("https://") and url.hostname
                and "%" not in url.netloc and not url.netloc.endswith(":")
                and not re.search(r"\s|%(?![0-9a-fA-F]{2})", raw)
                and (url.port is None or url.port > 0),
                "unsupported URL")
        return None
    require(not raw.startswith("/") and not re.search(r"%(?![a-f0-9]{2})|%(?:2f|5c)", url.path, re.I),
            "absolute or unsafe path")
    if not url.path:
        return source
    path = unquote(url.path, errors="strict")
    require(path.isprintable() and not re.search(r'[\\:%<>|"*?]', path), "unsafe decoded path")
    parts = source.split("/")[:-1]
    for part in path.split("/"):
        if part == "..":
            require(parts, "outside package")
            parts.pop()
        elif part != ".":
            require(part and not part.endswith((" ", ".")), "invalid path")
            parts.append(part)
    require(parts and path.split("/")[-1] not in (".", ".."), "file required")
    return "/".join(parts)


def inspect_links(names, docs):
    problems = []
    local = remote = 0
    for source, text in sorted(docs.items()):
        for line_no, line in enumerate(text.splitlines(), 1):
            where = f"{source}:{line_no}"
            if any(c in LINK.sub("", line) for c in "[]<>"):
                problems.append(f"{where}: unsupported Markdown link syntax")
            for link in LINK.finditer(line):
                try:
                    target = destination(source, link[1])
                except ValueError as exc:
                    problems.append(f"{where}: {exc}")
                    continue
                if target is None:
                    remote += 1
                    continue
                local += 1
                if target not in names:
                    problems.append(f"{where}: missing {target}")
                elif target.lower().endswith(".md") and target not in docs:
                    problems.append(f"{where}: unreviewed Markdown companion {target}")
    return local, remote, problems


def check(path, edition):
    require(".." not in path.parts and (not path.anchor or path.is_absolute())
            and not path.drive.startswith("\\\\"), "ambiguous input path")
    path = path.absolute()
    for parent in reversed(path.parents):
        ordinary(parent, directory=True)
    if stat.S_ISDIR(path.lstat().st_mode):
        ordinary(path, directory=True)
        check_marker((entry.name for entry in path.iterdir()), edition)

        def member_path(name):
            file = path / name
            for parent in reversed(file.relative_to(path).parents):
                if parent != Path("."):
                    ordinary(path / parent, directory=True)
            ordinary(file)
            return file

        def read(name, limit):
            file = member_path(name)
            with file.open("rb") as stream:
                data = stream.read(limit + 1)
            require(len(data) <= limit, "oversized member")
            return data

        names, docs = documents(edition, read, None)
        for name in names:
            member_path(name)
    else:
        ordinary(path)
        with zipfile.ZipFile(path) as archive:
            entries = stage["safe_members"](archive)
            require(not any(e.external_attr & stat.FILE_ATTRIBUTE_REPARSE_POINT for e in entries),
                    "linked ZIP member")

            def read(name, limit):
                require(archive.getinfo(name).file_size <= limit, "oversized member")
                return archive.read(name)

            names, docs = documents(edition, read, {e.filename for e in entries})
    return len(names), len(docs), *inspect_links(names, docs)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--standalone", type=Path, help="standalone ZIP or fresh extraction")
    group.add_argument("--steam", type=Path, help="staged content directory or ZIP rooted at its contents")
    args = parser.parse_args()
    edition = "steam" if args.steam else "standalone"
    try:
        count, pages, local, remote, problems = check(args.steam or args.standalone, edition)
    except (OSError, ValueError, KeyError, zipfile.BadZipFile, zlib.error, RuntimeError, EOFError) as exc:
        print(f"{edition} HOLD: {exc}", file=sys.stderr)
        return 2
    print(f"{edition}: {count} members, {pages} pages, {local} local, {remote} external (unfetched)")
    for problem in problems:
        print(problem, file=sys.stderr)
    print(f"Offline links: {'HOLD' if problems else 'PASS'} ({len(problems)} findings)")
    return int(bool(problems))


if __name__ == "__main__":
    sys.exit(main())
