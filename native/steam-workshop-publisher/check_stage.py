"""Exercise only the private publisher's offline --check-stage with two reviewed Studio exports."""
import argparse
import hashlib
import json
import shutil
from pathlib import Path
import subprocess
import sys

STAGER = Path(__file__).resolve().parents[2] / "scripts/stage-workshop.py"
APP = 5780070
ITEM = "18446744073709551533"  # synthetic callback, deliberately above the exact JSON double range


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def stage(source, destination, *options, app=APP, reject=False):
    result = subprocess.run([
        sys.executable, "-B", str(STAGER), str(source), str(destination),
        "--sha256", sha(source), "--app-id", str(app), *options,
    ], capture_output=True, creationflags=subprocess.CREATE_NO_WINDOW)
    if reject:
        assert result.returncode == 1 and not destination.exists(), result.stderr
    else:
        assert result.returncode == 0, result.stderr
        assert (destination / "content/story.locallore-title").read_bytes() == source.read_bytes()
    return destination


def synthetic_callback(path, digest, update=False):
    records = [{"phase": "stage_bound", "protocol": 1, "appId": APP,
                "sha256": digest, "item": ITEM if update else "0"}]
    start = [("verified_update_item", ITEM, 0)] if update else [
        ("create_requested", "0", 0), ("create_result", ITEM, 1),
    ]
    for phase, item, result in [
        *start,
        ("submit_requested", ITEM, 0), ("submit_result", ITEM, 1), ("verified_private", ITEM, 0),
    ]:
        records.append({"phase": phase, "item": item, "result": result})
    with (path / "publisher-journal.jsonl").open("x", encoding="utf-8") as stream:
        for record in records:
            print(json.dumps(record), file=stream)


