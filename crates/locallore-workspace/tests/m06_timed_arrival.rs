use locallore::host::{Host, WorkspaceForkRequest};
use serde_json::{json, Value};
use std::path::Path;

fn reply(host: &Host, command: Value) -> Value {
    host.call(&serde_json::to_vec(&json!({"version": 1, "command": command})).unwrap())
}

fn call(host: &Host, command: Value) -> Value {
    let reply = reply(host, command);
    assert_eq!(reply["status"], "ok", "{reply}");
    reply["data"].clone()
}

fn commit(host: &Host, opened: &Value, turn: &str, revision: u64, intent: Value) -> Value {
    let session = &opened["session"];
    let scope = &opened["scope"];
    call(
        host,
        json!({
            "op": "submit", "mode": "accepted", "session": session, "request": {
                "version": 1, "scope": scope, "turn": turn, "expected_revision": revision, "intent": intent
            }
        }),
    );
    let prepared = call(
        host,
        json!({"op":"prepare","session":session,"scope":scope,"turn":turn}),
    );
    assert_eq!(prepared["phase"], "ready", "{prepared}");
    let result = call(
        host,
        json!({"op":"commit","session":session,"scope":scope,"turn":turn}),
    );
    assert_eq!(result["phase"], "committed", "{result}");
    result["receipt"].clone()
}

fn actions(steps: Value) -> Value {
    json!({"kind": "actions", "value": steps})
}

fn view(host: &Host, opened: &Value, revision: u64) -> Value {
    call(
        host,
        json!({
            "op": "play_presentation_v2", "session": opened["session"], "scope": opened["scope"],
            "expected_revision": revision
        }),
    )
}

fn recap(db: &Path, opened: &Value) -> locallore::episode_recap::EpisodeRecap {
    let mut store = locallore_storage::Store::open_read_only(db).unwrap();
    let scope = serde_json::from_value(opened["scope"].clone()).unwrap();
    let episode = store.resume(&scope).unwrap();
    locallore::episode_recap::project(&episode.engine)
        .unwrap()
        .unwrap()
}

fn fork(host: &Host, opened: &Value, branch: &str, parent_head: u64, at: u64) -> Value {
    let child = host
        .fork_branch(
            opened["session"].as_str().unwrap(),
            &WorkspaceForkRequest {
                parent: serde_json::from_value(opened["scope"].clone()).unwrap(),
                child_branch: branch.into(),
                expected_parent_revision: parent_head,
                at_revision: at,
            },
            &|| false,
        )
        .unwrap();
    call(host, json!({"op":"resume","scope":child.scope}))
}

fn authoring_fixture() -> Value {
    json!({
        "op": "authoring_manual_review",
        "title": "The Last Pickup",
        "creator_kind": "story",
        "input": {
            "version": 1, "profile": "narrative_v1",
            "premise": "Two neighbors open a hall while the courier finishes a route.",
            "player_name": "Bo", "player_description": "",
            "presentation": {"version":1,"tone":"plain","excluded_phrases":[]},
            "cast": [
                {"name":"Ora","description":"A patient volunteer."},
                {"name":"Tess","description":"A courier making her last round."},
                {"name":"Vern","description":"A mechanic working in the shed."}
            ]
        },
        "proposal": {
            "version":1, "player_location":0, "beliefs":[], "possessions":[], "facts":[],
            "locations": [
                {"name":"Hall","description":"A long room with a noticeboard."},
                {"name":"Hut","description":"The route starts here."},
                {"name":"Shed","description":"The repair bench is occupied."}
            ],
            "characters": [
                {"name":"Ora","description":"A patient volunteer.","location":0,"known_by":[0,1]},
                {"name":"Tess","description":"A courier making her last round.","location":1,"known_by":[0,2]},
                {"name":"Vern","description":"A mechanic working in the shed.","location":2,"known_by":[0,3]}
            ],
            "routes":[{"from":0,"to":1},{"from":1,"to":0},{"from":0,"to":2}]
        },
        "creator_rules": {
            "keyword_book":[], "stats":[], "endings":[],
            "timed_arrival_v1":{"actor":"supporting","at":3,"destination":"Hall"}
        }
    })
}

