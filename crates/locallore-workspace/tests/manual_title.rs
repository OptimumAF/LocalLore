use locallore::{
    contracts::Scope,
    host::{Host, WorkspaceForkRequest},
};
use serde_json::{json, Value};

fn call(host: &Host, command: Value) -> Value {
    let wire = serde_json::to_vec(&json!({"version":1,"command":command})).unwrap();
    let reply = host.call(&wire);
    assert_eq!(reply["status"], "ok", "{reply}");
    reply["data"].clone()
}

fn speak(host: &Host, session: &Value, scope: &Value, speaker: &Value, at: u64, text: &str) {
    let turn = format!("exchange-{at}");
    assert_eq!(
        call(
            host,
            json!({"op":"submit","mode":"accepted","session":session,"request":{
                "version":1,"scope":scope,"turn":turn,"expected_revision":at,
                "intent":{"kind":"dialogue","value":{"text":text,"audience":[speaker]}}
            }})
        )["phase"],
        "queued"
    );
    assert_eq!(
        call(
            host,
            json!({"op":"prepare","session":session,"scope":scope,"turn":turn})
        )["phase"],
        "ready"
    );
    let committed = call(
        host,
        json!({"op":"commit","session":session,"scope":scope,"turn":turn}),
    );
    assert_eq!(committed["phase"], "committed");
    assert_eq!(
        committed["receipt"]["events"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()["outcome"]["speaker"],
        *speaker
    );
}

fn garden_fixture() -> (Value, Value) {
    let input = json!({"version":1,"profile":"narrative_v1","premise":"A keeper shows you a glass garden.",
        "player_name":"You","player_description":"","presentation":{"version":1,"tone":"plain","excluded_phrases":[]},
        "cast":[{"name":"Rhea","description":"A patient keeper of the garden."}]});
    let proposal = json!({"version":1,"player_location":0,"routes":[],"beliefs":[],"possessions":[],
        "locations":[{"name":"Glass garden","description":"Come in before the glass doors close."}],
        "characters":[{"name":"Rhea","description":"A patient keeper of the garden.","location":0,"known_by":[0,1]}],
        "facts":[{"text":"The glass garden opens after dusk.","known_by":[0,1],"discoverable_at":null}]});
    (input, proposal)
}

#[test]
fn library_recap_keeps_held_trial_with_goal_until_it_is_set_aside() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let db = std::env::temp_dir().join(format!("locallore-held-trial-recap-{unique}.sqlite"));
    let host = locallore_workspace::open(&db, false).unwrap();
    let (input, proposal) = garden_fixture();
    let review = call(
        &host,
        json!({
            "op":"authoring_manual_review","input":input,"proposal":proposal,"title":"Dusk in the garden",
            "creator_kind":"story","creator_rules":{"keyword_book":[],"stats":[],"endings":[],
                "practical_objects":[{"name":"Swatch","affordances":["Feel a raised cord"],
                    "place":"Glass garden","keeper":"lead"}]}
        }),
    );
    let opened = call(
        &host,
        json!({
            "op":"authoring_create","job":review["job"],"review_sha256":review["review_sha256"],
            "creation_id":"1345bdf4665946d39bda01c9e1d1443f"
        }),
    );
    let session = &opened["session"];
    let scope = &opened["scope"];
    let speaker = &review["cast"][0]["id"];
    let recap = || {
        let mut store = locallore_storage::Store::open_read_only(&db).unwrap();
        let scope = serde_json::from_value(scope.clone()).unwrap();
        let episode = store.resume(&scope).unwrap();
        locallore::episode_recap::project(&episode.engine)
            .unwrap()
            .unwrap()
    };

    speak(
        &host,
        session,
        scope,
        speaker,
        0,
        "My goal is to help our guests see the display from the doorway.",
    );
    speak(
        &host,
        session,
        scope,
        speaker,
        3,
        "I close my eyes and run my knuckle along both edges of the swatch to see if they feel different.",
    );
    speak(
        &host,
        session,
        scope,
        speaker,
        6,
        "Don't start the trial yet. Wait for my cue.",
    );
    let held = recap();
    assert_eq!(
        held.waiting.as_deref(),
        Some("Trial paused with Rhea. Swatch · Feel a raised cord. Rhea at the two edges of the swatch. Waiting for a fresh cue.")
    );
    assert!(!held.completed);
    speak(
        &host,
        session,
        scope,
        speaker,
        9,
        "Rhea, when does the glass garden open?",
    );
    let resumed = recap();
    assert_eq!(resumed.waiting, held.waiting);
    assert_eq!(resumed.goal, held.goal);
    assert!(resumed.goal.as_deref().unwrap().contains("see the display"));
    assert!(!resumed.completed);

    speak(&host, session, scope, speaker, 12, "Never mind the trial.");
    let cancelled = recap();
    let card = serde_json::to_string(&cancelled).unwrap();
    assert!(!card.contains("Trial paused"), "{card}");
    assert!(!card.contains("fresh cue"), "{card}");
    assert_eq!(cancelled.goal, resumed.goal);
    assert!(!cancelled.completed);
    drop(host);
    std::fs::remove_file(db).unwrap();
}

