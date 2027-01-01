//! Noninteractive equivalents of the native file choices, restricted to one session.
use crate::{
    archive::{self, ArchiveBroker},
    archive_commands, portable_title, WorkspaceState,
};
use locallore::contracts::Scope;
use serde_json::{json, Value};
use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

fn file_in(exchange: &Path, args: &Value, fallback: &str) -> Result<PathBuf, String> {
    let name = match args.get("file") {
        Some(value) => value.as_str().ok_or("InvalidExchangeFile")?,
        None => fallback,
    };
    if name.is_empty()
        || name.len() > 140
        || name.starts_with('.')
        || name.ends_with(['.', ' '])
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.' | b' '))
    {
        return Err("InvalidExchangeFile".into());
    }
    let base = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    if matches!(base.as_str(), "CON" | "PRN" | "AUX" | "NUL")
        || ["COM", "LPT"].iter().any(|s| {
            base.strip_prefix(s)
                .is_some_and(|n| n.len() == 1 && n.bytes().all(|c| c.is_ascii_digit()))
        })
    {
        return Err("InvalidExchangeFile".into());
    }
    Ok(exchange.join(name))
}

pub(crate) async fn player_transfer(
    cmd: &str,
    args: &Value,
    session_dir: &Path,
    workspace: &WorkspaceState,
    epoch: u64,
    broker: &Arc<ArchiveBroker>,
) -> Result<Value, String> {
    if !workspace.lease.valid(epoch) {
        return Err("Closed".into());
    }
    let exchange = session_dir.join("exchange");
    let _session = archive::pin(session_dir)?;
    match std::fs::create_dir(&exchange) {
        Ok(()) => (),
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
        Err(_) => return Err("ExchangeUnavailable".into()),
    }
    let _pins = archive::pin(&exchange)?;
    let lease = workspace.lease.clone();
    let operation = || args["operationId"].as_u64().ok_or("InvalidArchiveInput");
    match cmd {
        "portable_workshop_list" => {
            let cursor = args["after"]
                .as_str()
                .unwrap_or("0")
                .parse()
                .map_err(|_| "InvalidWorkshopItem")?;
            portable_title::cached_workshop_titles(Some(&exchange.join("workshop-cache")), cursor)
        }
        "portable_title_select" => {
            let selected = if let Some(id) = args["workshopItemId"].as_str() {
                portable_title::workshop_preview(
                    &exchange.join("workshop-cache"),
                    id,
                    args["workshopEditionKey"].as_str(),
                )?
            } else {
                let path = file_in(&exchange, args, "story.locallore-title")?;
                portable_title::read_file(&path)?
            };
            lease.dispatch(epoch, || {
                serde_json::to_value(selected).map_err(|_| "InvalidTitleFile".into())
            })
        }
        "portable_title_export" => {
            let path = file_in(&exchange, args, "story.locallore-title")?;
            let definition = serde_json::from_value(args["definition"].clone())
                .map_err(|_| "InvalidTitleFile")?;
            let bytes = portable_title::encode(definition)?;
            portable_title::write_file(&path, &bytes, &lease, epoch)?;
            Ok(json!(true))
        }
        "archive_catalog" => lease.dispatch(epoch, || Ok(broker.catalog())),
        "archive_status" => broker.status(&lease, epoch, operation()?),
        "archive_cancel" => broker.cancel(&lease, epoch, operation()?),
        "archive_discard" => broker.discard(
            &lease,
            epoch,
            args["token"].as_str().ok_or("InvalidArchiveInput")?,
        ),
        "archive_export_preview" => {
            let session = args["session"]
                .as_str()
                .ok_or("InvalidArchiveInput")?
                .to_owned();
            let scope: Scope =
                serde_json::from_value(args["scope"].clone()).map_err(|_| "InvalidArchiveInput")?;
            let rev = args["expectedRevision"]
                .as_u64()
                .ok_or("InvalidArchiveInput")?;
            let target = args
                .get("editionStory")
                .map(|value| {
                    value
                        .as_str()
                        .filter(|s| s.len() <= 64)
                        .map(str::to_owned)
                        .ok_or("InvalidArchiveInput")
                })
                .transpose()?;
            if session.len() > 128
                || scope.story.len() > 64
                || scope.branch.len() > 64
                || rev > 9_007_199_254_740_991
            {
                return Err("InvalidArchiveInput".into());
            }
            let host = workspace.get(epoch).await?;
            let path = workspace.path.clone();
            broker.start(lease, epoch, move |work| {
                archive_commands::authorize_export(&host, &session, &scope, rev)?;
                archive::capture_edition(
                    work,
                    &path,
                    &scope.story,
                    &scope.branch,
                    rev,
                    target.as_deref(),
                )
            })
        }
        "archive_import_preview" => {
            let file = file_in(&exchange, args, "adventure.json")?;
            let restore = match args.get("restoreRemoved") {
                None => false,
                Some(value) => value.as_bool().ok_or("InvalidArchiveInput")?,
            };
            let owned = if restore {
                Some((workspace.path.clone(), workspace.get(epoch).await?))
            } else {
                None
            };
            broker.start(lease, epoch, move |work| match owned {
                Some((destination, host)) => {
                    archive::preview_restore_input(work, Some(file), &destination, &host)
                }
                None => archive::preview_input(work, Some(file)),
            })
        }
        "archive_export" | "archive_import" => {
            if args["consent"] != true {
                return Err("ArchiveConsentRequired".into());
            }
            let token = args["token"]
                .as_str()
                .filter(|s| archive::valid_id(s))
                .ok_or("InvalidArchiveInput")?
                .to_owned();
            if cmd == "archive_export" {
                broker.start(lease, epoch, move |work| {
                    archive::publish(work, &token, Some(exchange), None)
                })
            } else {
                let path = workspace.path.clone();
                let hash = args
                    .get("restoreFileSha256")
                    .map(|value| value.as_str().ok_or("InvalidArchiveInput"))
                    .transpose()?;
                archive::validate_restore_sha256(hash)?;
                let restore = if let Some(hash) = hash {
                    Some((hash.to_owned(), workspace.get(epoch).await?))
                } else {
                    broker
                        .prepare_import_catalog(workspace, epoch, &token)
                        .await?;
                    None
                };
                broker.start(lease, epoch, move |work| match restore {
                    Some((hash, host)) => archive::restore(work, &token, &hash, &path, &host),
                    None => archive::import(work, &token, &path),
                })
            }
        }
        _ => Err("UnsupportedCommand".into()),
    }
}
