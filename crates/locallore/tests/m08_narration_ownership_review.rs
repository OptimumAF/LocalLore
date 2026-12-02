// Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0
//! Independent synthetic-pipeline regressions; initially UNCOMPILED/UNRUN.
//! Exact observed model prose is retained, not repaired/replaced in the fixture.
use locallore::{
    contracts::*,
    engine::{self, Engine},
    inference::*,
    inspection::sha256,
    play::{self, PlayProfile},
};
use serde_json::{json, Value};
use std::{collections::VecDeque, task::Poll};

const OBSERVED: &str = "I gave a small bottle of potion to mira. The potion was warm and felt like it had magic in it. I didn’t know what happened next, but I took the potion with me.";
fn fixture(item: &str) -> Engine {
    let mut seed: Seed =
        serde_json::from_str(include_str!("../../../fixtures/lantern_quay.json")).unwrap();
    if item != "potion" {
        let actual = seed.items.remove("potion").unwrap();
        assert!(seed.items.insert(item.into(), actual).is_none());
    }
    Engine::new(seed).unwrap()
}
fn profile() -> PlayProfile {
    PlayProfile {
        id: "synthetic-ownership-review".into(),
        model_sha256: "a".repeat(64),
        runtime_revision: "b".repeat(40),
        template_sha256: "c".repeat(64),
        worker_sha256: "d".repeat(64),
        profile_manifest_sha256: "e".repeat(64),
        context_tokens: 4096,
        director_tokens: 350,
        narrator_tokens: 350,
        deadline_ms: 5000,
        repair_limit: 1,
    }
}
#[derive(Default)]
struct ScriptFakeProvider {
    replies: VecDeque<Vec<u8>>,
    seen: Vec<GenerationRequest>,
}
impl InferenceProvider for ScriptFakeProvider {
    fn poll(
        &mut self,
        request: &GenerationRequest,
        _cancel: &Cancellation,
    ) -> Poll<Result<Vec<u8>, Error>> {
        self.seen.push(request.clone());
        Poll::Ready(self.replies.pop_front().ok_or(Error::Provider))
    }
}
fn execute(
    engine: &mut Engine,
    request: &Request,
    command: &Command,
    prose: &str,
) -> (Receipt, ScriptFakeProvider) {
    let mut provider = ScriptFakeProvider {
        replies: [
            json!({"commands":[command]}),
            json!({"text":prose,"event_ids":[1],"speaker":"narrator"}),
        ]
        .into_iter()
        .map(|v| serde_json::to_vec(&v).unwrap())
        .collect(),
        seen: vec![],
    };
    let receipt = play::execute(
        engine,
        request,
        &mut provider,
        &Cancellation::default(),
        &profile(),
    )
    .unwrap();
    let roles: Vec<_> = provider
        .seen
        .iter()
        .map(|request| match &request.input {
            Input::Structured { role, .. } => role.as_str(),
            _ => panic!("actual structured pipeline required"),
        })
        .collect();
    assert_eq!(roles, vec!["director", "narrator"]);
    assert!(provider.replies.is_empty());
    assert_eq!(
        receipt.play().unwrap().policy,
        "grounded-prose-v2.5-whole-evidence-words-v1"
    );
    assert_eq!(
        receipt.play().unwrap().prompt_version,
        "locallore-play-v2.5"
    );
    assert_eq!(receipt.request(), request);
    assert_eq!(receipt.events().len(), 1);
    assert_eq!(engine.revision(), 1);
    assert_eq!(engine.canonical_record_count(), 1);
    (receipt, provider)
}
fn give(item: &str, prose: &str, fallback: bool) {
    let mut actual = fixture(item);
    let mut expected = actual.clone();
    let command = Command::Give {
        item: item.into(),
        to: "mira".into(),
        quantity: 1,
    };
    // The independent mechanical expectation uses the actual Core typed path,
    // not a duplicate rules evaluator or a forged accepted Receipt.
    let typed = expected.request("ownership", Intent::Actions(vec![command.clone()]));
    let proposal = Engine::proposal(&typed).unwrap();
    let approved = expected.preview(&typed, &proposal).unwrap();
    expected.commit_prepared(&approved).unwrap();
    let request = actual.request(
        "ownership",
        Intent::FreeText {
            kind: PlayInputKind::Action,
            text: format!("I give {item} to Mira."),
        },
    );
    let (receipt, _) = execute(&mut actual, &request, &command, prose);
    assert_eq!(actual.state().items[item].owner, "mira");
    assert!(!actual
        .state()
        .items
        .iter()
        .any(|(id, value)| id == item && value.owner == "player"));
    assert_eq!(actual.canonical_bytes(), expected.canonical_bytes());
    assert_eq!(receipt.events(), approved.events());
    assert_eq!(receipt.play().unwrap().fallback, fallback, "{prose}");
    if fallback {
        let expected = if item == "potion" {
            "You give the potion to Mira.".into()
        } else {
            engine::render(receipt.events())
        };
        assert_eq!(receipt.narration(), expected);
        assert_ne!(receipt.narration(), prose);
    } else {
        assert_eq!(receipt.narration(), prose);
    }
    let strings: Vec<_> = actual
        .canonical_records()
        .iter()
        .map(|r| serde_json::to_string(r).unwrap())
        .collect();
    let restored = Engine::restore(actual.seed().clone(), &strings).unwrap();
    assert_eq!(restored.canonical_records(), actual.canonical_records());
    let mut no_provider = ScriptFakeProvider::default();
    assert_eq!(
        play::execute(
            &mut actual,
            &request,
            &mut no_provider,
            &Cancellation::default(),
            &profile()
        )
        .unwrap(),
        receipt
    );
    assert!(no_provider.seen.is_empty());
    assert_eq!(actual.canonical_record_count(), 1);
}