#[test]
fn introduced_detail_answer_uses_the_speakers_witnessed_source() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let db = std::env::temp_dir().join(format!("locallore-detail-memory-{unique}.sqlite"));
    let host = locallore_workspace::open(&db, false).unwrap();
    let (mut input, mut proposal) = garden_fixture();
    input["cast"].as_array_mut().unwrap().push(json!({
        "name":"Lenn","description":"A gardener mending a door."
    }));
    proposal["characters"].as_array_mut().unwrap().push(json!({
        "name":"Lenn","description":"A gardener mending a door.","location":0,"known_by":[0,2]
    }));
    let review = call(
        &host,
        json!({
            "op":"authoring_manual_review","input":input,"proposal":proposal,"title":"Dusk in the garden",
            "creator_kind":"story","creator_rules":{"keyword_book":[],"stats":[],"endings":[]}
        }),
    );
    let opened = call(
        &host,
        json!({
            "op":"authoring_create","job":review["job"],"review_sha256":review["review_sha256"],
            "creation_id":"8088e7dda68240858ba675c4d893225e"
        }),
    );
    let rhea = review["cast"][0]["id"].as_str().unwrap();
    let lenn = review["cast"][1]["id"].as_str().unwrap();
    let scope = &opened["scope"];
    let session = &opened["session"];
    let original = "There is a rail by the gate.";
    let reply = "The rail is by the gate.";
    let proposal = format!(
        "Open scene: {}",
        json!({
            "act":"observe","detail":"rail","line":reply,"original":original
        })
    );
    call(
        &host,
        json!({"op":"submit","mode":"accepted","session":session,"request":{
            "version":1,"scope":scope,"turn":"introduced-rail","expected_revision":0,
            "intent":{"kind":"dialogue","value":{"text":proposal,"audience":[rhea],
                "interpretation":{"original":original,"label":"Try this observation","model_profile":"fixture-model"}}}
        }}),
    );
    call(
        &host,
        json!({"op":"prepare","session":session,"scope":scope,"turn":"introduced-rail"}),
    );
    let committed = call(
        &host,
        json!({"op":"commit","session":session,"scope":scope,"turn":"introduced-rail"}),
    );
    assert_eq!(committed["phase"], "committed");
    let source = committed["receipt"]["events"][1]["sequence"]
        .as_u64()
        .unwrap();
    assert_eq!(committed["receipt"]["events"][2]["outcome"]["text"], reply);

    let scope = serde_json::from_value(scope.clone()).unwrap();
    let followup = "Would the rail keep people on the trail or pinch the gate?";
    let scene = |host: &Host, opened: &Value, revision, speaker, draft, listeners: &[String]| {
        host.creator_wayfinding_scene(
            opened["session"].as_str().unwrap(),
            &serde_json::from_value(opened["scope"].clone()).unwrap(),
            revision,
            speaker,
            draft,
            listeners,
        )
        .ok()
        .expect("reviewed native scene")
    };
    let evidence = Some((source, "rail".to_owned(), reply.to_owned()));
    let recalled = scene(&host, &opened, 3, rhea, followup, &[]);
    assert_eq!(recalled.own_detail_acknowledgment, evidence);
    assert!(serde_json::to_value(recalled)
        .unwrap()
        .get("own_detail_acknowledgment")
        .is_none());
    assert!(scene(&host, &opened, 3, lenn, followup, &[])
        .own_detail_acknowledgment
        .is_none());
    assert!(scene(&host, &opened, 3, rhea, followup, &[lenn.to_owned()])
        .own_detail_acknowledgment
        .is_none());
    assert!(
        scene(&host, &opened, 3, rhea, "Would the trail be firm?", &[])
            .own_detail_acknowledgment
            .is_none()
    );

    let child = host
        .fork_branch(
            session.as_str().unwrap(),
            &WorkspaceForkRequest {
                parent: scope,
                child_branch: "before-rail".into(),
                expected_parent_revision: 3,
                at_revision: 0,
            },
            &|| false,
        )
        .unwrap();
    let sibling = call(&host, json!({"op":"resume","scope":child.scope}));
    assert!(scene(&host, &sibling, 0, rhea, followup, &[])
        .own_detail_acknowledgment
        .is_none());
    drop(host);

    let host = locallore_workspace::open(&db, false).unwrap();
    let opened = call(&host, json!({"op":"resume","scope":opened["scope"]}));
    assert_eq!(
        scene(&host, &opened, 3, rhea, followup, &[]).own_detail_acknowledgment,
        evidence
    );
}

