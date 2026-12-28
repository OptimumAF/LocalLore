use crate::WorkspaceState;
use locallore::{
    contracts::Scope,
    episode_recap::{self, EpisodeRecap},
    story_setup::valid_creation_id,
};
use locallore_storage::Store;
use serde::Deserialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct EpisodeHead {
    scope: Scope,
    revision: u64,
}

fn valid_head(head: &EpisodeHead) -> bool {
    head.scope
        .story
        .strip_prefix("original-")
        .is_some_and(valid_creation_id)
        && !head.scope.branch.is_empty()
        && head.scope.branch.len() <= 64
        && head
            .scope
            .branch
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_-".contains(&b))
        && head.revision <= 9_007_199_254_740_991
}

#[tauri::command]
pub(crate) async fn episode_ending(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    head: EpisodeHead,
) -> Result<Option<String>, String> {
    episode_ending_for_player(window.label(), workspace.inner(), head).await
}

pub(crate) async fn episode_ending_for_player(
    label: &str,
    workspace: &WorkspaceState,
    head: EpisodeHead,
) -> Result<Option<String>, String> {
    if !valid_head(&head) {
        return Err("InvalidInput".into());
    }
    let epoch = workspace.lease.capture(label).map_err(str::to_owned)?;
    if workspace.ready().is_none() {
        return Err("StorageUnavailable".into());
    }
    let lease = workspace.lease.clone();
    let path = workspace.path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut db = Store::open_read_only(&path).map_err(|_| "StorageUnavailable".to_owned())?;
        let episode = db
            .resume(&head.scope)
            .map_err(|_| "EpisodeUnavailable".to_owned())?;
        if episode.engine.scope() != &head.scope || episode.engine.revision() != head.revision {
            return Err("EpisodeChanged".into());
        }
        let ending = episode_recap::earned_ending_id(&episode.engine)
            .map_err(|_| "EpisodeUnavailable".to_owned())?
            .map(str::to_owned);
        lease.dispatch(epoch, || Ok(ending))
    })
    .await
    .map_err(|_| "Transport".to_owned())?
}

#[tauri::command]
pub(crate) async fn episode_recaps(
    window: tauri::WebviewWindow,
    workspace: tauri::State<'_, WorkspaceState>,
    heads: Vec<EpisodeHead>,
) -> Result<Vec<EpisodeRecap>, String> {
    episode_recaps_for_player(window.label(), workspace.inner(), heads).await
}

pub(crate) async fn episode_recaps_for_player(
    label: &str,
    workspace: &WorkspaceState,
    heads: Vec<EpisodeHead>,
) -> Result<Vec<EpisodeRecap>, String> {
    if heads.len() > 8 || heads.iter().any(|head| !valid_head(head)) {
        return Err("InvalidInput".into());
    }
    let epoch = workspace.lease.capture(label).map_err(str::to_owned)?;
    if workspace.ready().is_none() {
        return Err("StorageUnavailable".into());
    }
    let lease = workspace.lease.clone();
    let path = workspace.path.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut db = Store::open_read_only(&path).map_err(|_| "StorageUnavailable".to_owned())?;
        let prefs = rusqlite::Connection::open_with_flags(
            path.with_file_name(crate::selected_story_preference::FILE_NAME),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .ok();
        let mut recaps = Vec::new();
        for head in heads {
            if !lease.valid(epoch) {
                return Err("Closed".into());
            }
            let Ok(episode) = db.resume(&head.scope) else {
                continue;
            };
            if episode.engine.scope() != &head.scope || episode.engine.revision() != head.revision {
                continue;
            }
            if let Ok(Some(recap)) =
                episode_recap::project_with_suggestion(&episode.engine, |turn| {
                    crate::creator_voice::heard_suggestion(prefs.as_ref()?, &head.scope, turn)
                })
            {
                recaps.push(recap);
            }
        }
        lease.dispatch(epoch, || Ok(recaps))
    })
    .await
    .map_err(|_| "Transport".to_owned())?
}
