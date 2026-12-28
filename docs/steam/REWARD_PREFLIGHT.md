# Private reward review before migration

For [M13.22](https://github.com/OptimumAF/LocalLore/issues/1350), check one numbered Studio title at a time. Keep all inputs in a private directory on D: outside source, staging and distribution. From the repository root with Python 3.11 or later, supply four paths.

```powershell
python -B scripts/reward_preflight.py $title $inventory $evidence $images
```

The offline check prints counts or a short diagnostic. Exit 0 means the supplied observations agree with the mapping. The current portable format has no earned gallery. These review inputs have no runtime or packaging role. Leave missing evidence outstanding and keep all mappings and observations off public trackers.

1. Start with the exact bytes of an already validated Studio `.locallore-title` export. Copy its publication ID and edition into the inventory. Record the SHA-256 of the whole file in both documents.
2. Prepare a private inventory from the original design. Use exact actor IDs and variants. Place only the reviewed assets in the image directory, each named `<lowercase SHA-256>.webp`. A changed or extra file fails the check. The script also rejects identical reward bytes in ungated Studio portraits and scene illustrations. Review re-encoded images visually.
3. Record observed grants independently of the inventory. Use accepted events and committed turn status from the same campaign. Never infer an observed grant from a prerequisite or an inventory row.
4. Include a fresh start and an earlier or sibling branch with no grant alongside the positive observations. Verify cold resume, offline play, transfers and edition changes separately.

## Example inventory

The examples below are synthetic, with placeholders for digests. See the [dry checks](../../scripts/test_reward_preflight.py) for executable fixtures.

```json
{
  "titleId": "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa",
  "edition": 2,
  "source_title_sha256": "<title digest>",
  "rewards": [{
    "id": "badge", "actor": "ana", "variant": "first", "sha256": "<image digest>",
    "requires": {"effect": "discovered", "fact": "bridge"}
  }]
}
```

Each ID and actor–variant pair must be unique. The checker supports three exact [Effect](../../crates/locallore/src/contracts.rs) conditions. Use `discovered` with `fact`, `learned` with `ability` and `rank`, or `ability_used` with `ability` and `cost`. Leave compound conditions, relationship checks and other unsupported prerequisites for individual review. Do not convert proposals, dialogue or refusals into accepted effects.

## Example observations

```json
{
  "source_title_sha256": "<title digest>",
  "runs": [{
    "story": "run1",
    "lineage": [{"branch": "root", "through": 2}, {"branch": "left", "through": 5}],
    "events": [{
      "scope": {"story": "run1", "branch": "left"}, "sequence": 3, "status": "committed",
      "outcome": {"effect": "discovered", "actor": "ana", "fact": "bridge"}
    }],
    "grants": [{
      "id": "badge", "actor": "ana", "variant": "first", "sha256": "<image digest>",
      "scope": {"story": "run1", "branch": "left"}, "sequence": 3
    }]
  }]
}
```

Use the campaign story ID and independently recorded ancestry. Each parent limit is the next fork revision, inclusive. The last limit is the observed head. Here root contributes revisions 1–2 and left contributes 3–5. Include all relevant accepted events in ascending order, including inherited ones. Project `scope`, `sequence` and `outcome` from AcceptedEvent and `status` from its turn. Omit transcripts. A run with no relevant changes and no unlocks has empty event and grant lists.

Each grant references the first eligible event in that history. Preserve its original scope on inheritance. Record one row per actual grant, including duplicates. Each mapping needs a matching observation across the supplied histories.

The operator must verify provenance, completeness, rights, authored intent, actual displayed art and real gameplay separately. Run only synthetic checks with `python -B -m unittest discover -s scripts -p test_reward_preflight.py`.