#[test]
fn detail_candidates_match_words_from_one_shared_evidence_row() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let db = std::env::temp_dir().join(format!("locallore-detail-names-{unique}.sqlite"));
    let host = locallore_workspace::open(&db, false).unwrap();
    let (input, mut proposal) = garden_fixture();
    proposal["locations"][0]["description"] = json!("The old trail curves toward the glass.");
    proposal["facts"] = json!([
        {"text":"A painted sign reads brass","known_by":[0,1],"discoverable_at":null},
        {"text":"hinge requests go to Rhea","known_by":[0,1],"discoverable_at":null},
        {"text":"The opal catch opens at dawn.","known_by":[1],"discoverable_at":null}
    ]);
    let review = call(
        &host,
        json!({
            "op":"authoring_manual_review","input":input,"proposal":proposal,"title":"Dusk in the garden"
        }),
    );
    let opened = call(
        &host,
        json!({
            "op":"authoring_create","job":review["job"],"review_sha256":review["review_sha256"],
            "creation_id":"ca2c4496c3254ad197ce2b2ecbeebea9"
        }),
    );
    let mut scene = host
        .creator_wayfinding_scene(
            opened["session"].as_str().unwrap(),
            &serde_json::from_value(opened["scope"].clone()).unwrap(),
            0,
            review["cast"][0]["id"].as_str().unwrap(),
            "I lay a rail across the path.",
            &[],
        )
        .ok()
        .expect("reviewed native scene");
    assert!(scene.has_established_detail("OLD TRAIL"));
    assert!(!scene.has_established_detail("rail"));
    assert!(!scene.has_established_detail("opal catch"));
    assert!(!scene.has_established_detail(""));

    scene.evidence = vec![
        "A painted sign reads brass".into(),
        "hinge requests go to Rhea".into(),
    ];
    assert!(scene.has_established_detail("brass"));
    assert!(scene.has_established_detail("hinge"));
    assert!(!scene.has_established_detail("brass hinge"));
}

