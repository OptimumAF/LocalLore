"""Synthetic projections only. No player, package or private collection is opened."""
import base64
import hashlib
import io
import json
import tempfile
import unittest
from contextlib import redirect_stderr, redirect_stdout
from copy import deepcopy
from pathlib import Path

from reward_preflight import Mismatch, check, main, read_json


class Review(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.images = Path(temp.name)
        self.asset = b"synthetic bytes, no image decoding"
        digest = hashlib.sha256(self.asset).hexdigest()
        self.file = self.images / (digest + ".webp")
        self.file.write_bytes(self.asset)
        publication = {"titleId": "a" * 32, "edition": 2}
        self.definition = {"kind": "story", "publication": publication}
        self.binding = {"id": "badge", "actor": "ana", "variant": "first", "sha256": digest,
                        "requires": {"effect": "discovered", "fact": "bridge"}}
        self.inventory = {**publication, "rewards": [self.binding]}
        self.event = {"scope": {"story": "run1", "branch": "left"}, "sequence": 3,
                      "status": "committed", "outcome": {"actor": "ana", **self.binding["requires"]}}
        self.grant = {key: value for key, value in self.binding.items() if key != "requires"}
        self.grant.update(sequence=3, scope=dict(self.event["scope"]))
        self.run = {"story": "run1", "lineage": [{"branch": "root", "through": 2},
                                               {"branch": "left", "through": 5}],
                    "events": [self.event], "grants": [self.grant]}
        self.evidence = {"runs": [self.run]}
        self.pin()

    def pin(self):
        self.title = json.dumps({"format": "locallore-creator-title", "version": 2,
                                 "definition": self.definition}).encode()
        digest = hashlib.sha256(self.title).hexdigest()
        self.inventory["source_title_sha256"] = self.evidence["source_title_sha256"] = digest

    def review(self):
        return check(self.title, self.inventory, self.evidence, self.images)

    def test_fork_inherits_once_and_sibling_stays_empty(self):
        child = deepcopy(self.run)
        child["lineage"].append({"branch": "later", "through": 8})
        child["events"].append(dict(self.event, sequence=7, scope={"story": "run1", "branch": "later"}))
        sibling = deepcopy(self.run)
        sibling["lineage"][-1]["branch"] = "right"
        sibling.update(events=[], grants=[])
        self.evidence["runs"].extend([child, sibling])
        self.assertIn("1 across 3", self.review())
        sibling["grants"].append(self.grant)
        with self.assertRaisesRegex(Mismatch, "without eligible"):
            self.review()

    def test_distinct_actor_with_same_variant_and_condition(self):
        self.inventory["rewards"].append(dict(self.binding, id="token", actor="anna"))
        self.run["events"].insert(0, dict(self.event, sequence=1,
            scope={"story": "run1", "branch": "root"},
            outcome=dict(self.event["outcome"], actor="anna")))
        self.run["grants"].append(dict(self.grant, id="token", actor="anna", sequence=1,
                                       scope={"story": "run1", "branch": "root"}))
        self.assertIn("2 across 1", self.review())
        self.run["grants"][1]["scope"]["branch"] = "left"
        with self.assertRaises(Mismatch):
            self.review()

    def test_early_or_duplicate_or_repeated_source(self):
        self.run["events"].append(dict(self.event, sequence=5))
        for at in [2, 4, 5, True]:
            self.grant["sequence"] = at
            with self.assertRaises(Mismatch):
                self.review()
        self.grant["sequence"] = 3
        self.run["grants"].append(self.grant)
        with self.assertRaisesRegex(Mismatch, "duplicate"):
            self.review()

    def test_wrong_story_branch_actor_or_observed_art(self):
        for row, field, value in [
            (self.event["scope"], "story", "other"),
            (self.event["scope"], "branch", "right"),
            (self.event["scope"], "branch", "root"),
            (self.event["outcome"], "actor", "anna"),
            (self.event["outcome"], "fact", "other"),
            (self.event["outcome"], "effect", "said"),
            (self.event, "status", "failed"),
            (self.grant["scope"], "branch", "root"),
            (self.grant, "variant", "second"),
            (self.grant, "actor", "anna"),
            (self.grant, "sha256", "b" * 64),
            (self.inventory, "edition", 1),
            (self.evidence, "source_title_sha256", "b" * 64),
        ]:
            with self.subTest(field=field):
                original, row[field] = row[field], value
                with self.assertRaises(Mismatch):
                    self.review()
                row[field] = original

    def test_exact_rank_and_unearned(self):
        self.binding["requires"] = {"effect": "learned", "ability": "repair", "rank": 2}
        self.event["outcome"] = dict(self.binding["requires"], actor="ana")
        self.review()
        self.event["outcome"]["rank"] = 1
        with self.assertRaisesRegex(Mismatch, "without eligible"):
            self.review()
        self.run["grants"].clear()
        with self.assertRaisesRegex(Mismatch, "unexercised"):
            self.review()

    def test_missing_grant(self):
        self.run["grants"].clear()
        with self.assertRaisesRegex(Mismatch, "missing grant"):
            self.review()

    def test_visible_before_earning(self):
        uri = "data:image/webp;base64," + base64.b64encode(self.asset).decode()
        for part in [{"sceneImages": [{"src": uri}]}, {"castDirectory": [{"portrait": uri}]}]:
            self.definition.update(part)
            self.pin()
            with self.assertRaisesRegex(Mismatch, "ungated"):
                self.review()
            self.definition.pop(next(iter(part)))

    def test_inventory_coverage_and_integrity(self):
        extra = self.images / "extra.webp"
        extra.write_bytes(b"unmapped")
        with self.assertRaisesRegex(Mismatch, "unmapped asset"):
            self.review()
        extra.unlink()
        self.file.write_bytes(b"changed")
        with self.assertRaisesRegex(Mismatch, "changed asset"):
            self.review()

    def test_cli_counts_and_failure(self):
        inputs = self.images
        # Separate input files from the single-purpose image directory.
        self.images = inputs / "images"
        self.images.mkdir()
        self.file.rename(self.images / self.file.name)
        title, mapping, evidence = [inputs / entry for entry in ("title", "mapping", "observed")]
        title.write_bytes(self.title)
        mapping.write_text(json.dumps(self.inventory), encoding="utf-8")
        evidence.write_text(json.dumps(self.evidence), encoding="utf-8")
        args = [title, mapping, evidence, self.images]
        output = io.StringIO()
        with redirect_stdout(output):
            self.assertEqual(main(args), 0)
        self.assertEqual(output.getvalue(), "Consistent mappings: 1 across 1 observations. Offline review only.\n")
        self.grant["actor"] = "private"
        evidence.write_text(json.dumps(self.evidence), encoding="utf-8")
        errors = io.StringIO()
        with redirect_stderr(errors):
            self.assertEqual(main(args), 1)
        self.assertNotIn("private", errors.getvalue())

    def test_duplicate_fields_and_private_errors(self):
        with self.assertRaisesRegex(Mismatch, "duplicate JSON"):
            read_json(b'{"id":1,"id":2}')
        messages = io.StringIO()
        with redirect_stderr(messages):
            self.assertEqual(main([self.images / "private"] * 4), 1)
        self.assertNotIn("private", messages.getvalue())


if __name__ == "__main__":
    unittest.main()
