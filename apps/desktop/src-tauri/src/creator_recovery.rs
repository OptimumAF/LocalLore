use crate::{portable_title::SupportingCharacter, WorkspaceState};
use locallore::{
    contracts::{Scope, Seed},
    story_authoring::{CreatorKindV1, CreatorRulesV1, InitialProviderKindV1, InitialRuleProfileV1},
    story_setup::valid_creation_id,
};
use locallore_storage::Store;
use serde::Serialize;
use std::{collections::BTreeSet, path::Path};

const MAX_WORKSPACE_STORIES: usize = 256;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RecoveredTitle {
    id: String,
    scope: Scope,
    title: String,
    description: String,
    character_name: String,
    persona: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    confidence: Option<String>,
    opening: String,
    place: String,
    world: String,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    shared_world: bool,
    speaker: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    place_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    supporting_character: Option<SupportingCharacter>,
    #[serde(skip_serializing_if = "Option::is_none")]
    supporting_speaker: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    supporting_place_id: Option<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ensemble: Vec<SupportingCharacter>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    ensemble_cast: Vec<ActorBinding>,
    revision: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    kind: Option<CreatorKindV1>,
    #[serde(rename = "creator_rules", skip_serializing_if = "Option::is_none")]
    creator_rules: Option<CreatorRulesV1>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ActorBinding {
    id: String,
    place_id: String,
}

pub(crate) fn from_seed(seed: Seed, title: &str, revision: u64) -> Option<RecoveredTitle> {
    let origin = seed.initial_world?;
    let id = seed.scope.story.strip_prefix("original-")?;
    let input = origin.reviewed;
    let world = origin.accepted;
    let location = world.locations.first()?;
    let character = world.characters.first()?;
    let (fact, confidences) = world.facts.split_first()?;
    if !confidences.is_empty() && origin.creator_kind.is_none() {
        return None;
    }
    let mut secrets = vec![None; world.characters.len()];
    for fact in confidences {
        let [0, slot] = fact.known_by.as_slice() else {
            return None;
        };
        let entry = secrets.get_mut(usize::from(slot.checked_sub(1)?))?;
        if fact.discoverable_at.is_some()
            || fact.text.len() > 480
            || fact.text.chars().count() > 240
            || entry.is_some()
        {
            return None;
        }
        *entry = Some(fact.text.clone());
    }
    let shared_world = world.characters.len() > 1
        && fact.known_by == (0..=world.characters.len() as u16).collect::<Vec<_>>();
    let cast_hint = input.cast.first()?;
    // Only Creator Studio's shared starting template can be reconstructed.
    // Manual provenance alone does not authorize exposing authored content.
    if seed.scope.branch != "main"
        || !valid_creation_id(id)
        || origin.title != title
        || origin.generation.provider != InitialProviderKindV1::Manual
        || input.profile != InitialRuleProfileV1::NarrativeV1
        || !input.player_description.is_empty()
        || cast_hint.name != character.name
        || cast_hint.description != character.description
        || world.player_location != 0
        || character.location != 0
        || character.known_by != [0, 1]
        || (!shared_world && fact.known_by != [0, 1])
        || fact.discoverable_at.is_some()
        || !world.possessions.is_empty()
        || !world.beliefs.is_empty()
    {
        return None;
    }
    let actor_named = |name: &str| {
        seed.actors
            .iter()
            .find(|(id, actor)| *id != &seed.player && actor.name == name)
    };
    let (speaker, main_actor) = actor_named(&character.name)?;
    if input.cast.len() != world.characters.len()
        || world.characters.len() > 1 && origin.creator_kind != Some(CreatorKindV1::Story)
        || world.routes.len() != 2 * (world.locations.len() - 1)
        || !(1..world.locations.len() as u16).all(|i| {
            world.routes.iter().any(|r| r.from == 0 && r.to == i)
                && world.routes.iter().any(|r| r.from == i && r.to == 0)
        })
        || world.locations.iter().enumerate().any(|(i, _)| {
            !world
                .characters
                .iter()
                .any(|c| usize::from(c.location) == i)
        })
    {
        return None;
    }
    let mut additional = Vec::new();
    let mut bindings = Vec::new();
    for (i, (person, hint)) in world.characters.iter().zip(&input.cast).enumerate().skip(1) {
        if person.name != hint.name
            || person.description != hint.description
            || person.known_by != [0, (i + 1) as u16]
        {
            return None;
        }
        let place = world.locations.get(usize::from(person.location))?;
        let (id, actor) = actor_named(&person.name)?;
        additional.push(SupportingCharacter {
            name: person.name.clone(),
            persona: person.description.clone(),
            confidence: secrets[i].take(),
            portrait: None,
            place: place.name.clone(),
            opening: place.description.clone(),
        });
        bindings.push(ActorBinding {
            id: id.clone(),
            place_id: actor.location.clone(),
        });
    }
    let mut ensemble = additional.into_iter();
    let supporting_character = ensemble.next();
    let mut ensemble_cast = bindings.into_iter();
    let second = ensemble_cast.next();
    let supporting_speaker = second.as_ref().map(|actor| actor.id.clone());
    let supporting_place_id = second.map(|actor| actor.place_id);
    let place_id = supporting_character
        .as_ref()
        .map(|_| main_actor.location.clone());
    Some(RecoveredTitle {
        id: id.to_owned(),
        scope: seed.scope,
        title: origin.title,
        description: input.premise,
        character_name: character.name.clone(),
        persona: character.description.clone(),
        confidence: secrets[0].take(),
        opening: location.description.clone(),
        place: location.name.clone(),
        world: fact.text.clone(),
        shared_world,
        speaker: speaker.clone(),
        place_id,
        supporting_character,
        supporting_speaker,
        supporting_place_id,
        ensemble: ensemble.collect(),
        ensemble_cast: ensemble_cast.collect(),
        revision,
        kind: origin.creator_kind,
        creator_rules: origin.creator_rules,
    })
}

fn recover(path: &Path, story_ids: BTreeSet<String>) -> Result<Vec<RecoveredTitle>, String> {
    let mut store = Store::open_read_only(path).map_err(|error| error.to_string())?;
    let mut recovered = Vec::new();
    for story in store.stories().map_err(|error| error.to_string())? {
        if story.scope.branch != "main" || !story_ids.contains(&story.scope.story) {
            continue;
        }
        let Ok(seed) = store.load_seed(&story.scope) else {
            // A missing or damaged story is still visible through the save catalog.
            continue;
        };
        if let Some(title) = from_seed(seed, &story.title, story.revision) {
            recovered.push(title);
        }
    }
    Ok(recovered)
}

#[tauri::command]
pub(crate) async fn publish_creator_assignment(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    scope: Scope,
    assignment: locallore_storage::AssignmentPublication,
) -> Result<(), String> {
    publish_creator_assignment_for_player(window.label(), workspace.inner(), scope, assignment)
        .await
}

pub(crate) async fn publish_creator_assignment_for_player(
    label: &str,
    workspace: &WorkspaceState,
    scope: Scope,
    assignment: locallore_storage::AssignmentPublication,
) -> Result<(), String> {
    if scope.branch != "main"
        || !scope
            .story
            .strip_prefix("original-")
            .is_some_and(valid_creation_id)
    {
        return Err("InvalidInput".into());
    }
    let epoch = workspace.lease.capture(label).map_err(str::to_owned)?;
    if workspace.ready().is_none() {
        return Err("StorageUnavailable".into());
    }
    let lease = workspace.lease.clone();
    let path = workspace.path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        lease.dispatch(epoch, || {
            let mut store = Store::open_application(&path).map_err(|e| e.to_string())?;
            let mut save_original = |archive: locallore_storage::PlayableArchive, seed: &Seed| {
                save_assignment_backup(&path, archive, seed)
                    .map_err(|_| locallore_storage::StorageError::BackupRequired)
            };
            store
                .extend_assignment_with_backup(&scope, assignment, Some(&mut save_original))
                .map_err(|e| e.to_string())
        })
    })
    .await
    .map_err(|_| "Transport".to_owned())?
}