#[test]
fn declared_cost_questions_use_only_facts_shared_by_the_participants() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let db = std::env::temp_dir().join(format!("locallore-authored-cost-{unique}.sqlite"));
    let host = locallore_workspace::open(&db, false).unwrap();

    let battery =
        "The spare battery could light the front room for two hours, leaving the annex dark.";
    let pump = "Running the pump costs a day of wages.";
    let (mut input, mut proposal) = garden_fixture();
    input["premise"] = json!("A workshop has to allocate its last battery before dark.");
    input["cast"] = json!([
        {"name":"Ren","description":"The shift keeper."},
        {"name":"Kit","description":"A visitor."}
    ]);
    proposal["locations"] = json!([{"name":"Workshop","description":"The lamps are still off."}]);
    proposal["characters"] = input["cast"].clone();
    for actor in proposal["characters"].as_array_mut().unwrap() {
        actor["location"] = json!(0);
        actor["known_by"] = json!([0, 1, 2]);
    }
    proposal["facts"] = json!([
        {"text":battery,"known_by":[0,1],"discoverable_at":null},
        {"text":pump,"known_by":[0,1,2],"discoverable_at":null},
        {"text":"Replacing the window costs a day of wages.","known_by":[1,2],"discoverable_at":null}
    ]);

    let review = call(
        &host,
        json!({"op":"authoring_manual_review","input":input,"proposal":proposal,"title":"Workshop Check"}),
    );
    let opened = call(
        &host,
        json!({"op":"authoring_create","job":review["job"],"review_sha256":review["review_sha256"],
            "creation_id":"126995518b694705963b876b122bdeca"}),
    );
    let session = opened["session"].as_str().unwrap();
    let scope = serde_json::from_value(opened["scope"].clone()).unwrap();
    let ren = review["cast"][0]["id"].as_str().unwrap();
    let kit = review["cast"][1]["id"].as_str().unwrap();
    let group = &[kit.to_owned()];
    let cost = |speaker: &str, draft: &str, listeners: &[String]| {
        host.creator_wayfinding_scene(session, &scope, 0, speaker, draft, listeners)
            .ok()
            .expect("reviewed native scene")
            .declared_cost
    };

    // Some(empty) requests an uncertainty answer. None leaves the turn to other handlers.
    for question in [
        "What would it cost the annex if we use the spare battery in the front room?",
        "Will the annex have lights if the spare battery goes to the front room?",
    ] {
        assert_eq!(
            cost(ren, question, &[]),
            Some(vec![battery.to_owned()]),
            "Ren, {question}"
        );
        assert_eq!(cost(kit, question, &[]), Some(vec![]), "Kit, {question}");
        assert_eq!(
            cost(ren, question, group),
            Some(vec![]),
            "Ren with Kit, {question}"
        );
    }
    assert_eq!(
        cost(ren, "What would it cost to run the pump?", group),
        Some(vec![pump.to_owned()])
    );
    for question in [
        "What would it cost to repair the bench tonight?",
        "Will the annex have lights if we repair the bench tonight?",
        "Will the workshop have heat if the spare battery goes to the front room?",
        "What would it cost to replace the window?",
    ] {
        assert_eq!(cost(ren, question, &[]), Some(vec![]), "{question}");
    }
    assert_eq!(
        cost(ren, "We used the spare battery in the front room.", &[]),
        None
    );
}