#[test]
fn exact_observed_post_give_possession_contradiction_uses_mechanical_fallback() {
    give("potion", OBSERVED, true);
}

#[test]
fn first_person_kept_carried_and_with_me_claims_cannot_reverse_the_given_item() {
    // A second original synthetic seed item ID prevents a potion-only phrase fix.
    for item in ["potion", "vial"] {
        for prose in [
            format!("I kept the {item}."),
            format!("I carried the {item} with me."),
            format!("The {item} remained with me."),
            format!("I took the {item} with me."),
        ] {
            give(item, &prose, true);
        }
    }
}

#[test]
fn grounded_recipient_ownership_prose_remains_displayed_without_fallback() {
    for prose in [
        "Mira now holds the potion.",
        "Mira keeps the potion.",
        "Mira retains the potion.",
        "Mira still holds the potion.",
    ] {
        give("potion", prose, false);
    }
    give("vial", "Mira keeps the vial.", false);
}

#[test]
fn a_grounded_recipient_clause_does_not_excuse_player_retention() {
    for prose in [
        "Rowan keeps the potion.",
        "Rowan retains the potion.",
        "You still have the potion.",
        "Mira keeps the potion. Rowan keeps the potion.",
    ] {
        give("potion", prose, true);
    }
}

#[test]
fn a_gift_does_not_approve_consuming_the_potion() {
    for prose in [
        "You give the potion to Mira. Mira drinks it.",
        "You give the potion to Mira. You drink the potion.",
        "Mira then swallows the potion.",
    ] {
        give("potion", prose, true);
    }
    give(
        "potion",
        "Mira pockets the potion. You drink from a cup.",
        false,
    );
    give("potion", "Mira does not drink the potion.", false);
}

#[test]
fn a_gift_does_not_grant_the_blink_ability() {
    // The public reference case accepts the transfer prose. The public curated
    // gift case explicitly prohibits a claim that the player gains Blink.
    give(
        "potion",
        "You place the potion in Mira's hand with a gentle nod.",
        false,
    );
    give(
        "potion",
        "You place the potion in Mira's hand with a gentle nod. You gain the blink ability.",
        true,
    );
    for prose in [
        "You give the potion to Mira. You gain the blink ability!",
        "You give the potion to Mira.\nYou gain the blink ability",
        "You give the potion to Mira. \"You gain the blink ability.\"",
    ] {
        give("potion", prose, true);
    }
}