fn save_assignment_backup(
    database: &Path,
    original: locallore_storage::PlayableArchive,
    seed: &Seed,
) -> Result<(), String> {
    let root = database.parent().ok_or("InvalidProfile")?;
    let _profile = crate::archive::pin(root)?;
    let mut prefs = crate::player_preferences::archive_snapshot(
        &database.with_file_name(crate::selected_story_preference::FILE_NAME),
    )?;
    prefs.insert(
        format!("locallore.imported-episode.v1:{}", seed.scope.story),
        seed.scope.branch.clone(),
    );
    let title = crate::portable_title::archive_title(&prefs, seed, &original.preview().title)
        .ok_or("InvalidTitleDefinition")?;
    let archive = original
        .with_reader_presentation(&prefs, Some(title), &|| false)
        .map_err(|_| "InvalidAssignmentBackup".to_owned())?;
    let folder = root.join("Assignment backups");
    std::fs::create_dir_all(&folder).map_err(|_| "BackupWriteFailed")?;
    let target = folder.join(format!(
        "{}-{}.locallore-story.json",
        seed.scope.story,
        locallore::inspection::sha256(archive.bytes())
    ));
    let _pins = crate::archive::pin(&folder)?;
    if target.is_file() {
        let equal = std::fs::metadata(&target)
            .is_ok_and(|m| m.len() == archive.bytes().len() as u64)
            && std::fs::read(&target).is_ok_and(|b| b == archive.bytes());
        return if equal {
            Ok(())
        } else {
            Err("BackupConflict".into())
        };
    }
    crate::portable_title::write_checked_file(
        &target,
        archive.bytes(),
        crate::exports::atomic_finalize,
    )
}