#[test]
fn gratitude_does_not_recruit_the_listener() {
    use locallore::host::creator_voice::WayfindingReading;

    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let db = std::env::temp_dir().join(format!("locallore-creator-thanks-{unique}.sqlite"));
    let host = locallore_workspace::open(&db, false).unwrap();
    let (input, proposal) = garden_fixture();
    let review = call(
        &host,
        json!({
            "op":"authoring_manual_review","input":input,"proposal":proposal,"title":"Dusk in the garden",
            "creator_kind":"story","creator_rules":{"keyword_book":[],"stats":[],"endings":[]}
        }),
    );
    let opened = call(
        &host,
        json!({
            "op":"authoring_create","job":review["job"],"review_sha256":review["review_sha256"],
            "creation_id":"85710d6481ae451caa4e7772992c3e51"
        }),
    );
    let speaker = review["cast"][0]["id"].as_str().unwrap();
    let session = opened["session"].as_str().unwrap();
    let scope = serde_json::from_value(opened["scope"].clone()).unwrap();
    for draft in [
        "Thank you for helping with the seedlings, Rhea.",
        "Rhea, I appreciate your help watering them.",
        "Thanks. Many thanks for the hand with the tray.",
    ] {
        let scene = host
            .creator_wayfinding_scene(session, &scope, 0, speaker, draft, &[])
            .ok()
            .expect("reviewed native scene");
        let reading: WayfindingReading = serde_json::from_value(json!({
            "intent":"recruit","decision":"stay_here","terms":draft
        }))
        .unwrap();
        assert!(scene.candidate(draft, &reading).is_none(), "{draft}");
    }
    for draft in [
        "Thanks for the earlier help. Could you cover the seedlings while I fetch water?",
        "Thank you, Rhea, please hold the tray while I open the door.",
        "Thanks for keeping watch and could you come with me to speak to the keeper?",
    ] {
        let scene = host
            .creator_wayfinding_scene(session, &scope, 0, speaker, draft, &[])
            .ok()
            .expect("reviewed native scene");
        let reading: WayfindingReading = serde_json::from_value(json!({
            "intent":"recruit","decision":"stay_here","terms":draft
        }))
        .unwrap();
        let accepted = scene.candidate(draft, &reading).unwrap();
        assert!(
            accepted.text.contains(draft.trim_end_matches(['.', '?'])),
            "{draft}"
        );
    }
    let draft = "Thank you for helping with the seedlings, Rhea.";
    speak(
        &host,
        &opened["session"],
        &opened["scope"],
        &review["cast"][0]["id"],
        0,
        draft,
    );
    let history = call(
        &host,
        json!({
            "op":"play_presentation_v2","scope":opened["scope"],"session":opened["session"],"expected_revision":3
        }),
    );
    assert_eq!(history["turns"][0]["intent"]["value"]["text"], draft);
    assert!(history["turns"][0]["creator"]["gameplay"]
        .as_array()
        .is_none_or(Vec::is_empty));
    assert!(history["player"]["creator"]["agreements"]
        .as_array()
        .is_none_or(Vec::is_empty));
    assert!(history["player"]["creator"]["custody"]
        .as_array()
        .is_none_or(Vec::is_empty));
}