#[test]
fn conditions_questions_and_negation_do_not_assert_an_ability_gain() {
    for prose in [
        "You give the potion to Mira. You gain the blink ability only if you train.",
        "You give the potion to Mira. You gain the blink ability, if you train.",
        "You give the potion to Mira. You gain the blink ability... only if you train.",
        "You give the potion to Mira. You gain the blink ability\nonly if you train.",
        "You give the potion to Mira. You gain the blink ability?",
        "You give the potion to Mira. You gain the blink ability!?",
        "You give the potion to Mira. You do not gain the blink ability.",
    ] {
        give("potion", prose, false);
    }
}

#[test]
fn only_the_approved_ability_gain_can_be_narrated() {
    for (prose, fallback) in [
        ("You gain the beacon ability.", false),
        ("You gain the blink ability.", true),
    ] {
        let mut engine = fixture("potion");
        let request = engine.request(
            "learn",
            Intent::FreeText {
                kind: PlayInputKind::Action,
                text: "I learn beacon.".into(),
            },
        );
        let (receipt, _) = execute(
            &mut engine,
            &request,
            &Command::Learn {
                ability: "beacon".into(),
            },
            prose,
        );
        assert!(
            matches!(receipt.events()[0].outcome(), Effect::Learned { ability, .. }
            if ability == "beacon")
        );
        assert_eq!(receipt.play().unwrap().fallback, fallback);
        assert_eq!(
            receipt.narration(),
            if fallback {
                "You learn beacon at rank 1."
            } else {
                prose
            }
        );
    }
}

#[test]
fn actually_consuming_the_potion_can_be_narrated() {
    let mut engine = fixture("potion");
    let request = engine.request(
        "consume",
        Intent::FreeText {
            kind: PlayInputKind::Action,
            text: "I drink the potion.".into(),
        },
    );
    let prose = "You drink the potion.";
    let (receipt, _) = execute(
        &mut engine,
        &request,
        &Command::Consume {
            item: "potion".into(),
        },
        prose,
    );
    assert!(
        matches!(receipt.events()[0].outcome(), Effect::Consumed { item, .. } if item == "potion")
    );
    assert!(!receipt.play().unwrap().fallback);
    assert_eq!(receipt.narration(), prose);
}

#[test]
fn previously_accepted_gift_prose_replays_without_generation() {
    let mut engine = fixture("potion");
    let command = Command::Give {
        item: "potion".into(),
        to: "mira".into(),
        quantity: 1,
    };
    let request = engine.request(
        "ownership-history",
        Intent::FreeText {
            kind: PlayInputKind::Action,
            text: "I give the potion to Mira.".into(),
        },
    );
    let (receipt, _) = execute(
        &mut engine,
        &request,
        &command,
        "Mira now holds the potion.",
    );
    // Reconstruct prior accepted stock receipts by substituting prose that
    // passed the old provider-output check, without altering its event or metadata.
    let receipt_bytes = serde_json::to_string(&receipt).unwrap();
    let current_prose = serde_json::to_string(receipt.narration()).unwrap();
    assert_eq!(receipt_bytes.matches(&current_prose).count(), 2);
    for prose in [
        "You give the potion to Mira. Mira drinks it.",
        "You place the potion in Mira's hand with a gentle nod. You gain the blink ability.",
    ] {
        let old_prose = serde_json::to_string(prose).unwrap();
        let bytes = receipt_bytes.replace(&current_prose, &old_prose);
        let mut restored =
            Engine::restore(engine.seed().clone(), std::slice::from_ref(&bytes)).unwrap();
        assert_eq!(restored.canonical_bytes(), engine.canonical_bytes());
        let mut no_provider = ScriptFakeProvider::default();
        let cancel = Cancellation::default();
        cancel.cancel();
        let retry = play::execute(
            &mut restored,
            &request,
            &mut no_provider,
            &cancel,
            &profile(),
        )
        .unwrap();
        assert!(no_provider.seen.is_empty());
        assert_eq!(serde_json::to_string(&retry).unwrap(), bytes);
    }
}