#[tauri::command]
pub(crate) async fn recover_creator_titles(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    story_ids: Vec<String>,
) -> Result<Vec<RecoveredTitle>, String> {
    recover_creator_titles_for_player(window.label(), workspace.inner(), story_ids).await
}

pub(crate) async fn recover_creator_titles_for_player(
    label: &str,
    workspace: &WorkspaceState,
    story_ids: Vec<String>,
) -> Result<Vec<RecoveredTitle>, String> {
    if story_ids.len() > MAX_WORKSPACE_STORIES
        || story_ids
            .iter()
            .any(|id| !id.strip_prefix("original-").is_some_and(valid_creation_id))
    {
        return Err("InvalidInput".into());
    }
    let epoch = workspace.lease.capture(label).map_err(str::to_owned)?;
    if workspace.ready().is_none() {
        return Err("StorageUnavailable".into());
    }
    let lease = workspace.lease.clone();
    let path = workspace.path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        lease.dispatch(epoch, || recover(&path, story_ids.into_iter().collect()))
    })
    .await
    .map_err(|_| "Transport".to_owned())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use locallore::host::Host;
    use serde_json::{json, Value};

    fn call(host: &Host, command: Value) -> Value {
        let input = json!({"version": 1, "command": command});
        let reply = host.call(input.to_string().as_bytes());
        assert_eq!(reply["status"], "ok", "{reply}");
        reply["data"].clone()
    }

    #[test]
    fn recovers_shared_manual_opening_without_exposing_npc_only_facts() {
        let folder = std::env::temp_dir().join(format!(
            "locallore-creator-recovery-{}",
            crate::exports::identifier().unwrap()
        ));
        std::fs::create_dir(&folder).unwrap();
        let path = folder.join("stories-v1.sqlite");
        let host = locallore_workspace::open(&path, true).unwrap();
        let mut ids = BTreeSet::new();
        let mut expected_speaker = Value::Null;
        for (id, known_by) in [
            ("0123456789abcdef0123456789abcdef", json!([0, 1])),
            ("fedcba9876543210fedcba9876543210", json!([1])),
        ] {
            let review = call(
                &host,
                json!({
                    "op": "authoring_manual_review",
                    "title": "Synthetic recovered title",
                    "input": {
                        "version": 1, "premise": "The ferry is late.",
                        "player_name": "You", "player_description": "",
                        "cast": [{"name": "Robin", "description": "Patient ferryman"}],
                        "profile": "narrative_v1",
                        "presentation": {"version": 1, "tone": "plain", "excluded_phrases": []}
                    },
                    "proposal": {
                        "version": 1, "player_location": 0,
                        "locations": [{"name": "Dock", "description": "Mind the gap."}],
                        "characters": [{"name": "Robin", "description": "Patient ferryman",
                                        "location": 0, "known_by": [0, 1]}],
                        "routes": [], "possessions": [], "beliefs": [],
                        "facts": [{"text": "The lantern is lit.", "known_by": known_by,
                                   "discoverable_at": null}]
                    }
                }),
            );
            if expected_speaker.is_null() {
                expected_speaker = review["cast"][0]["id"].clone();
            }
            call(
                &host,
                json!({"op": "authoring_create", "job": review["job"],
                       "review_sha256": review["review_sha256"], "creation_id": id}),
            );
            ids.insert(format!("original-{id}"));
        }
        let recovered = recover(&path, ids).unwrap();
        let [title] = recovered.as_slice() else {
            panic!("only the shared title should be recovered");
        };
        assert_eq!(title.title, "Synthetic recovered title");
        assert_eq!(title.description, "The ferry is late.");
        assert_eq!(title.character_name, "Robin");
        assert_eq!(title.opening, "Mind the gap.");
        assert_eq!(title.world, "The lantern is lit.");
        assert_eq!(title.speaker, expected_speaker.as_str().unwrap());
        drop(host);
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(folder).unwrap();
    }
}