#[test]
fn manual_title_resumes_separate_sessions_and_accepted_exchanges_without_a_model() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let db = std::env::temp_dir().join(format!("locallore-manual-title-{unique}.sqlite"));
    let host = locallore_workspace::open(&db, false).unwrap();
    let (input, proposal) = garden_fixture();
    let review = call(
        &host,
        json!({"op":"authoring_manual_review","input":input,"proposal":proposal,"title":"Dusk in the garden"}),
    );
    assert_eq!(call(&host, json!({"op":"workspace"}))["stories"], json!([]));
    let created = call(
        &host,
        json!({"op":"authoring_create","job":review["job"],"review_sha256":review["review_sha256"],
        "creation_id":"2468ace02468ace02468ace02468ace0"}),
    );
    assert_eq!(created["revision"], 0);
    let (scope, speaker) = (&created["scope"], &review["cast"][0]["id"]);
    speak(
        &host,
        &created["session"],
        scope,
        speaker,
        0,
        "When does the garden open?",
    );
    drop(host);

    let host = locallore_workspace::open(&db, false).unwrap();
    let saved = call(&host, json!({"op":"workspace"}));
    assert_eq!(saved["stories"][0]["title"], "Dusk in the garden");
    let opened = call(&host, json!({"op":"resume","scope":scope}));
    assert_eq!(opened["revision"], 2);
    speak(
        &host,
        &opened["session"],
        scope,
        speaker,
        2,
        "Do you remember what I asked?",
    );
    drop(host);

    let host = locallore_workspace::open(&db, false).unwrap();
    let opened = call(&host, json!({"op":"resume","scope":scope}));
    assert_eq!(opened["revision"], 4);
    let history = call(
        &host,
        json!({"op":"play_presentation_v2","scope":scope,"session":opened["session"],"expected_revision":4}),
    );
    assert_eq!(history["window"]["total"], 2);
    assert_eq!(
        history["turns"][0]["narration"],
        "The glass garden opens after dusk."
    );
    assert!(history["turns"][1]["narration"]
        .as_str()
        .unwrap()
        .contains("When does the garden open?"));
    let session = opened["session"].as_str().unwrap();
    let parent: Scope = serde_json::from_value(scope.clone()).unwrap();
    for (branch, boundary) in [("new-session", 0), ("edited-reply", 2)] {
        let child = host
            .fork_branch(
                session,
                &WorkspaceForkRequest {
                    parent: parent.clone(),
                    child_branch: branch.into(),
                    expected_parent_revision: 4,
                    at_revision: boundary,
                },
                &|| false,
            )
            .unwrap();
        assert_eq!(child.head_revision, boundary);
        let opened = call(&host, json!({"op":"resume","scope":child.scope}));
        let prefix = call(
            &host,
            json!({"op":"play_presentation_v2","scope":child.scope,"session":opened["session"],"expected_revision":boundary}),
        );
        assert_eq!(prefix["window"]["total"], boundary / 2);
        if boundary == 2 {
            assert_eq!(prefix["turns"][0], history["turns"][0]);
            speak(
                &host,
                &opened["session"],
                &opened["scope"],
                speaker,
                boundary,
                "Tell me what grows under the glass.",
            );
        }
    }
    let original = call(
        &host,
        json!({"op":"play_presentation_v2","scope":scope,"session":session,"expected_revision":4}),
    );
    assert_eq!(original, history);
    drop(host);

    let host = locallore_workspace::open(&db, false).unwrap();
    let child = json!({"story":scope["story"],"branch":"edited-reply"});
    let opened = call(&host, json!({"op":"resume","scope":child}));
    let edited = call(
        &host,
        json!({"op":"play_presentation_v2","scope":child,"session":opened["session"],"expected_revision":4}),
    );
    assert_eq!(edited["turns"][0], history["turns"][0]);
    assert_eq!(
        edited["turns"][1]["intent"]["value"]["text"],
        "Tell me what grows under the glass."
    );
    drop(host);
    std::fs::remove_file(db).unwrap();
}

