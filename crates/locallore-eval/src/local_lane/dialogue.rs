//! Issue #665's opt-in, one-story Windows model comparison.
use super::*;
use locallore_local_runtime::{adapter::SharedRuntime, LocalRuntime, RUNTIME_COMMIT};

const MANIFEST: &str = "benchmarks/dialogue665/models.json";
pub const USAGE: &str = "Usage (from the repo root): locallore-dialogue-eval NEW_RUN_DIR STORY_ID MODEL_ID MODEL_GGUF WORKER_EXE APPROVED_WORKER_SHA256";

#[derive(Clone)]
pub struct DialogueFactory {
    pub(super) runtime: SharedRuntime,
    pub(super) profile: PlayProfile,
}

#[derive(Deserialize)]
struct Manifest {
    models: Vec<ModelPin>,
}

#[derive(Deserialize, Serialize)]
struct ModelPin {
    id: String,
    filename: String,
    bytes: u64,
    sha256: String,
    template_sha256: String,
}

pub fn cli(args: &[String]) -> Result<Report> {
    let [directory, story_id, model_id, model, worker, worker_sha256] = args else {
        return Err("Usage".into());
    };
    let directory = Path::new(directory);
    let model = Path::new(model);
    let worker = Path::new(worker);
    let backend = match worker.file_name().and_then(|name| name.to_str()) {
        Some("locallore-dialogue-eval-cpu.exe") => "cpu",
        Some("locallore-dialogue-eval-vulkan.exe") => "vulkan",
        _ => return Err("WorkerFilename".into()),
    };
    if worker_sha256.len() != 64
        || !worker_sha256
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err("WorkerDigest".into());
    }
    let manifest_bytes = read(Path::new(MANIFEST), 128 * 1024)?;
    let manifest: Manifest =
        serde_json::from_slice(&manifest_bytes).map_err(|_| "ModelManifest")?;
    let mut matching = manifest
        .models
        .into_iter()
        .filter(|pin| &pin.id == model_id);
    let pin = matching.next().ok_or("UnknownModel")?;
    if matching.next().is_some()
        || pin.bytes == 0
        || model.file_name().and_then(|name| name.to_str()) != Some(pin.filename.as_str())
    {
        return Err("ModelPin".into());
    }
    let story = corpus()?
        .stories
        .into_iter()
        .find(|story| &story.id == story_id)
        .ok_or("UnknownCase")?;
    let stories = vec![story];
    let manifest_sha256 = digest(&manifest_bytes);
    let profile = PlayProfile {
        id: pin.id.clone(),
        model_sha256: pin.sha256.clone(),
        template_sha256: pin.template_sha256.clone(),
        runtime_revision: RUNTIME_COMMIT.into(),
        worker_sha256: worker_sha256.clone(),
        profile_manifest_sha256: manifest_sha256,
        context_tokens: 4096,
        director_tokens: 350,
        narrator_tokens: 350,
        deadline_ms: 120_000,
        repair_limit: 1,
    };
    profile.validate().map_err(|_| "Profile")?;

    let mut basis = curated_basis(&stories, profile.clone(), true, false)?;
    basis["dialogue_665"] = json!({"backend":backend,"model":pin});
    let mut session = Session::open_bound(directory, false, stories, profile.clone(), basis, None)?;
    let started = Instant::now();
    let cancel = Cancellation::default();
    let limit = session
        .ledger
        .remaining()
        .saturating_sub(CLEANUP_RESERVE_MS)
        .min(PREPARATION_MS);
    let stopped = || cancel.is_cancelled() || started.elapsed() >= Duration::from_millis(limit);
    let mut runtime = match LocalRuntime::spawn_dialogue_evaluation(
        worker,
        model,
        &pin.sha256,
        pin.bytes,
        worker_sha256,
    ) {
        Ok(runtime) => runtime,
        Err(error) => {
            session.ledger.finish()?;
            return Err(format!("Runtime{error:?}"));
        }
    };
    let loaded = if backend == "vulkan" {
        runtime.load_vulkan(stopped).map(Some)
    } else {
        runtime.load(stopped).map(|_| None)
    };
    let vulkan = match loaded {
        Ok(device) => device,
        Err(error) => {
            runtime
                .terminate_and_reap()
                .map_err(|cleanup| format!("Runtime{cleanup:?}"))?;
            session.ledger.finish()?;
            return Err(format!("Runtime{error:?}"));
        }
    };
    session.report.provenance["native_load"] =
        serde_json::to_value(runtime.last_metrics()).map_err(|_| "Encoding")?;
    if let Some(device) = vulkan {
        session.report.provenance["vulkan_device"] = json!({
            "device": device.device,
            "shared": device.shared,
            "free_bytes": device.free_bytes,
            "total_bytes": device.total_bytes,
        });
    }
    session.report.provenance["native_setup_ms"] = json!(started.elapsed().as_millis());
    let runtime = Arc::new(Mutex::new(runtime));
    let factory = LaneFactory::Dialogue(DialogueFactory {
        runtime: runtime.clone(),
        profile,
    });
    let result = session.execute_body(&factory, &cancel, 1);
    drop(factory);
    runtime
        .try_lock()
        .map_err(|_| "RuntimeBusy")?
        .terminate_and_reap()
        .map_err(|error| format!("Runtime{error:?}"))?;
    if let Err(error) = result {
        session.ledger.finish()?;
        return Err(error);
    }
    session.finalize()
}