#[test]
fn timed_arrival_follows_the_clock_and_stays_on_its_witnessed_branch() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let db = std::env::temp_dir().join(format!("locallore-m06-arrival-{unique}.sqlite"));
    let host = locallore_workspace::open(&db, false).unwrap();
    let mut author = authoring_fixture();
    let valid_rules = author["creator_rules"].clone();
    author["creator_rules"]["timed_arrival_v1"]["destination"] = json!("Shed");
    assert_eq!(
        reply(&host, author.clone())["error"],
        "InvalidTimedArrivalRoute"
    );
    author["creator_rules"]["timed_arrival_v1"]["destination"] = json!("Hall");
    author["creator_rules"]["timed_arrival_v1"]["at"] = json!(0);
    assert_eq!(reply(&host, author.clone())["error"], "InvalidTimedArrival");
    author["creator_rules"]["timed_arrival_v1"]["at"] = json!(3);
    author["creator_rules"]["timed_arrival_v1"]["actor"] = json!("fourth");
    assert_eq!(reply(&host, author.clone())["error"], "InvalidCreatorRules");
    author["creator_rules"] = valid_rules;
    let reviewed = call(&host, author);
    let created = call(
        &host,
        json!({
            "op":"authoring_create","job":reviewed["job"],"review_sha256":reviewed["review_sha256"],
            "creation_id":"519a5689b4694071aee5e2544368a200"
        }),
    );
    let player = view(&host, &created, 0)["player"]["observer"].clone();
    let volunteer = &reviewed["cast"][0]["id"];
    let visitor = &reviewed["cast"][1]["id"];
    let home = &reviewed["cast"][1]["location"];
    let hall = &reviewed["cast"][0]["location"];
    assert!(
        home.is_string() && hall.is_string() && home != hall,
        "{reviewed}"
    );

    let before = commit(
        &host,
        &created,
        "before-due",
        0,
        actions(json!([{"op":"wait","ticks":2}])),
    );
    assert_eq!(
        before["events"][0]["outcome"],
        json!({"effect":"time_advanced","from":0,"to":2})
    );
    assert_eq!(before["events"].as_array().unwrap().len(), 1);
    assert!(view(&host, &created, 1)["player"]["timed_visitor"].is_null());

    let hypothetical = "What if I wait here?";
    let invalid_wire = format!(
        "Open scene: {}",
        json!({"act":"wait","original":hypothetical,"line":"I can hold the door a moment."})
    );
    let rejected = reply(
        &host,
        json!({
            "op": "submit", "mode": "accepted", "session": created["session"], "request": {
                "version": 1, "scope": created["scope"], "turn": "hypothetical", "expected_revision": 1,
                "intent": {"kind":"dialogue","value":{
                    "text":invalid_wire,"audience":[volunteer],
                    "interpretation":{"original":hypothetical,"label":"Wait in the hall","model_profile":"fixture-model"}
                }}
            }
        }),
    );
    assert_eq!(rejected["error"], "Rule", "{rejected}");
    assert_eq!(view(&host, &created, 1)["window"]["total"], 1);

    let words = "I let another moment pass.";
    let wire = format!(
        "Open scene: {}",
        json!({"act":"wait","original":words,"line":"I can hold the door a moment."})
    );
    let receipt = commit(
        &host,
        &created,
        "arrive-at-three",
        1,
        json!({
            "kind":"dialogue","value":{
                "text":wire,"audience":[volunteer],
                "interpretation":{"original":words,"label":"Wait in the hall","model_profile":"fixture-model"}
            }
        }),
    );
    let events = receipt["events"].as_array().unwrap();
    assert_eq!(events.len(), 5, "{receipt}");
    assert_eq!(
        events[2]["outcome"],
        json!({"effect":"time_advanced","from":2,"to":3})
    );
    let arrives = &events[3];
    assert_eq!(arrives["story_time"], 3);
    assert_eq!(
        arrives["outcome"],
        json!({"effect":"moved","actor":visitor,"from":home,"to":hall})
    );
    assert_eq!(arrives["witnesses"], json!([player, visitor]));
    assert_eq!(arrives["participants"], arrives["witnesses"]);
    assert_eq!(events[4]["outcome"]["speaker"], *volunteer);
    assert_eq!(events[4]["outcome"]["audience"], json!([player]));
    let current = view(&host, &created, 6);
    assert_eq!(
        current["turns"][1]["timed_arrival"],
        json!({"id":visitor,"source":5})
    );
    assert_eq!(
        current["player"]["timed_visitor"],
        json!({"id":visitor,"place":hall,"source":5})
    );
    assert_eq!(current["player"]["self_state"]["location"], *hall);
    let arrival_clue = recap(&db, &created);
    assert_eq!(arrival_clue.last_change.as_deref(), Some("Tess arrived."));
    assert_eq!(
        arrival_clue.lead.as_deref(),
        Some("You can speak with Tess here.")
    );
    assert_eq!(arrival_clue.lead_source, Some(5));
    assert!(arrival_clue.lead_speaker.is_none());
    assert_eq!(arrival_clue.speaker.as_deref(), Some("Ora"));
    let repeated = call(
        &host,
        json!({
            "op":"commit","session":created["session"],"scope":created["scope"],"turn":"arrive-at-three"
        }),
    );
    assert_eq!(repeated["receipt"], receipt);

    let polite = fork(&host, &created, "thank-ora", 6, 6);
    let thanks = commit(
        &host,
        &polite,
        "thanks",
        6,
        json!({"kind":"dialogue","value":{"text":"Thank you for the help, Ora.","audience":[volunteer]}}),
    );
    assert_eq!(
        recap(&db, &polite).last_change.as_deref(),
        Some("Tess arrived."),
        "{thanks}"
    );

    assert_eq!(recap(&db, &polite).lead_source, Some(5));
    commit(
        &host,
        &polite,
        "more-time",
        9,
        actions(json!([{"op":"wait","ticks":1}])),
    );
    assert_ne!(
        recap(&db, &polite).last_change.as_deref(),
        Some("Tess arrived.")
    );

    let on_time = fork(&host, &created, "cross-in-one", 6, 0);
    let crossed = commit(
        &host,
        &on_time,
        "cross",
        0,
        actions(json!([{"op":"wait","ticks":4}])),
    );
    assert_eq!(crossed["events"].as_array().unwrap().len(), 2);
    assert_eq!(crossed["events"][1]["outcome"], arrives["outcome"]);
    assert_eq!(crossed["events"][1]["story_time"], 4);

    let away = fork(&host, &created, "outside", 6, 0);
    let missed = commit(
        &host,
        &away,
        "miss",
        0,
        actions(json!([
            {"op":"move","to":home},{"op":"wait","ticks":3},{"op":"move","to":hall}
        ])),
    );
    assert_eq!(missed["events"].as_array().unwrap().len(), 3);
    assert!(view(&host, &away, 3)["player"]["timed_visitor"].is_null());
    assert_ne!(
        recap(&db, &away).last_change.as_deref(),
        Some("Tess arrived.")
    );
    let later = commit(
        &host,
        &away,
        "later",
        3,
        actions(json!([{"op":"wait","ticks":1}])),
    );
    assert_eq!(later["events"].as_array().unwrap().len(), 1);
    drop(host);

    let host = locallore_workspace::open(&db, false).unwrap();
    let reopened = call(&host, json!({"op":"resume","scope":created["scope"]}));
    assert_eq!(view(&host, &reopened, 6), current);
    assert_eq!(recap(&db, &reopened).lead_source, arrival_clue.lead_source);
    let elsewhere = fork(&host, &reopened, "leave-after-arrival", 6, 6);
    commit(
        &host,
        &elsewhere,
        "leave-now",
        6,
        actions(json!([{"op":"move","to":home}])),
    );
    assert_ne!(
        recap(&db, &elsewhere).last_change.as_deref(),
        Some("Tess arrived.")
    );
    let next = commit(
        &host,
        &reopened,
        "ask-tess",
        6,
        json!({
            "kind":"dialogue","value":{"text":"Tess, have you finished the round?","audience":[visitor]}
        }),
    );
    assert_eq!(
        next["events"].as_array().unwrap().last().unwrap()["outcome"]["speaker"],
        *visitor
    );
}

