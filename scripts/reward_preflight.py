#!/usr/bin/env python3
"""Compare private image bindings with branch-local review evidence, offline."""
import base64
import hashlib
import json
import re
import sys
from pathlib import Path


class Mismatch(ValueError):
    """Only fixed, non-sensitive diagnostics may leave the review."""


def require(condition, reason):
    if not condition:
        raise Mismatch(reason)


def unique_fields(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, "duplicate JSON field")
        result[key] = value
    return result


def read_json(data):
    return json.loads(data.decode("utf-8-sig"), object_pairs_hook=unique_fields)


def identifier(value):
    require(isinstance(value, str) and value and value.strip() == value, "invalid identifier")
    return value


def revision(value):
    require(type(value) is int and value >= 0, "invalid revision")
    return value


def visible_images(definition):
    # Existing Studio portraits and scene illustrations are not gated by earning.
    cast = [definition, *definition.get("castDirectory", []), *definition.get("ensemble", [])]
    if definition.get("supportingCharacter"):
        cast.append(definition["supportingCharacter"])
    sources = [entry["portrait"] for entry in cast if "portrait" in entry]
    sources.extend(scene["src"] for scene in definition.get("sceneImages", []))
    for source in sources:
        prefix = "data:image/webp;base64,"
        require(source.startswith(prefix), "unsupported Studio image")
        yield hashlib.sha256(base64.b64decode(source[len(prefix):], validate=True)).hexdigest()


def check_inventory(title, inventory, images):
    package = read_json(title)
    definition = package["definition"]
    publication = definition["publication"]
    require(package["format"] == "locallore-creator-title" and definition["kind"] == "story"
            and type(package["version"]) is int and package["version"] in (2, 3, 4)
            and re.fullmatch("[a-f0-9]{32}", publication["titleId"])
            and 1 <= revision(publication["edition"]) <= 1_000_000,
            "expected a numbered Studio story export")
    require(inventory.keys() == {"titleId", "edition", "source_title_sha256", "rewards"}
            and inventory["titleId"] == publication["titleId"]
            and revision(inventory["edition"]) == publication["edition"]
            and inventory["source_title_sha256"] == hashlib.sha256(title).hexdigest(),
            "inventory does not match the title bytes or edition")

    # Only concrete actor-bearing changes. Never treat speech or a proposal as a grant.
    bindings = {}
    variants = set()
    exposed = set(visible_images(definition))
    assets = set()
    rewards = inventory["rewards"]
    require(isinstance(rewards, list) and rewards, "expected a nonempty inventory")
    for reward in rewards:
        require(reward.keys() == {"id", "actor", "variant", "sha256", "requires"},
                "unexpected inventory fields")
        key = identifier(reward["id"])
        actor = identifier(reward["actor"])
        variant = (actor, identifier(reward["variant"]))
        require(key not in bindings and variant not in variants, "duplicate binding")
        variants.add(variant)
        condition = reward["requires"]
        effect = condition["effect"]
        fields = {"learned": "rank", "ability_used": "cost", "discovered": None}
        require(effect in fields, "unsupported prerequisite")
        if effect == "discovered":
            require(condition.keys() == {"effect", "fact"}, "invalid discovery")
            identifier(condition["fact"])
        else:
            number = fields[effect]
            require(condition.keys() == {"effect", "ability", number}
                    and revision(condition[number]) <= 65535, "invalid ability condition")
            identifier(condition["ability"])
        digest = reward["sha256"]
        require(re.fullmatch("[a-f0-9]{64}", digest), "invalid asset digest")
        require(digest not in exposed, "reward also present in ungated title art")
        assets.add(digest + ".webp")
        asset = images / (digest + ".webp")
        require(asset.is_file() and not asset.is_symlink() and asset.stat().st_size > 0
                and hashlib.sha256(asset.read_bytes()).hexdigest() == digest,
                "missing or changed asset")
        bindings[key] = reward
    require({entry.name for entry in images.iterdir()} == assets, "unmapped asset")
    return bindings


def check_run(run, bindings):
    # One complete ancestry path. A parent's inclusive cutoff is the child's fork point.
    require(run.keys() == {"story", "lineage", "events", "grants"}, "invalid run fields")
    story = identifier(run["story"])
    lineage = run["lineage"]
    require(isinstance(lineage, list) and lineage, "missing branch path")
    segments = {}
    start = 0
    for segment in lineage:
        branch = identifier(segment["branch"])
        end = revision(segment["through"])
        require(branch not in segments and start <= end, "invalid branch path")
        segments[branch] = (start, end)
        start = end

    earned = {}
    events = run["events"]
    require(isinstance(events, list), "expected event list")
    previous = 0
    for event in events:
        require(event.keys() == {"scope", "sequence", "status", "outcome"},
                "unexpected event fields")
        scope = event["scope"]
        require(scope.keys() == {"story", "branch"}, "invalid event scope")
        sequence = revision(event["sequence"])
        require(scope["story"] == story and scope["branch"] in segments, "wrong event scope")
        low, high = segments[scope["branch"]]
        require(low < sequence <= high and sequence > previous, "event outside branch or out of order")
        previous = sequence
        require(event["status"] == "committed", "uncommitted event")
        outcome = event["outcome"]
        identifier(outcome["effect"])
        if outcome.get("effect") in ("learned", "ability_used"):
            revision(outcome["rank" if outcome["effect"] == "learned" else "cost"])
        for key, reward in bindings.items():
            if outcome.get("actor") == reward["actor"] and all(
                outcome.get(field) == value for field, value in reward["requires"].items()
            ):
                earned.setdefault(key, event)

    observed = set()
    require(isinstance(run["grants"], list), "expected grant list")
    for grant in run["grants"]:
        key = identifier(grant["id"])
        require(key not in observed, "duplicate grant")
        require(key in earned, "grant without eligible event")
        event = earned[key]
        reward = bindings[key]
        require(grant.keys() == {"id", "actor", "variant", "sha256", "scope", "sequence"}
                and grant["scope"] == event["scope"]
                and revision(grant["sequence"]) == event["sequence"]
                and all(grant[field] == reward[field] for field in ("actor", "variant", "sha256")),
                "grant differs from first eligible event or image binding")
        observed.add(key)
    require(observed == earned.keys(), "missing grant")
    return observed


def check(title, inventory, evidence, images):
    bindings = check_inventory(title, inventory, images)
    require(evidence.keys() == {"source_title_sha256", "runs"}
            and evidence["source_title_sha256"] == inventory["source_title_sha256"],
            "wrong evidence title")
    runs = evidence["runs"]
    require(isinstance(runs, list) and runs, "missing observations")
    covered = set()
    for run in runs:
        covered.update(check_run(run, bindings))
    require(covered == bindings.keys(), "inventory has unexercised rewards")
    return f"Consistent mappings: {len(covered)} across {len(runs)} observations. Offline review only."


def main(args):
    if len(args) != 4:
        print("Usage: reward_preflight.py TITLE INVENTORY EVIDENCE IMAGES", file=sys.stderr)
        return 2
    try:
        title, inventory, evidence, images = map(Path, args)
        result = check(title.read_bytes(), read_json(inventory.read_bytes()),
                       read_json(evidence.read_bytes()), images)
    except Mismatch as error:
        print(f"Review failed: {error}", file=sys.stderr)
        return 1
    except (OSError, ValueError, TypeError, KeyError, AttributeError, RecursionError, OverflowError, IndexError):
        print("Cannot read review inputs or invalid structure.", file=sys.stderr)
        return 1
    print(result)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
