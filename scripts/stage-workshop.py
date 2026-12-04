#!/usr/bin/env python3
"""Prepare one already-screened Studio title for a private Steam Workshop test."""
import argparse
import hashlib
import json
import re
import tempfile
from pathlib import Path


def kv(value):
    if any(ord(c) < 32 for c in value):
        raise ValueError("Workshop field contains a control character")
    return '"' + value.replace("\\", "\\\\").replace('"', '\\"') + '"'


def journal_item_id(stream, app_id, digest, previous_item):
    with stream:
        data = stream.read(4097)
    failure = "the previous publisher journal needs a complete verified private submission for this exact stage"
    if len(data) > 4096 or not data.endswith(b"\n"):
        raise ValueError(failure)
    try:
        entries = [json.loads(line) for line in data.splitlines()]
    except ValueError as exc:
        raise ValueError(failure) from exc

    identity = {"phase": "stage_bound", "protocol": 1, "appId": app_id,
                "sha256": digest, "item": str(previous_item or 0)}
    last = entries[-1] if entries else None
    item = last.get("item") if isinstance(last, dict) else None
    if not isinstance(item, str) or not re.fullmatch(r"[1-9][0-9]{0,19}", item) or int(item) >= 2**64:
        raise ValueError(failure)

    def record(phase, item_id=item, result=0):
        return {"phase": phase, "item": item_id, "result": result}

    if previous_item is None:
        start = [record("create_requested", "0"), record("create_result", result=1)]
    else:
        if str(previous_item) != item:
            raise ValueError(failure)
        start = [record("verified_update_item")]
    if entries != [identity, *start, record("submit_requested"),
                   record("submit_result", result=1), record("verified_private")]:
        raise ValueError(failure)
    return int(item)


def existing_listing(directory, app_id, revised):
    """Read the previous private stage and its completed publisher record."""
    previous = json.loads((directory / "item-manifest.json").read_text(encoding="utf-8"))
    original = (directory / "content" / "story.locallore-title").read_bytes()
    if hashlib.sha256(original).hexdigest() != previous["source_title_sha256"]:
        raise ValueError("the previous staged title no longer matches its reviewed digest")
    pub = json.loads(original)["definition"].get("publication")
    if not pub or not revised or revised["titleId"] != pub["titleId"]:
        raise ValueError("the revised edition must have the same public Studio title ID")
    if pub.get("creatorId") and revised.get("creatorId") != pub["creatorId"]:
        raise ValueError("the revised edition changes the public creator ID; verify ownership before manually targeting an item")
    if revised["edition"] <= pub["edition"]:
        raise ValueError("choose a later numbered edition of the previously staged title")
    if not app_id or previous["app_id"] != app_id:
        raise ValueError("the previous stage belongs to another Steam app")
    try:
        journal = (directory / "publisher-journal.jsonl").open("rb")
    except FileNotFoundError:
        pass
    else:
        return journal_item_id(journal, app_id, previous["source_title_sha256"],
                               previous.get("published_file_id"))

    vdf = (directory / "workshop-item.vdf").read_text(encoding="utf-8-sig")
    def number(key):
        matches = re.findall(r'^\s*"' + key + r'"\s+"(\d+)"\s*$', vdf, re.MULTILINE | re.IGNORECASE)
        if len(matches) != 1:
            raise ValueError("the previous Workshop VDF must have exactly one " + key)
        return int(matches[0])
    if number("appid") != app_id:
        raise ValueError("the previous stage belongs to another Steam app")
    item_id = number("publishedfileid")
    if not 0 < item_id < 2**64 or previous.get("published_file_id") not in (None, item_id):
        raise ValueError("the previous stage needs the item ID returned after successful publication")
    return item_id


def stage(args):
    if args.title.suffix.casefold() != ".locallore-title" or args.title.stat().st_size > 512 * 1024:
        raise ValueError("select the Studio title export, up to 512 KiB")
    data = args.title.read_bytes()
    if hashlib.sha256(data).hexdigest() != args.sha256.lower():
        raise ValueError("reviewed title digest mismatch")
    title = json.loads(data)
    if (set(title) != {"format", "version", "definition"} or title["version"] not in (1, 2, 3)
            or title["format"] != "locallore-creator-title" or title["definition"]["kind"] != "story"):
        raise ValueError("expected a supported Studio story title")
    publication = title["definition"].get("publication")
    version = 3 if publication and "creatorId" in publication else 2 if publication is not None else 1
    if version != title["version"]:
        raise ValueError("the Studio title version and publication metadata disagree")
    if version == 3 and not re.fullmatch(r"[a-f0-9]{32}", publication["creatorId"]):
        raise ValueError("invalid public creator ID")
    if args.app_id is not None and not 0 < args.app_id < 2**32:
        raise ValueError("invalid Steam app ID")
    if args.previous_stage:
        args.item_id = existing_listing(args.previous_stage, args.app_id, title["definition"].get("publication"))
    if args.item_id is not None and (not args.app_id or not 0 < args.item_id < 2**64):
        raise ValueError("an update needs the assigned app ID and existing published file ID")
    destination = args.output.absolute()
    if destination.exists():
        raise ValueError("choose a new output directory")
    fields = {
        "appid": str(args.app_id or "@APP_ID@"),
        "publishedfileid": str(args.item_id or 0),
        "contentfolder": str(destination / "content"),
        "visibility": "2",
        "title": title["definition"]["title"],
        "description": " ".join(title["definition"]["description"].splitlines()),
    }
    destination.parent.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as scratch:
        pending = Path(scratch) / "item"
        content = pending / "content"
        content.mkdir(parents=True)
        (content / "story.locallore-title").write_bytes(data)
        filename = "workshop-item.vdf" if args.app_id else "workshop-item.vdf.in"
        vdf = "\n".join(f"  {kv(key)} {kv(value)}" for key, value in fields.items())
        (pending / filename).write_text('"workshopitem"\n{\n' + vdf + '\n}\n', encoding="utf-8")
        (pending / "item-manifest.json").write_text(json.dumps({
            "source_title_sha256": args.sha256.lower(), "bytes": len(data), "title": fields["title"],
            "visibility": "private", "app_id": args.app_id, "published_file_id": args.item_id,
            "content_file": "content/story.locallore-title",
            "studio_publication": title["definition"].get("publication"),
        }, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        pending.rename(destination)
    print(f"Staged {len(data)} bytes of story content at {destination}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("title", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--sha256", required=True, help="digest of the screened, import-tested title")
    parser.add_argument("--app-id", type=int)
    target = parser.add_mutually_exclusive_group()
    target.add_argument("--item-id", type=int, help="existing Workshop published file ID for a manually verified update")
    target.add_argument("--previous-stage", type=Path, help="verified prior SDK stage or completed SteamCMD VDF; requires a later edition of the same Studio title")
    try:
        stage(parser.parse_args())
    except (KeyError, ValueError, OSError, TypeError) as exc:
        parser.exit(1, f"Cannot stage Workshop item: {exc}\n")
