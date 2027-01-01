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


def publisher_request(directory, digest, app_id, item_id, definition):
    # Mirror the publisher's exact request format for both staging and replay.
    fields = [
        "locallore-private-workshop-v1", digest, str(app_id), str(item_id or 0),
        definition["title"], " ".join(definition["description"].splitlines()),
        hashlib.sha256((directory / "item-manifest.json").read_bytes()).hexdigest(),
        hashlib.sha256((directory / "workshop-item.vdf").read_bytes()).hexdigest(),
    ]
    return ("\n".join(fields) + "\n").encode("utf-8")


def check_publication(publication):
    if not isinstance(publication, dict) or not re.fullmatch(r"[a-f0-9]{32}", publication.get("titleId", "")):
        raise ValueError("invalid public Studio title ID")
    if "creatorId" in publication and not re.fullmatch(r"[a-f0-9]{32}", publication["creatorId"]):
        raise ValueError("invalid public creator ID")
    if type(publication.get("edition")) is not int or not 1 <= publication["edition"] <= 1_000_000:
        raise ValueError("invalid Studio edition")


def existing_listing(directory, app_id, revised):
    """Read the previous private stage and its completed publisher record."""
    previous = json.loads((directory / "item-manifest.json").read_text(encoding="utf-8"))
    original = (directory / "content" / "story.locallore-title").read_bytes()
    if hashlib.sha256(original).hexdigest() != previous["source_title_sha256"]:
        raise ValueError("the previous staged title no longer matches its reviewed digest")
    definition = json.loads(original)["definition"]
    pub = definition.get("publication")
    check_publication(pub)
    if not revised or revised["titleId"] != pub["titleId"]:
        raise ValueError("the revised edition must have the same public Studio title ID")
    if revised.get("creatorId") != pub.get("creatorId"):
        raise ValueError("the revised edition must retain the previous public creator ID")
    if revised["edition"] <= pub["edition"]:
        raise ValueError("choose a later numbered edition of the previously staged title")
    if not app_id or previous["app_id"] != app_id:
        raise ValueError("the previous stage belongs to another Steam app")
    request = directory / "publisher-request.txt"
    journal = directory / "publisher-journal.jsonl"
    previous_item = previous.get("published_file_id")
    if previous.get("requires_publisher_journal") or request.exists() or journal.exists():
        if not request.is_file() or not journal.is_file():
            raise ValueError("retain the previous SDK request and its completed publisher journal together")
        digest = previous["source_title_sha256"]
        if request.read_bytes() != publisher_request(directory, digest, app_id, previous_item, definition):
            raise ValueError("the previous publisher request no longer matches its reviewed stage")
        return journal_item_id(journal.open("rb"), app_id, digest, previous_item), True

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
    # A completed legacy creation VDF contains SteamCMD's returned ID. A
    # manually targeted update already contained that ID before submission.
    return item_id, previous_item is None


def check_ending_links(definition, publication, links):
    if not isinstance(publication, dict) or not re.fullmatch(
        r"[a-f0-9]{32}", publication.get("titleId", "")
    ):
        raise ValueError("linked endings need public title identity")
    if not isinstance(links, list) or not 1 <= len(links) <= 8:
        raise ValueError("linked endings need one to eight recap links")
    required = {"sourceEditionKey", "sourceEndingId", "openingId"}
    publication_fields = {"sourceTitleId", "sourceEdition"}
    openings = {
        entry["id"] for entry in definition.get("creator_rules", {}).get("alternate_openings", [])
    }
    seen = set()
    for link in links:
        if not isinstance(link, dict) or link.keys() not in (
            required, required | publication_fields
        ):
            raise ValueError("recap links may contain only public ending and opening identifiers")
        if "sourceTitleId" in link:
            if not re.fullmatch(r"[a-f0-9]{32}", link["sourceTitleId"]) or (
                link["sourceTitleId"] == publication["titleId"]
            ):
                raise ValueError("a recap link needs a different public source title")
            edition = link["sourceEdition"]
            if type(edition) is not int or not 1 <= edition <= 1_000_000:
                raise ValueError("invalid recap source edition")
        if not re.fullmatch(r"[a-f0-9]{32}", link["sourceEditionKey"]) or not re.fullmatch(
            r"[A-Za-z0-9_-]{1,32}", link["sourceEndingId"]
        ) or link["openingId"] not in openings:
            raise ValueError("invalid recap source or alternate opening")
        pair = (link["sourceEditionKey"], link["sourceEndingId"])
        if pair in seen:
            raise ValueError("each source edition and ending may be linked only once")
        seen.add(pair)


def stage(args):
    if args.title.suffix.casefold() != ".locallore-title" or args.title.stat().st_size > 512 * 1024:
        raise ValueError("select the Studio title export, up to 512 KiB")
    data = args.title.read_bytes()
    if hashlib.sha256(data).hexdigest() != args.sha256.lower():
        raise ValueError("reviewed title digest mismatch")
    title = json.loads(data)
    if (set(title) != {"format", "version", "definition"} or title["version"] not in (1, 2, 3, 4)
            or title["format"] != "locallore-creator-title" or title["definition"]["kind"] != "story"):
        raise ValueError("expected a supported Studio story title")
    definition = title["definition"]
    publication = definition.get("publication")
    links = definition.get("endingLinks")
    if links is not None and not isinstance(links, list):
        raise ValueError("invalid linked endings")
    if publication is not None:
        check_publication(publication)
    if links:
        check_ending_links(definition, publication, links)
        version = 4
    elif publication is None:
        version = 1
    else:
        version = 3 if "creatorId" in publication else 2
    if version != title["version"]:
        raise ValueError("the Studio title version, publication and recap metadata disagree")
    if args.app_id is not None and not 0 < args.app_id < 2**32:
        raise ValueError("invalid Steam app ID")
    verified_target = args.item_id is None
    if args.previous_stage:
        args.item_id, verified_target = existing_listing(args.previous_stage, args.app_id, publication)
    if args.item_id is not None and (not args.app_id or not 0 < args.item_id < 2**64):
        raise ValueError("an update needs the assigned app ID and existing published file ID")
    sdk_request = args.app_id is not None and verified_target and not args.vdf_only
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
            **({"requires_publisher_journal": True} if sdk_request else {}),
        }, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
        if sdk_request:
            request = publisher_request(pending, args.sha256.lower(), args.app_id, args.item_id, definition)
            (pending / "publisher-request.txt").write_bytes(request)
        pending.rename(destination)
    print(f"Staged {len(data)} bytes of story content at {destination}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("title", type=Path)
    parser.add_argument("output", type=Path)
    parser.add_argument("--sha256", required=True, help="digest of the screened, import-tested title")
    parser.add_argument("--app-id", type=int)
    parser.add_argument("--vdf-only", action="store_true", help="prepare a SteamCMD stage without an SDK request")
    target = parser.add_mutually_exclusive_group()
    target.add_argument("--item-id", type=int, help="manually verified SteamCMD update only; no SDK publisher request")
    target.add_argument("--previous-stage", type=Path, help="verified prior SDK stage or completed SteamCMD VDF; requires a later edition of the same Studio title")
    try:
        stage(parser.parse_args())
    except (KeyError, ValueError, OSError, TypeError) as exc:
        parser.exit(1, f"Cannot stage Workshop item: {exc}\n")
