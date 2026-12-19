use super::*;
use crate::{model_acquisition as pack, player_preferences as preferences};
use locallore_local_runtime::{Generation, Role};
use serde::{Deserialize, Serialize};

const CPU_WORKER: Option<&str> = option_env!("LOCALLORE_CONFIGURABLE_CPU_SHA256");
const VULKAN_WORKER: Option<&str> = option_env!("LOCALLORE_CONFIGURABLE_VULKAN_SHA256");
const MIN_CONTEXT: u32 = 4096;
const MAX_CONTEXT: u32 = locallore::play::MAX_PLAY_CONTEXT_TOKENS;
const CONTEXT_STEP: u32 = 1024;
const STANDARD_LONG_CONTEXT: u32 = 8192;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Setup {
    optional: bool,
    bundled_context: Option<u32>,
    optional_context: Option<u32>,
}

impl Setup {
    pub(super) fn read(path: &Path) -> Self {
        let Some(saved) = preferences::dialogue_setup(path)
            .and_then(|value| serde_json::from_str::<Setup>(&value).ok())
        else {
            return Self::default();
        };
        Self {
            bundled_context: saved.bundled_context.filter(|n| valid_context(*n)),
            optional_context: saved.optional_context.filter(|n| valid_context(*n)),
            ..saved
        }
    }

    pub(super) fn target(self) -> Target {
        Target {
            optional: self.optional,
            context: self.context().unwrap_or(MIN_CONTEXT),
        }
    }