#[test]
fn authored_rules_are_accepted_once_and_replay_at_the_fork_boundary() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let db = std::env::temp_dir().join(format!("locallore-creator-rules-{unique}.sqlite"));
    let (input, proposal) = garden_fixture();
    let host = locallore_workspace::open(&db, false).unwrap();
    let mut command = json!({
        "op":"authoring_manual_review","input":input,"proposal":proposal,"title":"Dusk in the garden",
        "creator_kind":"story",
        "creator_rules":{
            "keyword_book":[{"id":"glass-key","title":"Glass key","phrases":["glass key"],
                "note":"The glass key opens the east door."}],
            "stats":[{"id":"trust","name":"Trust","min":0,"max":3,"initial":0,"unit":"",
                "changes":[{"id":"present-key","phrase":"glass key","delta":2}]}],
            "endings":[{"id":"east-door","title":"The east door","epilogue":"You step into the garden.",
                "min_turns":3,"phrase":"","condition":{"stat":"trust","operator":"at_least","value":4}}]
        }
    });
    let invalid = host.call(
        json!({"version":1,"command":command})
            .to_string()
            .as_bytes(),
    );
    assert_eq!(invalid["error"], "InvalidCreatorRules");
    command["creator_rules"]["endings"][0]["condition"]["value"] = json!(3);
    let review = call(&host, command.clone());
    assert_eq!(review["creator_rules"], command["creator_rules"]);
    let created = call(
        &host,
        json!({
            "op":"authoring_create","job":review["job"],"review_sha256":review["review_sha256"],
            "creation_id":"1357ace01357ace01357ace01357ace0"
        }),
    );
    let session = &created["session"];
    let scope = &created["scope"];
    let speaker = &review["cast"][0]["id"];
    let present = |host: &Host, session: &Value, scope: &Value, revision: u64| {
        call(
            host,
            json!({"op":"play_presentation_v2","scope":scope,"session":session,"expected_revision":revision}),
        )
    };

    assert_eq!(
        present(&host, session, scope, 0)["player"]["creator"]["stats"][0]["value"],
        0
    );
    speak(
        &host,
        session,
        scope,
        speaker,
        0,
        "Does this eyeglass key open the door?",
    );
    let before = present(&host, session, scope, 3);
    assert_eq!(before["player"]["creator"]["notes"], json!([]));
    assert_eq!(before["player"]["creator"]["stats"][0]["value"], 0);
    speak(
        &host,
        session,
        scope,
        speaker,
        3,
        "Should I give you the Glass-key?",
    );
    let duplicate = call(
        &host,
        json!({"op":"commit","scope":scope,"session":session,"turn":"exchange-3"}),
    );
    assert_eq!(duplicate["phase"], "committed");
    let middle = present(&host, session, scope, 6);
    let state = &middle["player"]["creator"];
    assert_eq!(
        middle["turns"][1]["narration"],
        "The glass key opens the east door."
    );
    assert_eq!(middle["turns"][1]["creator"]["source"], 5);
    assert_eq!(state["notes"][0]["source"], 5);
    assert_eq!(state["stats"][0]["value"], 2);
    assert_eq!(state["stats"][0]["source"], 5);
    assert!(state.get("ending").is_none());

    speak(&host, session, scope, speaker, 6, "Here is the glass key.");
    let last = present(&host, session, scope, 9);
    let state = &last["player"]["creator"];
    assert_eq!(state["turns"], 3);
    assert_eq!(state["stats"][0]["value"], 3);
    assert_eq!(state["notes"][0]["source"], 5);
    assert_eq!(state["ending"]["source"], 8);
    assert_eq!(state["ending"]["epilogue"], "You step into the garden.");
    assert_eq!(last["turns"][2]["creator"]["ending"], state["ending"]);
    drop(host);

    let host = locallore_workspace::open(&db, false).unwrap();
    let opened = call(&host, json!({"op":"resume","scope":scope}));
    let session = &opened["session"];
    assert_eq!(present(&host, session, scope, 9), last);
    let rejected = host.call(json!({"version":1,"command":{"op":"submit","mode":"accepted","session":session,
        "request":{"version":1,"scope":scope,"turn":"past-ending","expected_revision":9,
            "intent":{"kind":"dialogue","value":{"text":"May we continue?","audience":[speaker]}}
        }
    }}).to_string().as_bytes());
    let rejected = if rejected["status"] == "ok" {
        host.call(json!({"version":1,"command":{"op":"prepare","session":session,"scope":scope,"turn":"past-ending"}}).to_string().as_bytes())
    } else {
        rejected
    };
    assert!(
        rejected["error"] == "Rule" || rejected["data"]["error"] == "Rule",
        "{rejected}"
    );

    for (branch, boundary, expected) in [("restart", 0, 0), ("new-direction", 6, 2)] {
        let child = host
            .fork_branch(
                session.as_str().unwrap(),
                &WorkspaceForkRequest {
                    parent: serde_json::from_value(scope.clone()).unwrap(),
                    child_branch: branch.into(),
                    expected_parent_revision: 9,
                    at_revision: boundary,
                },
                &|| false,
            )
            .unwrap();
        let opened = call(&host, json!({"op":"resume","scope":child.scope}));
        let view = present(&host, &opened["session"], &opened["scope"], boundary);
        let state = &view["player"]["creator"];
        assert_eq!(state["stats"][0]["value"], expected);
        assert_eq!(
            state["notes"].as_array().unwrap().len(),
            usize::from(boundary != 0)
        );
        assert!(state.get("ending").is_none());
    }
    drop(host);
    std::fs::remove_file(db).unwrap();
}