def check(executable, folder, source, *item, title=None, description=None, error=None):
    definition = json.loads(source.read_bytes())["definition"]
    result = subprocess.run([
        str(executable), "--check-stage", str(folder), sha(source),
        title or definition["title"], description or " ".join(definition["description"].splitlines()), *item,
    ], capture_output=True, creationflags=subprocess.CREATE_NO_WINDOW)
    reply = json.loads(result.stdout)
    assert result.returncode == (2 if error else 0), reply
    assert reply["status"] == (error or "private_stage_ready"), reply
    if not error:
        assert reply["appId"] == APP and reply["sha256"] == sha(source)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for key in ("publisher", "first", "revision", "evidence"):
        parser.add_argument(key, type=Path)
    args = parser.parse_args()
    if not __debug__:
        parser.error("Run with assertions enabled")
    root = args.evidence.resolve()
    if root.drive != "D:" or root.exists():
        parser.error("choose a fresh D: evidence folder")
    root.mkdir()
    exe, first, revision = args.publisher.resolve(strict=True), args.first, args.revision
    mismatch = "PrivateStageRequestMismatch"
    new = stage(first, root / "create")
    check(exe, new, first)
    check(exe, new, first, ITEM, error=mismatch)
    check(exe, new, revision, error="ReviewedDigestMismatch")
    check(exe, stage(first, root / "wrong-app", app=APP + 1), first, error=mismatch)
    assert not (new / "publisher-journal.jsonl").exists()
    # Older VDF-only stages remain valid revision inputs but lack the SDK request.
    legacy = stage(first, root / "prior-vdf", "--vdf-only")
    check(exe, legacy, first, error="StageMetadataUnavailable")
    vdf = legacy / "workshop-item.vdf"
    old = vdf.read_bytes()
    vdf.write_bytes(old.replace(b'"publishedfileid" "0"', f'"publishedfileid" "{ITEM}"'.encode()))
    via_vdf = stage(revision, root / "vdf-update", "--previous-stage", str(legacy))
    check(exe, via_vdf, revision, ITEM)

    # A manually typed target can name an unrelated item under the same owner.
    # It remains a SteamCMD VDF, even if reused as the next revision's input.
    manual = stage(first, root / "manual", "--item-id", str(int(ITEM) - 1))
    assert (manual / "workshop-item.vdf").is_file()
    check(exe, manual, first, str(int(ITEM) - 1), error="StageMetadataUnavailable")
    chained = stage(revision, root / "manual-next", "--previous-stage", str(manual))
    check(exe, chained, revision, str(int(ITEM) - 1), error="StageMetadataUnavailable")

    # An SDK request cannot silently become a SteamCMD receipt if its
    # operation journal is missing, even with a plausible returned ID.
    missing = root / "missing-journal"
    shutil.copytree(new, missing)
    (missing / vdf.name).write_bytes(vdf.read_bytes())
    stage(revision, root / "missing-rejected", "--previous-stage", str(missing), reject=True)
    no_records = root / "missing-both"
    shutil.copytree(missing, no_records, ignore=shutil.ignore_patterns("publisher-request.txt"))
    stage(revision, root / "missing-both-rejected", "--previous-stage", str(no_records), reject=True)

    synthetic_callback(new, sha(first))
    check(exe, new, first, error="FreshOperationJournalRequired")

    bad_record = root / "incomplete"
    shutil.copytree(new, bad_record)
    journal = bad_record / "publisher-journal.jsonl"
    journal.write_bytes(journal.read_bytes().splitlines(keepends=True)[0])
    stage(revision, root / "rejected-incomplete", "--previous-stage", str(bad_record), reject=True)

    prior = ("--previous-stage", str(new))
    stage(first, root / "same-edition", *prior, reject=True)
    for name in ("item-manifest.json", "workshop-item.vdf", "publisher-request.txt"):
        dirty = root / ("prior-changed-" + name)
        shutil.copytree(new, dirty)
        with (dirty / name).open("ab") as stream:
            stream.write(b" ")
        stage(revision, root / ("invalid-prior-" + name), "--previous-stage", str(dirty), reject=True)

    def edition_fixture(name, source, **changes):
        data = json.loads(source.read_bytes())
        publication = data["definition"]["publication"]
        publication.update(changes)
        if publication.get("creatorId") is None:
            publication.pop("creatorId", None)
        if data["version"] != 4:
            data["version"] = 3 if "creatorId" in publication else 2
        path = root / (name + ".locallore-title")
        path.write_text(json.dumps(data), encoding="utf-8")
        return path

    # Synthetic Studio identity fields only. Both legacy and attributed
    # revisions retain their IDs, including absence of a public creator ID.
    identity = json.loads(first.read_bytes())["definition"]["publication"]
    changed_id = "a" * 32 if identity["titleId"] != "a" * 32 else "b" * 32
    stage(edition_fixture("different-title", revision, titleId=changed_id),
          root / "wrong-title", *prior, reject=True)
    named = stage(edition_fixture("named", first, creatorId="c" * 32), root / "named-create")
    anonymous = stage(edition_fixture("anonymous", first, creatorId=None), root / "anonymous-create")
    for creation in (named, anonymous):
        synthetic_callback(creation, sha(creation / "content/story.locallore-title"))
    for label, creation, creator in (
        ("reassigned", named, "d" * 32), ("removed", named, None), ("added", anonymous, "c" * 32),
    ):
        stage(edition_fixture(label, revision, creatorId=creator), root / ("reject-" + label),
              "--previous-stage", str(creation), reject=True)
    credited = edition_fixture("credited", revision, creatorId="c" * 32)
    check(exe, stage(credited, root / "same-creator", "--previous-stage", str(named)), credited, ITEM)
    update = stage(revision, root / "update", *prior)
    check(exe, update, revision, ITEM)
    check(exe, update, revision, error=mismatch)
    check(exe, update, revision, str(int(ITEM) - 1), error=mismatch)
    check(exe, update, revision, ITEM, title="Unreviewed listing", error=mismatch)
    check(exe, update, revision, ITEM, title="Split\nlisting", error="InvalidListingText")
    check(exe, update, revision, ITEM, description="Unreviewed description", error=mismatch)
    for name in ("item-manifest.json", "workshop-item.vdf", "publisher-request.txt"):
        changed = stage(revision, root / ("changed-" + name), *prior)
        with (changed / name).open("ab") as stream:
            stream.write(b" ")
        check(exe, changed, revision, ITEM, error=mismatch)

    # Synthetic v4 link metadata exercises the stager only, never a Studio import or submission.
    linked = json.loads(revision.read_bytes())
    linked["version"] = 4
    definition = linked["definition"]
    definition["creator_rules"] = {"alternate_openings": [{"id": "arrival"}]}
    link = {"sourceEditionKey": "a" * 32, "sourceEndingId": "gate", "openingId": "arrival"}
    definition["endingLinks"] = [link]
    fixture = root / "linked.locallore-title"
    fixture.write_text(json.dumps(linked), encoding="utf-8")
    check(exe, stage(fixture, root / "linked", *prior), fixture, ITEM)
    link["privateSave"] = "fixture"
    invalid = root / "invalid.locallore-title"
    invalid.write_text(json.dumps(linked), encoding="utf-8")
    stage(invalid, root / "invalid", *prior, reject=True)
    synthetic_callback(update, sha(revision), update=True)
    next_number = json.loads(revision.read_bytes())["definition"]["publication"]["edition"] + 1
    later = edition_fixture("later", revision, edition=next_number)
    following = ("--previous-stage", str(update))
    check(exe, stage(later, root / "next-update", *following), later, ITEM)
    stage(first, root / "rollback", *following, reject=True)
    interrupted = root / "update-without-journal"
    shutil.copytree(update, interrupted, ignore=shutil.ignore_patterns("publisher-journal.jsonl"))
    stage(later, root / "rejected-update", "--previous-stage", str(interrupted), reject=True)
    expected = {new, update, bad_record, named, anonymous}
    expected.update(root.glob("prior-changed-*"))
    assert set(root.rglob("publisher-journal.jsonl")) == {
        folder / "publisher-journal.jsonl" for folder in expected
    }
    print("Offline private stage checks passed. All callbacks and item IDs were synthetic.")


if __name__ == "__main__":
    main()