    fn context(self) -> Option<u32> {
        if self.optional {
            self.optional_context
        } else {
            self.bundled_context
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Target {
    optional: bool,
    pub(super) context: u32,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum ContextMode {
    Auto,
    Manual,
}

#[derive(Clone, Copy)]
pub(crate) enum SetupRequest {
    Current,
    Install,
    Import,
    Select { optional: bool },
    Remove,
    Context(ContextMode, Option<u32>),
    Acceleration(Option<Mode>),
}

fn valid_context(tokens: u32) -> bool {
    (MIN_CONTEXT..=MAX_CONTEXT).contains(&tokens) && tokens.is_multiple_of(CONTEXT_STEP)
}

pub(crate) fn optional_model(id: &str) -> Result<bool, String> {
    match id {
        "bundled" => Ok(false),
        id if id == pack::MODEL_ID => Ok(true),
        _ => Err("InvalidModel".into()),
    }
}

fn installed(root: &Path) -> bool {
    fs::symlink_metadata(pack::installed_path(root))
        .is_ok_and(|meta| meta.is_file() && !is_reparse(&meta) && meta.len() == pack::MODEL_BYTES)
}

impl Target {
    pub(super) fn available_profile(self) -> Option<Value> {
        self.optional.then(|| json!({
            "id": pack::MODEL_ID, "model_bytes": pack::MODEL_BYTES,
            "model_sha256": pack::MODEL_SHA256, "runtime_revision": RUNTIME_COMMIT,
            "device": "Local CPU or Vulkan",
            "qualification": "Preview. Verification checks this system and context; it does not qualify story quality.",
        }))
    }

    pub(super) fn installed(self, manager: &ModelManager, path: &Path) -> bool {
        if self.optional {
            installed(&manager.root)
        } else {
            approved_shape(path)
        }
    }

    pub(super) fn configured(self) -> bool {
        self.optional || self.context > MIN_CONTEXT
    }

    fn model(self) -> (&'static str, u64, &'static str) {
        if self.optional {
            (pack::MODEL_SHA256, pack::MODEL_BYTES, pack::TEMPLATE_SHA256)
        } else {
            (
                MODEL_SHA256,
                MODEL_BYTES,
                "57f1fd00f0013a2be96aa79b857391f27e23df5b5f847072b524c897e24d0361",
            )
        }
    }

    pub(super) fn profile(self, runtime: &LocalRuntime, vulkan: bool) -> PlayProfile {
        let mut profile = play_profile(runtime, vulkan);
        if !self.configured() {
            return profile;
        }
        let backend = if vulkan { "vulkan" } else { "cpu" };
        let model = if self.optional {
            "gemma3-4b-q4km"
        } else {
            "qwen3-0.6b-q8"
        };
        let (digest, _, template) = self.model();
        profile.id = format!("{model}-{backend}-window-v1");
        profile.model_sha256 = digest.into();
        profile.template_sha256 = template.into();
        profile.context_tokens = self.context;
        let descriptor = format!(
            "locallore-configured-v1:{digest}:{template}:{backend}:{}:{RUNTIME_COMMIT}",
            self.context
        );
        profile.profile_manifest_sha256 = format!("{:x}", Sha256::digest(descriptor.as_bytes()));
        profile
    }
}

impl ModelManager {
    fn configurable_cpu(&self) -> Option<&'static str> {
        CPU_WORKER.filter(|_| {
            self.resource
                .join("locallore-model-worker-cpu.exe")
                .is_file()
        })
    }

    fn configurable_vulkan(&self) -> Option<&'static str> {
        VULKAN_WORKER.filter(|_| {
            self.resource
                .join("locallore-model-worker-vulkan.exe")
                .is_file()
        })
    }

    pub(super) fn target_path(&self, target: Target) -> PathBuf {
        if target.optional {
            pack::installed_path(&self.root)
        } else {
            self.path()
        }
    }

    pub(super) fn setup_status(&self, s: &Inner, loaded: bool) -> Value {
        json!({
            "mode": if s.setup.context().is_some() { "manual" } else { "auto" },
            "requested_tokens": s.setup.target().context,
            "effective_tokens": s.profile.as_ref().filter(|_| loaded).map(|profile| profile.context_tokens),
            "max_tokens": if self.configurable_cpu().is_some() { MAX_CONTEXT } else { MIN_CONTEXT },
        })
    }

    pub(crate) fn dialogue_model_catalog(&self) -> Result<Value, String> {
        if self.preferences.is_none() {
            return Err("Forbidden".into());
        }
        let s = self.inner.lock().map_err(|_| "Internal")?;
        let mut models = vec![json!({
            "id": "bundled", "name": "Bundled Qwen3-0.6B", "bytes": MODEL_BYTES,
            "installed": approved_shape(&self.path()), "selected": !s.setup.optional, "preview": false,
            "source": "Included with the game", "notice": "Runs locally.",
        })];
        if self.configurable_cpu().is_some() || installed(&self.root) || s.setup.optional {
            let remaining = pack::remaining_download_bytes(&self.root);
            models.push(json!({
                "id": pack::MODEL_ID, "name": pack::MODEL_NAME, "bytes": pack::MODEL_BYTES,
                "installed": installed(&self.root), "selected": s.setup.optional, "preview": true,
                "source": pack::MODEL_SOURCE, "notice": pack::MODEL_NOTICE,
                "download_bytes": remaining, "download_space": remaining + pack::DISK_RESERVE,
                "import_space": pack::MODEL_BYTES + pack::DISK_RESERVE,
            }));
        }
        drop(s);
        let disk = self
            .root
            .ancestors()
            .find(|dir| dir.is_dir())
            .and_then(|path| available(path).ok());
        Ok(json!({"models": models, "free_bytes": disk}))
    }

    pub(super) fn start_target(
        &self,
        job: u64,
        target: Target,
        vulkan: bool,
        cancel: &impl Fn() -> bool,
    ) -> Result<(SharedRuntime, Option<VulkanDevice>), String> {
        let path = self.target_path(target);
        if !target.configured() {
            let hash = if vulkan {
                Some(VULKAN_WORKER_SHA.ok_or("WorkerUnavailable")?)
            } else {
                None
            };
            return self.start_runtime(job, &path, hash, cancel);
        }
        let hash = if vulkan {
            self.configurable_vulkan()
        } else {
            self.configurable_cpu()
        }
        .ok_or("WorkerUnavailable")?;
        let (digest, size, _) = target.model();
        self.load_started(
            job,
            LocalRuntime::spawn_configured_owned_cancelled(
                &self.resource,
                &path,
                hash,
                digest,
                size,
                target.context,
                vulkan,
                cancel,
            ),
            vulkan,
            cancel,
        )
    }

    fn verify_target(
        &self,
        job: u64,
        target: Target,
        only_cpu: bool,
        cancel: &impl Fn() -> bool,
    ) -> Result<(SharedRuntime, Option<VulkanDevice>), String> {
        let attempt = |vulkan| -> Result<_, String> {
            let (owner, device) = self.start_target(job, target, vulkan, cancel)?;
            let mut runtime = owner.lock().map_err(|_| "Cleanup")?;
            let started = std::time::Instant::now();
            let too_slow = || started.elapsed() >= std::time::Duration::from_secs(60);
            let stop_probe = || cancel() || too_slow();
            let verification = (|| {
                probe(&mut runtime, &stop_probe).map_err(runtime_error)?;
                if let Some(workload) = verification_workload(target) {
                    verify_longer_prompt(&mut runtime, workload, &stop_probe)?;
                }
                Ok::<(), String>(())
            })();
            if too_slow() && !cancel() {
                return Err("ModelVerificationTooSlow".into());
            }
            verification?;
            drop(runtime);
            Ok((owner, device))
        };
        if !only_cpu && target.configured() && self.configurable_vulkan().is_some() {
            match attempt(true) {
                Ok(loaded) => return Ok(loaded),
                Err(error) => self.clear_failed_startup(job, &error)?,
            }
        }
        if cancel() {
            return Err("Cancelled".into());
        }
        attempt(false)
    }

    pub(crate) fn configure_dialogue(
        self: &Arc<Self>,
        host: &Host,
        lease: &Arc<WindowLease>,
        epoch: u64,
        request: SetupRequest,
        picker_owner: Option<isize>,
    ) -> Result<Value, String> {
        let pref = self.preferences.as_deref().ok_or("Forbidden")?;
        let (job, cancelled, previous, previous_target, previous_gpu, next, cpu_only) = lease
            .dispatch(epoch, || {
                let mut s = self.inner.lock().map_err(|_| "Internal")?;
                if s.starting.is_some()
                    || s.closing.is_some()
                    || s.evaluation.is_some()
                    || s.retained_evaluations != 0
                    || s.cleanup_uncertain
                    || matches!(
                        s.phase,
                        "choosing" | "checking" | "copying" | "loading" | "unloading"
                    )
                {
                    return Err("Busy".into());
                }
                if matches!(request, SetupRequest::Current) && s.runtime.is_some() {
                    return Err("ModelLoaded".into());
                }
                let mut next = s.setup;
                let mut cpu_only = s.cpu_only;
                match request {
                    SetupRequest::Select { optional } => next.optional = optional,
                    SetupRequest::Install | SetupRequest::Import => next.optional = true,
                    SetupRequest::Remove if next.optional => {
                        return Err("ChooseBundledFirst".into())
                    }
                    SetupRequest::Context(mode, tokens) => {
                        let choice = match (mode, tokens) {
                            (ContextMode::Auto, None) => None,
                            (ContextMode::Manual, Some(tokens)) if valid_context(tokens) => {
                                Some(tokens)
                            }
                            _ => return Err("InvalidContextWindow".into()),
                        };
                        if next.optional {
                            next.optional_context = choice;
                        } else {
                            next.bundled_context = choice;
                        }
                    }
                    SetupRequest::Acceleration(Some(mode)) => {
                        cpu_only = matches!(mode, Mode::CpuOnly)
                    }
                    SetupRequest::Acceleration(None) if cpu_only => return Err("Forbidden".into()),
                    _ => {}
                }
                if next.target().configured()
                    && self.configurable_cpu().is_none()
                    && !matches!(request, SetupRequest::Current)
                {
                    return Err("WorkerUnavailable".into());
                }
                if s.job >= 9_007_199_254_740_991 {
                    return Err("TooLarge".into());
                }
                s.job += 1;
                s.starting = Some(s.job);
                s.cancel = Arc::new(AtomicBool::new(false));
                s.phase = match request {
                    SetupRequest::Install => "copying",
                    SetupRequest::Import => "choosing",
                    _ => "loading",
                };
                s.percent = 0;
                s.error = None;
                s.import_failure = None;
                s.operation_detail = Some(if matches!(request, SetupRequest::Install) {
                    "Downloading and verifying the optional model."
                } else {
                    "Checking the selected model and context."
                });
                Ok((
                    s.job,
                    s.cancel.clone(),
                    s.runtime.clone(),
                    s.verified_target,
                    s.device.is_some(),
                    next,
                    cpu_only,
                ))
            })?;
        let cancel = || cancelled.load(Ordering::SeqCst) || !lease.valid(epoch);
        let mut displaced = false;
        let mut target = next.target();
        let result: Result<(), String> = (|| {
            if matches!(request, SetupRequest::Remove) {
                return lease.dispatch(epoch, || {
                    if cancel() {
                        return Err("Cancelled".into());
                    }
                    pack::remove(&self.root)
                });
            }
            let progress = |bytes| self.progress(job, "copying", bytes * 100 / pack::MODEL_BYTES);
            if matches!(request, SetupRequest::Install) {
                pack::install(&self.root, cancel, progress)?;
            } else if matches!(request, SetupRequest::Import) {
                if cancel() {
                    return Err("Cancelled".into());
                }
                let source = choose_model(picker_owner.ok_or("Forbidden")?)?.ok_or("Cancelled")?;
                self.progress(job, "copying", 0);
                pack::import(&self.root, &source, cancel, progress)?;
            }
            if target.optional && !installed(&self.root) {
                return Err("ModelNotInstalled".into());
            }
            if cancel() {
                return Err("Cancelled".into());
            }
            lease.dispatch(epoch, || {
                if let Some(owner) = &previous {
                    // The authored reader also uses the worker directly, outside
                    // the Host's local-provider turn queue.
                    let idle = match owner.try_lock() {
                        Ok(_) => true,
                        Err(TryLockError::Poisoned(_)) => true,
                        Err(TryLockError::WouldBlock) => false,
                    };
                    if !idle || !host.disable_local_provider_if_idle() {
                        return Err("Busy".into());
                    }
                }
                Ok(())
            })?;
            displaced = previous.is_some();
            if let Some(owner) = &previous {
                self.discard_startup(job, owner, "Reconfigure")?;
            }
            self.progress(job, "loading", 0);
            if let Ok(mut s) = self.inner.lock() {
                s.operation_detail = Some("Running local verification.");
            }
            let loaded = match self.verify_target(job, target, cpu_only, &cancel) {
                Err(error)
                    if matches!(request, SetupRequest::Current)
                        && target.context > MIN_CONTEXT
                        && !cancel() =>
                {
                    self.clear_failed_startup(job, &error)?;
                    target.context = MIN_CONTEXT;
                    self.verify_target(job, target, cpu_only, &cancel)?
                }
                other => other?,
            };
            let persist = !matches!(
                request,
                SetupRequest::Current | SetupRequest::Acceleration(None)
            );
            self.publish_target(host, lease, epoch, job, target, loaded, |s| {
                if cancel() {
                    return Err("Cancelled".into());
                }
                if persist {
                    preferences::set_dialogue_setup(
                        pref,
                        &serde_json::to_string(&next).map_err(|_| "Internal")?,
                        cpu_only,
                    )?;
                }
                s.setup = next;
                s.cpu_only = cpu_only;
                s.acceleration_status = None;
                Ok(())
            })?;
            Ok(())
        })();
        let mut restore_failed = false;
        if let Err(cause) = &result {
            // A download can fail before we touch the working provider.
            let cleanup = if displaced || previous.is_none() {
                self.clear_failed_startup(job, cause)
            } else {
                Ok(())
            };
            if displaced && cleanup.is_ok() && lease.valid(epoch) {
                let original = previous_target.unwrap_or(Target {
                    optional: false,
                    context: MIN_CONTEXT,
                });
                let restore_cancel = || !lease.valid(epoch);
                let restored = self
                    .start_target(job, original, previous_gpu, &restore_cancel)
                    .or_else(|error| {
                        self.clear_failed_startup(job, &error)?;
                        if previous_gpu {
                            self.start_target(job, original, false, &restore_cancel)
                        } else {
                            Err(error)
                        }
                    })
                    .and_then(|loaded| {
                        self.publish_target(host, lease, epoch, job, original, loaded, |_| Ok(()))
                    });
                if restored.is_err() {
                    restore_failed = true;
                    let _ = self.clear_failed_startup(job, "Restore");
                }
            } else if cleanup.is_err() {
                restore_failed = true;
            }
        }
        if let Ok(mut s) = self.inner.lock() {
            if s.job == job {
                s.operation_detail = None;
            }
        }
        let result = if restore_failed {
            Err("ModelRestoreFailed".into())
        } else {
            result
        };
        self.finish(job, &result);
        result?;
        self.status()
    }

    fn publish_target(
        self: &Arc<Self>,
        host: &Host,
        lease: &Arc<WindowLease>,
        epoch: u64,
        job: u64,
        target: Target,
        (owner, device): (SharedRuntime, Option<VulkanDevice>),
        persist: impl FnOnce(&mut Inner) -> Result<(), String>,
    ) -> Result<(), String> {
        let gpu = device.is_some();
        let profile = {
            let runtime = owner.lock().map_err(|_| "Cleanup")?;
            target.profile(&runtime, gpu)
        };
        profile.validate().map_err(|error| error.to_string())?;
        lease.dispatch(epoch, || {
            if self.inner.lock().map_err(|_| "Internal")?.job != job {
                return Err("Closed".into());
            }
            let provider = configured_provider(owner.clone(), profile.id.clone());
            if gpu {
                let manager = Arc::downgrade(self);
                let failed = Arc::downgrade(&owner);
                let lease = lease.clone();
                let path = self.target_path(target);
                host.configure_local_provider_with_listeners(
                    profile.clone(),
                    provider,
                    Some(Arc::new(move |turn_cancel| {
                        let (cpu_profile, cpu) = manager.upgrade().ok_or("Closed")?.recover_cpu(
                            &failed,
                            &lease,
                            epoch,
                            &path,
                            turn_cancel,
                        )?;
                        Ok((
                            cpu_profile.clone(),
                            configured_provider(cpu, cpu_profile.id),
                        ))
                    })),
                )?;
            } else {
                host.configure_local_provider_with_listeners(profile.clone(), provider, None)?;
            }
            let mut s = self.inner.lock().map_err(|_| "Internal")?;
            let settled = if s.job != job || !lease.valid(epoch) {
                Err("Closed".into())
            } else {
                persist(&mut s)
            };
            if let Err(error) = settled {
                drop(s);
                host.disable_local_provider();
                return Err(error);
            }
            s.profile = Some(profile);
            s.device = device;
            s.verified_target = Some(target);
            Ok(())
        })
    }
}

pub(super) fn configured_provider(
    owner: SharedRuntime,
    id: String,
) -> locallore::host::ProviderFactory {
    Arc::new(move || {
        Box::new(
            locallore_local_runtime::adapter::RuntimeProvider::new_profile(
                owner.clone(),
                id.clone(),
            ),
        )
    })
}

#[derive(Debug, PartialEq, Eq)]
struct VerificationWorkload {
    records: u32,
    min_input_tokens: u32,
}

fn verification_workload(target: Target) -> Option<VerificationWorkload> {
    if target.context > STANDARD_LONG_CONTEXT {
        // This fixture uses roughly 22 tokens per record on the bundled
        // tokenizer. Exercise about half of the proposed window and require
        // a meaningful actual input size even on a more compact tokenizer.
        Some(VerificationWorkload {
            records: target.context.div_ceil(2 * 22),
            min_input_tokens: target.context / 3,
        })
    } else if target.context > MIN_CONTEXT || target.optional {
        Some(VerificationWorkload {
            records: if target.context > MIN_CONTEXT {
                185
            } else {
                70
            },
            min_input_tokens: 0,
        })
    } else {
        None
    }
}

fn verify_longer_prompt(
    runtime: &mut LocalRuntime,
    workload: VerificationWorkload,
    cancel: &impl Fn() -> bool,
) -> Result<(), String> {
    let clues: String = (0..workload.records)
        .map(|row| format!("r{row}:a=Mira;v=bay;n=3;ok=0;phase=ebb.\n"))
        .collect();
    let response = runtime.generate(Generation {
        role: Role::Director,
        prompt: format!("The keeper holds the key. These unrelated patrol notes do not change that.\n{clues}\nReturn the object with the answer 'key'."),
        schema: Some(json!({
            "type":"object", "properties":{"answer":{"type":"string","enum":["key"]}},
            "required":["answer"], "additionalProperties":false
        })),
        max_tokens: 24,
    }, cancel).map_err(runtime_error)?;
    if response.metrics.input_tokens < workload.min_input_tokens
        || serde_json::from_str::<Value>(&response.text).ok() != Some(json!({"answer":"key"}))
    {
        return Err("ContextVerificationFailed".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn larger_windows_increase_the_verification_workload() {
        let workload = |context| {
            verification_workload(Target {
                optional: false,
                context,
            })
            .unwrap()
        };
        assert_eq!(workload(8192).records, 185);
        assert!(valid_context(9216));
        assert!(valid_context(32768));
        assert!(!valid_context(33792));
        assert!(workload(12288).records > workload(8192).records);
        assert!(workload(32768).min_input_tokens > 8192);
    }
}