#[test]
fn authored_endings_identify_only_native_continuation_prompts_after_reopen() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let db = std::env::temp_dir().join(format!("locallore-ending-prompt-{unique}.sqlite"));
    let generic = "I’m listening. What would you like to do next?";
    let earlier = "Can we save the seed ledger?";
    for (index, (prior, closing, authored_fact, keyword, expected, continuation)) in [
        (Some(earlier), "Finish.", None, None, generic, true),
        (
            Some(earlier),
            "Finish before the tide.",
            None,
            None,
            "You said, “Can we save the seed ledger?” What would you like to return to?",
            true,
        ),
        (
            None,
            "Finish before the tide.",
            None,
            None,
            "We’ve only just started talking. What would you like me to remember?",
            true,
        ),
        (
            Some(earlier),
            "Can we finish?",
            None,
            None,
            "Tell me a little more about what you’re trying to find out.",
            true,
        ),
        (None, "Finish.", Some(generic), None, generic, false),
        (
            Some(earlier),
            "Finish.",
            None,
            Some(generic),
            generic,
            false,
        ),
        (
            Some(earlier),
            "Finish and tell me your name?",
            None,
            None,
            "I’m Rhea. What brought you here?",
            false,
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let (input, mut proposal) = garden_fixture();
        if let Some(fact) = authored_fact {
            proposal["facts"][0]["text"] = json!(fact);
        }
        let keywords = keyword.map_or_else(
            || json!([]),
            |note| json!([{"id":"last-word","title":"Last word","phrases":["finish"],"note":note}]),
        );
        let host = locallore_workspace::open(&db, false).unwrap();
        let reviewed = call(
            &host,
            json!({
                "op":"authoring_manual_review","input":input,"proposal":proposal,"title":"The glass garden",
                "creator_kind":"story",
                "creator_rules":{"keyword_book":keywords,"stats":[],"endings":[{
                    "id":"close","title":"The garden closes","epilogue":"You leave the garden.",
                    "min_turns":1,"phrase":"finish"
                }]}
            }),
        );
        let created = call(
            &host,
            json!({
                "op":"authoring_create","job":reviewed["job"],"review_sha256":reviewed["review_sha256"],
                "creation_id":format!("{index:032x}")
            }),
        );
        let scope = &created["scope"];
        let speaker = &reviewed["cast"][0]["id"];
        let session = &created["session"];
        if let Some(prior) = prior {
            speak(&host, session, scope, speaker, 0, prior);
        }
        speak(
            &host,
            session,
            scope,
            speaker,
            if prior.is_some() { 3 } else { 0 },
            closing,
        );
        drop(host);

        let host = locallore_workspace::open(&db, false).unwrap();
        let opened = call(&host, json!({"op":"resume","scope":scope}));
        let view = call(
            &host,
            json!({
                "op":"play_presentation_v2","scope":scope,"session":opened["session"],
                "expected_revision":opened["revision"]
            }),
        );
        let terminal = view["turns"].as_array().unwrap().last().unwrap();
        assert_eq!(terminal["narration"], expected);
        assert_eq!(
            terminal["creator"]["ending"],
            view["player"]["creator"]["ending"]
        );
        assert_eq!(
            terminal["creator"].get("continuation_prompt"),
            continuation.then_some(&Value::Bool(true)),
            "{closing}"
        );
    }
    std::fs::remove_file(db).unwrap();
}