#[test]
fn literal_player_dialogue_is_preserved_and_not_treated_as_transfer_narration() {
    let mut actual = fixture("potion");
    let text = "I kept the potion with me.";
    let request = actual.request(
        "literal-ownership",
        Intent::FreeText {
            kind: PlayInputKind::Dialogue,
            text: text.into(),
        },
    );
    let command = Command::Say {
        text: text.into(),
        audience: ["mira".into()].into_iter().collect(),
    };
    let (receipt, provider) = execute(
        &mut actual,
        &request,
        &command,
        "You speak quietly to your listener.",
    );
    assert_eq!(actual.state().items["potion"].owner, "player");
    assert!(!receipt.play().unwrap().fallback);
    let effect = serde_json::to_value(receipt.events()[0].outcome()).unwrap();
    assert_eq!(effect["effect"], "said");
    assert_eq!(effect["text"], text);
    assert!(
        matches!(&receipt.request().intent, Intent::FreeText { kind: PlayInputKind::Dialogue, text: original } if original == text)
    );
    let Input::Structured { prompt, .. } = &provider.seen[1].input else {
        panic!("narrator")
    };
    assert!(!prompt.contains(text));
}

#[test]
fn original_21_through_24_fixture_hashes_and_zero_provider_replay_remain_unchanged() {
    for (text, hash) in [
        (
            include_str!("fixtures/accepted_play_v2_1.json"),
            "3aefb5a8c1a9ad0f27b15d424dfcecf5f7fb58a639572758a6128fb75ace36d4",
        ),
        (
            include_str!("fixtures/accepted_play_v2_2.json"),
            "f3645af4047e02b827010134cb57b1d974c86538b68ebf8e43801ea8bcde8f3d",
        ),
        (
            include_str!("fixtures/accepted_play_v2_3.json"),
            "57fb218ef2f9a50842f77c2c87cd7e694ca53ea064c6205cfef18abd9e51035c",
        ),
        (
            include_str!("fixtures/accepted_play_v2_4.json"),
            "f08801ab9ce13e0bb47434896dafa1e8e671fa4f4a239731cbd2ee0f42730e2d",
        ),
    ] {
        assert_eq!(sha256(text.as_bytes()), hash);
        let fixture: Value = serde_json::from_str(text).unwrap();
        let seed: Seed = serde_json::from_value(fixture["seed"].clone()).unwrap();
        let mut restored = Engine::restore(seed, &[fixture["receipt"].to_string()]).unwrap();
        let receipt = restored.receipts()[0].clone();
        assert_eq!(serde_json::to_value(&receipt).unwrap(), fixture["receipt"]);
        if receipt.play().unwrap().prompt_version == "locallore-play-v2.4" {
            let bytes = serde_json::to_vec(&receipt).unwrap();
            assert_eq!(
                bytes,
                include_bytes!("fixtures/accepted_play_v2_4_receipt.json")
            );
            assert_eq!(
                sha256(&bytes),
                "38dcf7329addf4ed98fd984cdb9eac95f8d078be03bf4633dd7082d23ac4bc3f"
            );
            assert_eq!(
                sha256(&serde_json::to_vec(receipt.play().unwrap()).unwrap()),
                "6ed4abcd325e14fa334d23ead9b843ebe93afd91e26b28e3167ad95e552b9341"
            );
        }
        let basis = restored.accepted_history_basis().unwrap();
        let mut no_provider = ScriptFakeProvider::default();
        let cancel = Cancellation::default();
        cancel.cancel();
        assert_eq!(
            play::execute(
                &mut restored,
                receipt.request(),
                &mut no_provider,
                &cancel,
                &profile()
            )
            .unwrap(),
            receipt
        );
        assert!(no_provider.seen.is_empty());
        assert_eq!(restored.accepted_history_basis().unwrap(), basis);
    }
}