#[test]
fn unseen_arrival_has_its_own_witnesses_but_a_visible_clock_and_cold_discovery() {
    let unique = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let db = std::env::temp_dir().join(format!("locallore-m06-hidden-{unique}.sqlite"));
    let host = locallore_workspace::open(&db, false).unwrap();
    let mut author = authoring_fixture();
    let rules = author["creator_rules"].as_object_mut().unwrap();
    let arrival = rules.remove("timed_arrival_v1").unwrap();
    rules.insert("timed_arrival_v2".into(), arrival);
    author["proposal"]["routes"]
        .as_array_mut()
        .unwrap()
        .push(json!({"from":2,"to":0}));
    let reviewed = call(&host, author);
    let created = call(
        &host,
        json!({
            "op":"authoring_create","job":reviewed["job"],"review_sha256":reviewed["review_sha256"],
            "creation_id":"519a5689b4694071aee5e2544368a200"
        }),
    );
    let ora = &reviewed["cast"][0];
    let tess = &reviewed["cast"][1];
    let vern = &reviewed["cast"][2];
    let hall = &ora["location"];
    let shed = &vern["location"];
    commit(
        &host,
        &created,
        "go-away",
        0,
        actions(json!([{"op":"move","to":shed}])),
    );

    let receipt = commit(
        &host,
        &created,
        "wait-away",
        1,
        actions(json!([{"op":"wait","ticks":3}])),
    );
    let events = receipt["events"].as_array().unwrap();
    assert_eq!(events.len(), 2, "{receipt}");
    assert_eq!(
        events[0]["outcome"],
        json!({"effect":"time_advanced","from":0,"to":3})
    );
    assert_eq!(
        events[1]["outcome"],
        json!({"effect":"moved","actor":tess["id"],"from":tess["location"],"to":hall})
    );
    assert_eq!(events[1]["participants"], json!([tess["id"]]));
    assert_eq!(events[1]["witnesses"], json!([ora["id"], tess["id"]]));
    assert!(!receipt["narration"]
        .as_str()
        .unwrap()
        .contains(hall.as_str().unwrap()));

    let during = view(&host, &created, 3);
    assert_eq!(during["turns"][1]["event_ids"], json!([2]));
    assert_eq!(during["turns"][1]["narration"], "Time passes.");
    assert_eq!(during["turns"][1]["can_fork_after"], false);
    assert!(during["player"]["timed_visitor"].is_null());
    assert_eq!(
        during["player"]["scheduled_actor_presence"],
        json!({"id":tess["id"], "present":false})
    );
    assert_ne!(
        recap(&db, &created).last_change.as_deref(),
        Some("Tess arrived.")
    );
    let request = serde_json::to_vec(&json!({"version":1,"command":{
        "op":"commit","session":created["session"],"scope":created["scope"],"turn":"wait-away"
    }}))
    .unwrap();
    let retried = host.call_for_player(&request);
    assert_eq!(retried["data"]["phase"], "committed");
    assert!(retried["data"]["receipt"].is_null());
    drop(host);

    let host = locallore_workspace::open(&db, false).unwrap();
    let reopened = call(&host, json!({"op":"resume","scope":created["scope"]}));
    assert_eq!(view(&host, &reopened, 3), during);
    let next = commit(
        &host,
        &reopened,
        "see-hall",
        3,
        actions(json!([{"op":"move","to":hall}])),
    );
    let toward = next["events"].as_array().unwrap();
    let head = toward.last().unwrap()["sequence"].as_u64().unwrap();
    let arrived = view(&host, &reopened, head);
    assert_eq!(
        arrived["player"]["scheduled_actor_presence"]["present"],
        true
    );
    assert_eq!(
        arrived["player"]["timed_visitor"],
        json!({"id":tess["id"], "place":hall, "source":toward[0]["sequence"]})
    );

    let sibling = fork(&host, &reopened, "stay-before-clock", head, 1);
    assert!(view(&host, &sibling, 1)["player"]["timed_visitor"].is_null());
    assert_eq!(view(&host, &sibling, 1)["window"]["total"], 1);

    // This time we get back to the hall before Tess arrives. We see her
    // arrive, rather than discovering her there on our own return.
    commit(
        &host,
        &sibling,
        "back-early",
        1,
        actions(json!([{"op":"move","to":hall}])),
    );
    let bystander = commit(
        &host,
        &sibling,
        "wait-in-hall",
        2,
        actions(json!([{"op":"wait","ticks":3}])),
    );
    let witnessed = &bystander["events"][1];
    assert_eq!(witnessed["outcome"]["actor"], tess["id"]);
    let source = witnessed["sequence"].as_u64().unwrap();
    let after = view(&host, &sibling, source);
    assert_eq!(
        after["player"]["timed_visitor"],
        json!({"id":tess["id"], "place":hall, "source":source})
    );
    drop(host);
    let host = locallore_workspace::open(&db, false).unwrap();
    let reopened = call(&host, json!({"op":"resume","scope":sibling["scope"]}));
    assert_eq!(view(&host, &reopened, source), after);
}
