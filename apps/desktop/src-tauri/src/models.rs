//! Native-owned verified model lifecycle. No renderer-supplied file or executable paths.
use crate::{exports, lease::WindowLease};
use locallore::{host::Host, play::PlayProfile};
use locallore_local_runtime::{
    LocalRuntime, OwnedStartFailure, VulkanDevice, MODEL_BYTES, MODEL_SHA256, PROFILE,
    RUNTIME_COMMIT, VULKAN_PROFILE,
};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Condvar, Mutex, TryLockError, Weak,
    },
};
type SharedRuntime = Arc<Mutex<LocalRuntime>>;
pub(crate) use crate::model_acceleration::Mode;
#[path = "dialogue_setup.rs"]
mod dialogue_setup;
use crate::model_acceleration::{probe, VULKAN_WORKER_SHA};
use dialogue_setup::{configured_provider, Setup, Target};
pub(crate) use dialogue_setup::{optional_model, ContextMode, SetupRequest};
#[derive(Clone, Copy)]
pub(crate) enum ModelLoad {
    Current,
    SetAcceleration(Mode),
    RetryAcceleration,
    Bundled,
}

/// Native-only acknowledgement, never a renderer value or a cleanup request.
/// A clone observes the same actual cleanup even after the slot is replaced.
#[derive(Clone)]
pub(crate) struct CleanupWitness(Arc<AtomicBool>);
impl CleanupWitness {
    pub(crate) fn confirmed(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
    fn confirm(&self) {
        self.0.store(true, Ordering::Release);
    }
    fn same(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
#[cfg(test)]
thread_local! {
    static FAIL_CLEANUP_ONCE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    static CLOSE_REVOKE_PAUSE: std::cell::RefCell<Option<(std::sync::mpsc::SyncSender<()>, std::sync::mpsc::Receiver<()>)>> = const { std::cell::RefCell::new(None) };
}
// The worker staged with this application, verified on the held file before
// process creation. A renderer or editable profile cannot select this identity.
const APPROVED_WORKER_SHA256: &str =
    "b5dd124e484c67c9dda5aebb2cdff1878ccefd0fba99aba4788e00a166f68434";
const LEGACY_MODEL: &str = "Qwen3-0.6B-Q8_0.gguf";
const MANAGED_COPY: &str = ".qwen3-0.6b-q8-v1.gguf";
const COMMIT_MARKER: &str = ".qwen3-0.6b-q8-v1.ready";
fn owner_failed<T>(owner: &Mutex<T>, failed: impl FnOnce(&mut T) -> bool) -> bool {
    match owner.try_lock() {
        Ok(mut runtime) => failed(&mut runtime),
        Err(TryLockError::WouldBlock) => false,
        Err(TryLockError::Poisoned(_)) => true,
    }
}
pub(crate) struct CleanupOutcome {
    pub(crate) confirmed: bool,
    pub(crate) result: Result<(), String>,
}
fn cleanup_owner<T>(
    owner: &Mutex<T>,
    shutdown: impl FnOnce(&mut T) -> Result<(), String>,
) -> CleanupOutcome {
    #[cfg(test)]
    if FAIL_CLEANUP_ONCE.with(|fault| fault.replace(false)) {
        return CleanupOutcome {
            confirmed: false,
            result: Err("Cleanup".into()),
        };
    }
    match owner.lock() {
        Ok(mut runtime) => {
            let result = shutdown(&mut runtime);
            CleanupOutcome {
                confirmed: result.is_ok(),
                result,
            }
        }
        Err(poisoned) => {
            // Recover only to drain/reap the failed owner, never to resume inference.
            let result = shutdown(&mut poisoned.into_inner());
            CleanupOutcome {
                confirmed: result.is_ok(),
                result: Err("Cleanup".into()),
            }
        }
    }
}

fn try_cleanup_owner<T>(
    owner: &Mutex<T>,
    shutdown: impl FnOnce(&mut T) -> Result<(), String>,
) -> CleanupOutcome {
    #[cfg(test)]
    if FAIL_CLEANUP_ONCE.with(|fault| fault.replace(false)) {
        return CleanupOutcome {
            confirmed: false,
            result: Err("Cleanup".into()),
        };
    }
    let (mut runtime, poisoned) = match owner.try_lock() {
        Ok(runtime) => (runtime, false),
        Err(TryLockError::Poisoned(poisoned)) => (poisoned.into_inner(), true),
        Err(TryLockError::WouldBlock) => {
            return CleanupOutcome {
                confirmed: false,
                result: Err("Cleanup".into()),
            }
        }
    };
    // Keep this same guard through actual cleanup: dropping it and relocking
    // would reintroduce an unbounded wait on a newly occupied runtime mutex.
    let result = shutdown(&mut runtime);
    CleanupOutcome {
        confirmed: result.is_ok(),
        result: if poisoned {
            Err("Cleanup".into())
        } else {
            result
        },
    }
}
#[cfg(test)]
fn shutdown_owner<T>(
    owner: &Mutex<T>,
    shutdown: impl FnOnce(&mut T) -> Result<(), String>,
) -> Result<(), String> {
    cleanup_owner(owner, shutdown).result
}

#[derive(Clone, Copy, serde::Serialize)]
#[serde(rename_all = "snake_case")]
enum ImportStage {
    Picker,
    SourceAccess,
    Verification,
    Destination,
    Publication,
}

impl ImportStage {
    fn failed(self, code: impl Into<String>) -> ImportFailure {
        ImportFailure {
            details: ImportFailureDetails {
                stage: self,
                publication_reason: None,
            },
            code: code.into(),
        }
    }
}

#[derive(Clone, Copy)]
struct ImportFailureDetails {
    stage: ImportStage,
    publication_reason: Option<exports::PublicationFailureReason>,
}

struct ImportFailure {
    details: ImportFailureDetails,
    code: String,
}

fn publication_failure(error: std::io::Error) -> ImportFailure {
    use exports::PublicationFailureReason;
    use std::io::ErrorKind;
    #[cfg(windows)]
    use windows::Win32::Foundation::{ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION};
    if error.kind() == ErrorKind::AlreadyExists {
        return ImportStage::Publication.failed("ModelExists");
    }
    let mut failure = ImportStage::Publication.failed("Io");
    failure.details.publication_reason = match error.raw_os_error() {
        #[cfg(windows)]
        Some(code)
            if [ERROR_SHARING_VIOLATION, ERROR_LOCK_VIOLATION]
                .iter()
                .any(|error| error.0 as i32 == code) =>
        {
            Some(PublicationFailureReason::FileInUse)
        }
        _ if error.kind() == ErrorKind::PermissionDenied => {
            Some(PublicationFailureReason::AccessDenied)
        }
        _ => None,
    };
    failure
}

struct Inner {
    evaluation: Option<u64>,
    evaluation_sequence: u64,
    retained_evaluations: usize,
    runtime_cleanup_witness: Option<(Weak<Mutex<LocalRuntime>>, CleanupWitness)>,
    starting: Option<u64>,
    closing: Option<u64>,
    cleanup_uncertain: bool,
    cleanup_cause: Option<String>,
    phase: &'static str,
    percent: u64,
    error: Option<String>,
    import_failure: Option<ImportFailureDetails>,
    job: u64,
    cancel: Arc<AtomicBool>,
    runtime: Option<SharedRuntime>,
    profile: Option<PlayProfile>,
    cpu_only: bool,
    skip_acceleration: bool,
    device: Option<VulkanDevice>,
    acceleration_status: Option<&'static str>,
    setup: Setup,
    verified_target: Option<Target>,
    operation_detail: Option<&'static str>,
}
impl Inner {
    fn cleanup_complete(&self) -> bool {
        self.runtime.is_none()
            && self.runtime_cleanup_witness.is_none()
            && self.evaluation.is_none()
            && self.retained_evaluations == 0
            && self.starting.is_none()
            && self.closing.is_none()
            && !self.cleanup_uncertain
    }
}
pub struct ModelManager {
    root: PathBuf,
    resource: PathBuf,
    preferences: Option<PathBuf>,
    prefer_bundled: AtomicBool,
    inner: Mutex<Inner>,
    startup_finished: Condvar,
    close_worker: Mutex<()>,
}
pub struct EvaluationReservation {
    owner: Arc<ModelManager>,
    ticket: u64,
    retained_owner: Option<Weak<Mutex<LocalRuntime>>>,
    selected_identity: Option<Weak<Mutex<LocalRuntime>>>,
    cleanup_witness: CleanupWitness,
    pub resource: PathBuf,
    pub model: PathBuf,
}
impl EvaluationReservation {
    pub(crate) fn retain_uncertain(&mut self, runtime: SharedRuntime) -> Result<(), SharedRuntime> {
        let mut s = self.owner.inner.lock().unwrap_or_else(|p| p.into_inner());
        if s.evaluation != Some(self.ticket)
            || s.runtime
                .as_ref()
                .is_some_and(|current| !Arc::ptr_eq(current, &runtime))
        {
            return Err(runtime);
        }
        s.runtime = Some(runtime);
        s.profile = None;
        s.cleanup_uncertain = true;
        s.phase = "failed";
        s.percent = 0;
        s.error = Some("Cleanup".into());
        s.import_failure = None;
        Ok(())
    }

    fn mark_selected_owner(&mut self, runtime: &SharedRuntime) -> Result<(), ()> {
        let identity = Arc::downgrade(runtime);
        if self
            .selected_identity
            .as_ref()
            .is_some_and(|bound| !Weak::ptr_eq(bound, &identity))
        {
            return Err(());
        }
        if let Some(bound) = &self.retained_owner {
            return if Weak::ptr_eq(bound, &identity) {
                Ok(())
            } else {
                Err(())
            };
        }
        let mut s = self.owner.inner.lock().unwrap_or_else(|p| p.into_inner());
        // Overflow cannot wrap admission open. The existing nonzero count stays
        // fail-closed and the shared failure still retains the actual R + Arc.
        s.retained_evaluations = s.retained_evaluations.checked_add(1).ok_or(())?;
        self.selected_identity = Some(identity.clone());
        self.retained_owner = Some(identity);
        Ok(())
    }

    pub(crate) fn cleanup_witness(&self) -> CleanupWitness {
        self.cleanup_witness.clone()
    }

    fn release_selected_owner(&mut self) -> bool {
        if self.retained_owner.is_none() {
            return false;
        }
        let mut s = self.owner.inner.lock().unwrap_or_else(|p| p.into_inner());
        let Some(remaining) = s.retained_evaluations.checked_sub(1) else {
            // An inconsistent private count is never an acknowledgement.
            s.retained_evaluations = 1;
            return false;
        };
        s.retained_evaluations = remaining;
        self.retained_owner = None;
        true
    }

    /// Native-only cleanup of this exact external owner. No Host revocation or
    /// old model-job completion may affect another current slot/supplier.
    pub(crate) fn cleanup_retained(&mut self, runtime: &SharedRuntime) -> CleanupOutcome {
        if !self
            .retained_owner
            .as_ref()
            .is_some_and(|bound| Weak::ptr_eq(bound, &Arc::downgrade(runtime)))
        {
            return CleanupOutcome {
                confirmed: false,
                result: Err("Cleanup".into()),
            };
        }
        // No manager metadata lock is held during actual kill/wait/pipe drain.
        let mut outcome = cleanup_owner(runtime, |runtime| {
            runtime.terminate_and_reap().map_err(runtime_error)
        });
        if outcome.confirmed && !self.release_selected_owner() {
            outcome.confirmed = false;
            outcome.result = Err("Cleanup".into());
        }
        if outcome.confirmed {
            self.cleanup_witness.confirm();
        }
        outcome
    }
}

impl locallore_eval::local_lane::comparison::selected::SelectedNativeReservation
    for EvaluationReservation
{
    fn assets(&self) -> locallore_eval::local_lane::NativeAssets<'_> {
        locallore_eval::local_lane::NativeAssets {
            resource_dir: &self.resource,
            model: &self.model,
        }
    }

    fn retain_uncertain(&mut self, runtime: SharedRuntime) -> Result<(), SharedRuntime> {
        // Only the selected consumer opts into this additional external fence.
        // Latch before a stale ticket, busy slot or panic can reject transfer.
        if self.mark_selected_owner(&runtime).is_err() {
            return Err(runtime);
        }
        let original = runtime.clone();
        EvaluationReservation::retain_uncertain(self, runtime)?;
        {
            let mut s = self.owner.inner.lock().unwrap_or_else(|p| p.into_inner());
            if s.evaluation != Some(self.ticket)
                || !s
                    .runtime
                    .as_ref()
                    .is_some_and(|owner| Arc::ptr_eq(owner, &original))
            {
                return Err(original);
            }
            s.runtime_cleanup_witness =
                Some((Arc::downgrade(&original), self.cleanup_witness.clone()));
        }
        // The exact actual owner is now in the same manager's Cleanup slot.
        // Either this count or that slot excludes admission throughout handoff.
        if self.release_selected_owner() {
            Ok(())
        } else {
            Err(original)
        }
    }
}
impl Drop for EvaluationReservation {
    fn drop(&mut self) {
        let mut s = self.owner.inner.lock().unwrap_or_else(|p| p.into_inner());
        if s.evaluation == Some(self.ticket) {
            s.evaluation = None;
        }
    }
}
impl ModelManager {
    pub(crate) fn creator_voice_runtime(&self) -> Option<(SharedRuntime, String)> {
        let state = self.inner.lock().ok()?;
        if state.phase != "loaded" || state.closing.is_some() || state.cleanup_uncertain {
            return None;
        }
        Some((state.runtime.clone()?, state.profile.as_ref()?.id.clone()))
    }

    pub(crate) fn creator_voice_runtime_is_current(&self, owner: &SharedRuntime) -> bool {
        self.inner.lock().is_ok_and(|state| {
            state.phase == "loaded"
                && state.closing.is_none()
                && !state.cleanup_uncertain
                && state.profile.is_some()
                && state
                    .runtime
                    .as_ref()
                    .is_some_and(|current| Arc::ptr_eq(current, owner))
        })
    }

    #[cfg(test)]
    pub(crate) fn selected_rejected_for_test(
        self: &Arc<Self>,
        owner: SharedRuntime,
    ) -> (EvaluationReservation, SharedRuntime) {
        let mut reservation = self
            .reserve_evaluation()
            .expect("isolated selected fixture");
        {
            let mut s = self.inner.lock().unwrap();
            assert_eq!(s.evaluation, Some(reservation.ticket));
            // Fixed native-unit fault only. No child, file/path, IPC or
            // development-app endpoint can be selected through this helper.
            s.evaluation = None;
        }
        let returned = match locallore_eval::local_lane::comparison::selected::SelectedNativeReservation::retain_uncertain(
            &mut reservation, owner.clone(),
        ) {
            Err(returned) => returned,
            Ok(()) => panic!("isolated stale selected ticket accepted a handoff"),
        };
        assert!(Arc::ptr_eq(&returned, &owner));
        (reservation, returned)
    }

    /// This manager's tracked ownership only; callers must independently drain
    /// evaluation/Host owners before acknowledging a whole-app close.
    #[cfg(test)]
    pub(crate) fn cleanup_complete(&self) -> bool {
        self.inner
            .try_lock()
            .map(|s| s.cleanup_complete())
            .unwrap_or(false)
    }

    /// Only the retiring startup can acknowledge its own child. Wait off the UI
    /// thread for its callback. A timeout or a changed job leaves close unconfirmed.
    pub(crate) fn retired_cleanup_complete(&self, retirement: u64) -> bool {
        let Ok(state) = self.inner.lock() else {
            return false;
        };
        self.startup_finished
            .wait_timeout_while(state, std::time::Duration::from_secs(60), |state| {
                state.job == retirement && state.starting.is_some()
            })
            .is_ok_and(|(state, _)| state.job == retirement && state.cleanup_complete())
    }

    pub fn new(root: PathBuf, resource: PathBuf) -> Self {
        Self {
            root,
            resource,
            preferences: None,
            prefer_bundled: AtomicBool::new(false),
            close_worker: Mutex::new(()),
            startup_finished: Condvar::new(),
            inner: Mutex::new(Inner {
                evaluation: None,
                evaluation_sequence: 0,
                retained_evaluations: 0,
                runtime_cleanup_witness: None,
                starting: None,
                closing: None,
                cleanup_uncertain: false,
                cleanup_cause: None,
                phase: "unloaded",
                percent: 0,
                error: None,
                import_failure: None,
                job: 0,
                cancel: Arc::new(AtomicBool::new(false)),
                runtime: None,
                profile: None,
                cpu_only: false,
                skip_acceleration: false,
                device: None,
                acceleration_status: None,
                setup: Setup::default(),
                verified_target: None,
                operation_detail: None,
            }),
        }
    }
    pub fn desktop(root: PathBuf, resource: PathBuf, preferences: PathBuf) -> Self {
        let mut manager = Self::new(root, resource);
        if !cfg!(windows) {
            return manager;
        }
        let (cpu_only, prefer_bundled) =
            crate::player_preferences::local_model_preferences(&preferences);
        let inner = manager.inner.get_mut().expect("new model manager");
        inner.cpu_only = cpu_only;
        inner.setup = Setup::read(&preferences);
        manager.prefer_bundled = AtomicBool::new(prefer_bundled);
        manager.preferences = Some(preferences);
        manager
    }
    fn bundled_path(&self) -> PathBuf {
        self.resource.join("models").join(LEGACY_MODEL)
    }
    fn path(&self) -> PathBuf {
        if self.prefer_bundled.load(Ordering::SeqCst) {
            return self.bundled_path();
        }
        let legacy = self.root.join(LEGACY_MODEL);
        if matches!(entry_exists(&legacy), Ok(false)) {
            if fs::symlink_metadata(self.root.join(COMMIT_MARKER))
                .is_ok_and(|meta| meta.is_dir() && !is_reparse(&meta))
            {
                return self.root.join(MANAGED_COPY);
            }
            // Keep an explicitly imported player copy ahead of the shipped default.
            // The normal loader pins this file and checks its digest before startup.
            let bundled = self.bundled_path();
            if matches!(entry_exists(&bundled), Ok(true))
                || self.resource.join("models/LICENSE-Qwen.txt").is_file()
            {
                return bundled;
            }
        }
        legacy
    }
    pub fn status(&self) -> Result<Value, String> {
        // Status is polled during operations. Check the on-disk shape here;
        // load verifies the approved digest on the held file.
        let mut s = self.inner.lock().map_err(|_| "Internal")?;
        let target = s.setup.target();
        let path = self.target_path(target);
        let imported = target.installed(self, &path);
        let failed = s.runtime.as_ref().is_some_and(|owner| {
            owner_failed(owner, |runtime| {
                runtime.accelerator_failed()
                    || runtime.refresh_status() == locallore_local_runtime::Status::Failed
            })
        });
        if s.cleanup_uncertain {
            if s.phase != "unloading" {
                s.phase = "failed";
            }
            s.error = Some("Cleanup".into());
        } else if failed && s.phase != "unloading" && s.starting.is_none() {
            s.phase = "failed";
            s.error = Some("Runtime".into());
        }
        let external = s.retained_evaluations > 0;
        let phase = if external && s.phase != "unloading" {
            "failed"
        } else {
            s.phase
        };
        let error = if external {
            Some("Cleanup".to_owned())
        } else {
            s.error.clone()
        };
        let mut status = json!({"operation_id":s.job,"resident":s.runtime.is_some(),"phase":phase,"percent":s.percent,"error":error,"loaded":s.runtime.is_some()&&s.profile.is_some()&&!failed&&!s.cleanup_uncertain&&!external,"imported":imported,"profile":s.profile,"available_profile":{"id":PROFILE,"model_bytes":MODEL_BYTES,"model_sha256":MODEL_SHA256,"runtime_revision":RUNTIME_COMMIT,"device":"CPU: experimental Windows x64","qualification":"Experimental. Narrative quality and offline qualification remain pending."}});
        status["bundled"] = json!(path == self.bundled_path());
        if let Some(profile) = target.available_profile() {
            status["available_profile"] = profile;
        }
        if self.preferences.is_some() {
            status["hardware_acceleration"] = json!(if s.cpu_only { "cpu_only" } else { "auto" });
            status["bundled_available"] =
                json!(path != self.bundled_path() && approved_shape(&self.bundled_path()));
            let running = status["loaded"] == true && s.starting.is_none() && s.closing.is_none();
            if running {
                status["backend"] = json!(if s.device.is_some() { "vulkan" } else { "cpu" });
                status["device"] = json!(s.device.as_ref().map(|device| &device.device));
            } else {
                status["backend"] = Value::Null;
                status["device"] = Value::Null;
            }
            status["acceleration_status"] = json!(s.acceleration_status);
            status["context_window"] = self.setup_status(&s, status["loaded"] == true);
            status["operation_detail"] = json!(s.operation_detail);
        }
        if let Some(details) = s.import_failure.filter(|_| !external) {
            status["import_failure_stage"] = json!(details.stage);
            if let Some(reason) = details.publication_reason {
                status["import_publication_reason"] = json!(reason);
            }
        }
        Ok(status)
    }
    fn begin(&self, phase: &'static str) -> Result<(u64, Arc<AtomicBool>), String> {
        let mut s = self.inner.lock().map_err(|_| "Internal")?;
        if s.evaluation.is_some()
            || s.retained_evaluations > 0
            || s.starting.is_some()
            || s.closing.is_some()
        {
            return Err("Busy".into());
        }
        if matches!(
            s.phase,
            "choosing" | "checking" | "copying" | "loading" | "unloading"
        ) {
            return Err("Busy".into());
        }
        if s.runtime.is_some() && phase != "unloading" {
            return Err("ModelLoaded".into());
        }
        if s.job >= 9_007_199_254_740_991 {
            return Err("TooLarge".into());
        }
        s.job += 1;
        s.cancel = Arc::new(AtomicBool::new(false));
        s.phase = phase;
        s.percent = 0;
        s.error = None;
        s.import_failure = None;
        if phase == "loading" {
            s.starting = Some(s.job);
        } else if phase == "unloading" {
            s.closing = Some(s.job);
        }
        Ok((s.job, s.cancel.clone()))
    }
    /// Atomic exclusion with ordinary model ownership. Trusted paths stay native-only;
    /// the existing curated runner reserves startup and verifies actual assets itself.
    pub fn reserve_evaluation(self: &Arc<Self>) -> Result<EvaluationReservation, String> {
        let mut s = self.inner.lock().map_err(|_| "Internal")?;
        if s.evaluation.is_some()
            || s.retained_evaluations > 0
            || s.starting.is_some()
            || s.closing.is_some()
            || matches!(
                s.phase,
                "choosing" | "checking" | "copying" | "loading" | "unloading"
            )
        {
            return Err("Busy".into());
        }
        if s.runtime.is_some() {
            return Err("ModelLoaded".into());
        }
        s.evaluation_sequence = s.evaluation_sequence.checked_add(1).ok_or("TooLarge")?;
        let ticket = s.evaluation_sequence;
        s.evaluation = Some(ticket);
        Ok(EvaluationReservation {
            owner: self.clone(),
            ticket,
            retained_owner: None,
            selected_identity: None,
            cleanup_witness: CleanupWitness(Arc::new(AtomicBool::new(false))),
            resource: self.resource.clone(),
            model: self.path(),
        })
    }
    /// Read the existing ownership sequence for independent no-reservation tests.
    /// No counter, runtime hook, file access or renderer command is introduced.
    #[cfg(test)]
    pub(crate) fn evaluation_sequence_for_tests(&self) -> Result<u64, String> {
        self.inner
            .lock()
            .map(|state| state.evaluation_sequence)
            .map_err(|_| "Internal".into())
    }
    #[cfg(feature = "dev-harness")]
    pub(crate) fn evaluation_observation_for_harness(&self) -> Result<(u64, bool, usize), String> {
        self.inner
            .lock()
            .map(|state| {
                (
                    state.evaluation_sequence,
                    state.evaluation.is_some(),
                    state.retained_evaluations,
                )
            })
            .map_err(|_| "Internal".into())
    }
    fn progress(&self, job: u64, phase: &'static str, percent: u64) {
        if let Ok(mut s) = self.inner.lock() {
            if s.job == job {
                s.phase = phase;
                s.percent = percent.min(100);
            }
        }
    }
    fn finish(&self, job: u64, result: &Result<(), String>) {
        self.finish_operation(job, result.as_ref().err().map(String::as_str), None);
    }
    fn finish_operation(
        &self,
        job: u64,
        error: Option<&str>,
        import_failure: Option<ImportFailureDetails>,
    ) {
        if let Ok(mut s) = self.inner.lock() {
            let finished_startup = s.starting == Some(job);
            if finished_startup {
                s.starting = None;
                self.startup_finished.notify_all();
            }
            if s.closing == Some(job) {
                s.closing = None;
            }
            if s.job == job {
                s.import_failure = None;
                if s.cleanup_uncertain {
                    s.phase = "failed";
                    s.error = Some("Cleanup".into());
                    s.percent = 0;
                    return;
                }
                let failure = error.filter(|&e| e != "Cancelled" && e != "Closed");
                s.phase = if s.runtime.is_some() {
                    "loaded"
                } else if failure.is_some() {
                    "failed"
                } else if finished_startup && error == Some("Cancelled") {
                    "cancelled"
                } else {
                    "unloaded"
                };
                s.error = failure.map(str::to_owned);
                s.import_failure = failure.and(import_failure);
                s.percent = if error.is_none() { 100 } else { 0 };
            } else if finished_startup
                && s.phase == "unloading"
                && s.runtime.is_none()
                && s.closing.is_none()
            {
                // Retirement cannot acknowledge cleanup for the still-running
                // loader. Only its matching completion releases this exclusion.
                s.phase = "unloaded";
                s.error = None;
            }
        }
    }
    pub fn cancel(&self, operation_id: u64) -> Result<Value, String> {
        let s = self.inner.lock().map_err(|_| "Internal")?;
        if s.job != operation_id {
            return Err("StaleModelOperation".into());
        }
        if s.phase == "unloading" {
            return Ok(json!({"status":"finishing_cleanup"}));
        }
        if !matches!(
            s.phase,
            "choosing" | "checking" | "copying" | "loading" | "unloading"
        ) {
            return Ok(json!({"status":"finished"}));
        }
        s.cancel.store(true, Ordering::SeqCst);
        Ok(json!({"status":"cancelling"}))
    }
    pub fn import(
        &self,
        lease: &WindowLease,
        epoch: u64,
        pick: impl FnOnce() -> Result<Option<PathBuf>, String>,
    ) -> Result<Value, String> {
        use ImportStage::{Destination, Picker, Publication};
        let (job, cancel) = lease.dispatch(epoch, || self.begin("choosing"))?;
        let result = (|| {
            reap_imports(&self.root).map_err(|code| Destination.failed(code))?;
            if cancel.load(Ordering::SeqCst) || !lease.valid(epoch) {
                return Err(Picker.failed("Closed"));
            }
            let Some(source) = pick().map_err(|code| Picker.failed(code))? else {
                return Err(Picker.failed("Cancelled"));
            };
            let cancelled = || cancel.load(Ordering::SeqCst) || !lease.valid(epoch);
            copy_model(
                &source,
                &self.root,
                cancelled,
                |phase, n| self.progress(job, phase, n),
                || {
                    lease
                        .dispatch(epoch, || {
                            if cancel.load(Ordering::SeqCst) {
                                return Err("Cancelled".into());
                            }
                            Ok(commit_model_copy(&self.root))
                        })
                        .map_err(|code| Publication.failed(code))?
                },
            )
        })();
        let failure = result.as_ref().err();
        self.finish_operation(
            job,
            failure.map(|error| error.code.as_str()),
            failure.map(|error| error.details),
        );
        match result {
            Ok(()) => self.status(),
            Err(error) if error.code == "Cancelled" => self.status(),
            Err(error) => Err(error.code),
        }
    }
    pub fn load(
        self: &Arc<Self>,
        host: &Host,
        lease: &Arc<WindowLease>,
        epoch: u64,
    ) -> Result<Value, String> {
        self.load_model(host, lease, epoch, ModelLoad::Current)
    }

    pub(crate) fn load_model(
        self: &Arc<Self>,
        host: &Host,
        lease: &Arc<WindowLease>,
        epoch: u64,
        request: ModelLoad,
    ) -> Result<Value, String> {
        let configured = self
            .inner
            .lock()
            .map_err(|_| "Internal")?
            .setup
            .target()
            .configured();
        if configured {
            let setup = match request {
                ModelLoad::Current => SetupRequest::Current,
                ModelLoad::SetAcceleration(mode) => SetupRequest::Acceleration(Some(mode)),
                ModelLoad::RetryAcceleration => SetupRequest::Acceleration(None),
                ModelLoad::Bundled => SetupRequest::Select { optional: false },
            };
            return self.configure_dialogue(host, lease, epoch, setup, None);
        }
        let (job, cancel, previous) = lease.dispatch(epoch, || {
            if matches!(request, ModelLoad::Current) {
                let (job, cancel) = self.begin("loading")?;
                return Ok((job, cancel, None));
            }
            let preferences = self.preferences.as_deref().ok_or("Forbidden")?;
            let mut s = self.inner.lock().map_err(|_| "Internal")?;
            if s.starting.is_some()
                || s.closing.is_some()
                || s.evaluation.is_some()
                || s.retained_evaluations > 0
                || s.cleanup_uncertain
                || matches!(s.phase, "choosing" | "checking" | "copying")
            {
                return Err("Busy".into());
            }
            if s.job >= 9_007_199_254_740_991 {
                return Err("TooLarge".into());
            }
            match request {
                ModelLoad::SetAcceleration(mode) => {
                    let cpu_only = matches!(mode, Mode::CpuOnly);
                    crate::player_preferences::set_hardware_acceleration(preferences, cpu_only)?;
                    s.cpu_only = cpu_only;
                }
                ModelLoad::RetryAcceleration if s.cpu_only => return Err("Forbidden".into()),
                ModelLoad::Bundled => {
                    let bundled = self.bundled_path();
                    if s.phase != "failed"
                        || s.runtime.is_some()
                        || self.path() == bundled
                        || !approved_shape(&bundled)
                    {
                        return Err("Forbidden".into());
                    }
                    crate::player_preferences::prefer_bundled_model(preferences)?;
                    self.prefer_bundled.store(true, Ordering::SeqCst);
                }
                _ => {}
            }
            s.skip_acceleration = matches!(request, ModelLoad::Bundled);
            s.acceleration_status = None;
            s.job += 1;
            s.starting = Some(s.job);
            s.cancel = Arc::new(AtomicBool::new(false));
            s.phase = "loading";
            s.percent = 0;
            s.error = None;
            s.import_failure = None;
            s.profile = None;
            let previous = s.runtime.clone();
            let job = s.job;
            let cancel = s.cancel.clone();
            drop(s);
            if previous.is_some() {
                host.disable_local_provider();
            }
            Ok((job, cancel, previous))
        })?;
        let cancelled = || cancel.load(Ordering::SeqCst) || !lease.valid(epoch);
        let mut configured = false;
        let mut result: Result<(), String> = (|| {
            if let Some(previous) = previous {
                self.discard_startup(job, &previous, "Reconfigure")?;
            }
            if !lease.valid(epoch) {
                return Err("Closed".into());
            }
            reap_imports(&self.root)?;
            let path = self.path();
            let shared = self.select_runtime(job, &path, &cancelled)?;
            let (profile, accelerated) = {
                let s = self.inner.lock().map_err(|_| "Cleanup")?;
                let runtime = shared.lock().map_err(|_| "Cleanup")?;
                (
                    play_profile(&runtime, s.device.is_some()),
                    s.device.is_some(),
                )
            };
            profile.validate().map_err(|e| e.to_string())?;
            lease.dispatch(epoch, || {
                {
                    let s = self.inner.lock().map_err(|_| "Internal")?;
                    if s.job != job || cancel.load(Ordering::SeqCst) {
                        return Err("Cancelled".into());
                    }
                }
                // Never hold metadata needed by synchronous Destroyed retirement while
                // waiting on the Host state mutex (which may be doing blocking storage I/O).
                if accelerated {
                    let manager = Arc::downgrade(self);
                    let failed_owner = Arc::downgrade(&shared);
                    let lease = lease.clone();
                    host.configure_local_provider_with_listeners(
                        profile.clone(),
                        Arc::new(move || {
                            Box::new(
                                locallore_local_runtime::adapter::RuntimeProvider::new_vulkan(
                                    shared.clone(),
                                ),
                            )
                        }),
                        Some(Arc::new(move |turn_cancel| {
                            let (profile, cpu) = manager.upgrade().ok_or("Closed")?.recover_cpu(
                                &failed_owner,
                                &lease,
                                epoch,
                                &path,
                                turn_cancel,
                            )?;
                            Ok((profile, provider_factory(cpu)))
                        })),
                    )?;
                } else {
                    host.configure_local_provider_with_listeners(
                        profile.clone(),
                        provider_factory(shared.clone()),
                        None,
                    )?;
                }
                configured = true;
                let mut s = self.inner.lock().map_err(|_| "Internal")?;
                if s.job != job || cancel.load(Ordering::SeqCst) {
                    drop(s);
                    host.disable_local_provider();
                    return Err("Cancelled".into());
                }
                s.profile = Some(profile);
                Ok(())
            })
        })();
        if let Err(cause) = &result {
            if configured {
                host.disable_local_provider();
            }
            if let Err(error) = self.clear_failed_startup(job, cause) {
                result = Err(error);
            }
        }
        self.finish(job, &result);
        result?;
        self.status()
    }

    fn select_runtime(
        &self,
        job: u64,
        path: &Path,
        cancel: &impl Fn() -> bool,
    ) -> Result<SharedRuntime, String> {
        let auto = {
            let s = self.inner.lock().map_err(|_| "Internal")?;
            self.preferences.is_some() && !s.cpu_only && !s.skip_acceleration
        };
        let cpu = self.start_runtime(job, path, None, cancel)?.0;
        if !auto {
            return Ok(cpu);
        }
        let Some(hash) = VULKAN_WORKER_SHA.filter(|_| {
            self.resource
                .join("locallore-llama-worker-vulkan.exe")
                .is_file()
        }) else {
            self.inner
                .lock()
                .map_err(|_| "Internal")?
                .acceleration_status = Some("Vulkan worker unavailable. Using CPU.");
            return Ok(cpu);
        };
        let (baseline, cpu_failed) = {
            let mut runtime = cpu.lock().map_err(|_| "Cleanup")?;
            (
                probe(&mut runtime, cancel),
                runtime.refresh_status() == locallore_local_runtime::Status::Failed,
            )
        };
        let Ok((cpu_ms, cpu_decode)) = baseline else {
            if cancel() {
                return Err("Cancelled".into());
            }
            self.inner
                .lock()
                .map_err(|_| "Internal")?
                .acceleration_status = Some("Could not verify CPU comparison. Using CPU.");
            if cpu_failed {
                self.discard_startup(job, &cpu, "CPU comparison")?;
                return self
                    .start_runtime(job, path, None, cancel)
                    .map(|(cpu, _)| cpu);
            }
            return Ok(cpu);
        };
        self.discard_startup(job, &cpu, "Acceleration check")?;
        let checked = (|| {
            let (gpu, device) = self.start_runtime(job, path, Some(hash), cancel)?;
            let (gpu_ms, gpu_decode) =
                probe(&mut *gpu.lock().map_err(|_| "Cleanup")?, cancel).map_err(runtime_error)?;
            if gpu_ms > cpu_ms * 0.90 || gpu_decode > cpu_decode * 0.90 {
                return Err("Slower".to_owned());
            }
            let mut s = self.inner.lock().map_err(|_| "Internal")?;
            s.device = device;
            s.acceleration_status = None;
            Ok(gpu)
        })();
        match checked {
            Ok(gpu) => Ok(gpu),
            Err(error) => {
                self.clear_failed_startup(job, &error)?;
                if cancel() {
                    return Err("Cancelled".into());
                }
                let mut s = self.inner.lock().map_err(|_| "Internal")?;
                s.skip_acceleration = true;
                s.acceleration_status = Some(if error == "Slower" {
                    "Vulkan did not improve local dialogue. Using CPU."
                } else {
                    "Vulkan could not be verified. Using CPU."
                });
                drop(s);
                self.start_runtime(job, path, None, cancel)
                    .map(|(cpu, _)| cpu)
            }
        }
    }

    fn start_runtime(
        &self,
        job: u64,
        path: &Path,
        vulkan_hash: Option<&str>,
        cancel: &impl Fn() -> bool,
    ) -> Result<(SharedRuntime, Option<VulkanDevice>), String> {
        let started = if let Some(hash) = vulkan_hash {
            LocalRuntime::spawn_packaged_vulkan(&self.resource, path, hash, cancel)
        } else {
            // CPU is also the mandatory baseline before comparing optional acceleration.
            #[cfg(all(windows, target_arch = "x86_64"))]
            if !std::is_x86_feature_detected!("avx2") {
                return Err("Avx2Unavailable".into());
            }
            LocalRuntime::spawn_packaged_owned_expected_cancelled(
                &self.resource,
                path,
                APPROVED_WORKER_SHA256,
                cancel,
            )
        };
        self.load_started(job, started, vulkan_hash.is_some(), cancel)
    }

    fn load_started(
        &self,
        job: u64,
        started: Result<LocalRuntime, OwnedStartFailure>,
        vulkan: bool,
        cancel: &impl Fn() -> bool,
    ) -> Result<(SharedRuntime, Option<VulkanDevice>), String> {
        let (runtime, startup_error) = match started {
            Ok(runtime) => (runtime, None),
            Err(OwnedStartFailure::BeforeChild(cause)) => return Err(runtime_error(cause)),
            Err(OwnedStartFailure::AfterChild { cause, owner }) => {
                (*owner, Some(runtime_error(cause)))
            }
        };
        let shared = Arc::new(Mutex::new(runtime));
        {
            let mut s = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            // Retirement may precede a child returning from spawn, but the
            // startup reservation excludes any replacement until it finishes.
            assert_eq!(s.starting, Some(job));
            assert!(s.runtime.is_none());
            s.runtime = Some(shared.clone());
        }
        if let Some(error) = startup_error {
            return Err(error);
        }
        let device = {
            let mut runtime = shared.lock().map_err(|_| "Cleanup")?;
            if vulkan {
                Some(runtime.load_vulkan(cancel).map_err(runtime_error)?)
            } else {
                runtime.load(cancel).map_err(runtime_error)?;
                None
            }
        };
        Ok((shared, device))
    }

    fn clear_failed_startup(&self, job: u64, cause: &str) -> Result<(), String> {
        let owner = {
            let s = self.inner.lock().map_err(|_| "Cleanup")?;
            if s.starting != Some(job) || s.cleanup_uncertain {
                return Err("Cleanup".into());
            }
            s.runtime.clone()
        };
        if let Some(owner) = owner {
            self.discard_startup(job, &owner, cause)?;
        }
        Ok(())
    }

    fn recover_cpu(
        &self,
        failed_owner: &Weak<Mutex<LocalRuntime>>,
        lease: &WindowLease,
        epoch: u64,
        path: &Path,
        turn_cancel: &AtomicBool,
    ) -> Result<(PlayProfile, SharedRuntime), String> {
        let (job, operation_cancel, owner, target) = lease.dispatch(epoch, || {
            let mut s = self.inner.lock().map_err(|_| "Internal")?;
            let owner = s.runtime.clone().ok_or("Closed")?;
            if !Weak::ptr_eq(failed_owner, &Arc::downgrade(&owner))
                || s.starting.is_some()
                || s.closing.is_some()
                || s.cleanup_uncertain
                || s.device.is_none()
            {
                return Err("Closed".into());
            }
            if turn_cancel.load(Ordering::SeqCst) {
                return Err("Cancelled".into());
            }
            if s.job >= 9_007_199_254_740_991 {
                return Err("TooLarge".into());
            }
            s.job += 1;
            s.starting = Some(s.job);
            s.cancel = Arc::new(AtomicBool::new(false));
            s.phase = "loading";
            s.percent = 0;
            s.profile = None;
            s.skip_acceleration = true;
            s.acceleration_status = Some("Vulkan stopped. Recovering on CPU.");
            Ok((s.job, s.cancel.clone(), owner, s.verified_target))
        })?;
        let cancelled = || {
            turn_cancel.load(Ordering::SeqCst)
                || operation_cancel.load(Ordering::SeqCst)
                || !lease.valid(epoch)
        };
        let mut result: Result<_, String> = (|| {
            self.discard_startup(job, &owner, "Vulkan failure")?;
            let (cpu, _) = if let Some(target) = target {
                self.start_target(job, target, false, &cancelled)?
            } else {
                self.start_runtime(job, path, None, &cancelled)?
            };
            let profile = {
                let runtime = cpu.lock().map_err(|_| "Cleanup")?;
                target.map_or_else(
                    || play_profile(&runtime, false),
                    |target| target.profile(&runtime, false),
                )
            };
            lease.dispatch(epoch, || {
                let mut s = self.inner.lock().map_err(|_| "Internal")?;
                if s.job != job || cancelled() {
                    return Err("Cancelled".into());
                }
                s.profile = Some(profile.clone());
                s.verified_target = target;
                s.acceleration_status = Some("Vulkan stopped. Using CPU.");
                Ok(())
            })?;
            Ok((profile, cpu))
        })();
        if let Err(cause) = &result {
            if let Err(error) = self.clear_failed_startup(job, cause) {
                result = Err(error);
            }
            if let Ok(mut s) = self.inner.lock() {
                if s.job == job {
                    s.acceleration_status = Some("Vulkan stopped. CPU recovery did not complete.");
                }
            }
        }
        self.finish_operation(job, result.as_ref().err().map(String::as_str), None);
        result
    }

    pub(crate) fn retry_creator_on_cpu(
        self: &Arc<Self>,
        failed: &SharedRuntime,
        host: &Host,
        lease: &WindowLease,
        epoch: u64,
    ) -> Result<Option<SharedRuntime>, String> {
        let fault = failed
            .try_lock()
            .map(|runtime| runtime.accelerator_failed())
            .unwrap_or(false);
        if !fault {
            return Ok(None);
        }
        let (profile, cpu) = self.recover_cpu(
            &Arc::downgrade(failed),
            lease,
            epoch,
            &self.path(),
            &AtomicBool::new(false),
        )?;
        lease.dispatch(epoch, || {
            let active = self.inner.lock().map_err(|_| "Internal")?;
            if active.closing.is_some()
                || active.starting.is_some()
                || active.phase != "loaded"
                || !active
                    .runtime
                    .as_ref()
                    .is_some_and(|owner| Arc::ptr_eq(owner, &cpu))
            {
                return Err("Closed".into());
            }
            drop(active);
            host.configure_local_provider_with_listeners(
                profile.clone(),
                configured_provider(cpu.clone(), profile.id),
                None,
            )
        })?;
        Ok(Some(cpu))
    }

    fn discard_startup(&self, job: u64, owner: &SharedRuntime, cause: &str) -> Result<(), String> {
        let outcome = cleanup_owner(owner, |runtime| {
            runtime.terminate_and_reap().map_err(runtime_error)
        });
        let mut s = self.inner.lock().unwrap_or_else(|p| p.into_inner());
        if s.starting == Some(job)
            && s.runtime
                .as_ref()
                .is_some_and(|current| Arc::ptr_eq(current, owner))
        {
            s.profile = None;
            s.device = None;
            s.verified_target = None;
            if outcome.confirmed {
                s.runtime = None;
                s.cleanup_uncertain = false;
                s.cleanup_cause = None;
            } else {
                s.cleanup_uncertain = true;
                s.cleanup_cause = Some(cause.into());
            }
        }
        outcome.result.map_err(|_| "Cleanup".into())
    }
    pub fn unload(&self, host: &Host, lease: &WindowLease, epoch: u64) -> Result<Value, String> {
        let (job, runtime) = lease.dispatch(epoch, || {
            let (job, _) = self.begin("unloading")?;
            host.disable_local_provider();
            let mut s = self.inner.lock().map_err(|_| "Internal")?;
            s.profile = None;
            Ok((job, s.runtime.clone()))
        })?;
        let outcome = if let Some(owner) = &runtime {
            cleanup_owner(owner, |runtime| {
                runtime.terminate_and_reap().map_err(runtime_error)
            })
        } else {
            CleanupOutcome {
                confirmed: true,
                result: Ok(()),
            }
        };
        self.finish_cleanup(job, runtime.as_ref(), outcome)
    }

    /// Cleanup only the selected slot associated with this opaque native token.
    /// An older acknowledged token never touches a newer runtime or Host.
    pub(crate) fn cleanup_selected(&self, witness: &CleanupWitness) -> CleanupOutcome {
        let admitted = (|| -> Result<(u64, SharedRuntime), String> {
            let mut s = self.inner.lock().map_err(|_| "Cleanup")?;
            if witness.confirmed() {
                return Err("AlreadyClean".into());
            }
            if s.evaluation.is_some()
                || s.retained_evaluations > 0
                || s.starting.is_some()
                || s.closing.is_some()
                || matches!(
                    s.phase,
                    "choosing" | "checking" | "copying" | "loading" | "unloading"
                )
            {
                return Err("Busy".into());
            }
            let runtime = s.runtime.clone().ok_or("Cleanup")?;
            if !s
                .runtime_cleanup_witness
                .as_ref()
                .is_some_and(|(owner, current)| {
                    current.same(witness) && Weak::ptr_eq(owner, &Arc::downgrade(&runtime))
                })
            {
                return Err("Cleanup".into());
            }
            if s.job >= 9_007_199_254_740_991 {
                return Err("TooLarge".into());
            }
            s.job += 1;
            s.closing = Some(s.job);
            s.phase = "unloading";
            s.percent = 0;
            Ok((s.job, runtime))
        })();
        let (job, runtime) = match admitted {
            Ok(admitted) => admitted,
            Err(error) => {
                return CleanupOutcome {
                    confirmed: witness.confirmed(),
                    result: if witness.confirmed() {
                        Ok(())
                    } else {
                        Err(error)
                    },
                }
            }
        };
        let outcome = try_cleanup_owner(&runtime, |runtime| {
            runtime.terminate_and_reap().map_err(runtime_error)
        });
        let result = outcome.result.clone();
        let _ = self.finish_cleanup(job, Some(&runtime), outcome);
        CleanupOutcome {
            confirmed: witness.confirmed(),
            result: if witness.confirmed() {
                result
            } else {
                Err("Cleanup".into())
            },
        }
    }
    fn finish_cleanup(
        &self,
        job: u64,
        owner: Option<&SharedRuntime>,
        outcome: CleanupOutcome,
    ) -> Result<Value, String> {
        {
            let mut s = self.inner.lock().unwrap_or_else(|p| p.into_inner());
            if s.job == job {
                if s.closing == Some(job) {
                    s.closing = None;
                }
                let same = match (owner, s.runtime.as_ref()) {
                    (Some(expected), Some(current)) => Arc::ptr_eq(expected, current),
                    (None, None) => true,
                    _ => false,
                };
                if same && outcome.confirmed {
                    if let (Some(owner), Some((bound, witness))) =
                        (owner, &s.runtime_cleanup_witness)
                    {
                        if Weak::ptr_eq(bound, &Arc::downgrade(owner)) {
                            witness.confirm();
                        }
                    }
                    s.runtime_cleanup_witness = None;
                    s.runtime = None;
                    s.profile = None;
                    s.verified_target = None;
                    s.device = None;
                    s.cleanup_uncertain = false;
                    s.cleanup_cause = None;
                    if s.starting.is_none() {
                        s.phase = if outcome.result.is_ok() {
                            "unloaded"
                        } else {
                            "failed"
                        };
                        s.error = outcome.result.as_ref().err().cloned();
                        s.percent = if outcome.result.is_ok() { 100 } else { 0 };
                    }
                } else if same || s.cleanup_uncertain {
                    // Preserve the actual slot on uncertainty, including an owner
                    // arriving after retirement took its cleanup snapshot.
                    s.cleanup_uncertain = s.runtime.is_some();
                    s.phase = "failed";
                    s.error = Some("Cleanup".into());
                    s.percent = 0;
                }
            }
        }
        outcome.result?;
        self.status()
    }
    #[cfg(test)]
    fn finish_unload(&self, job: u64, result: Result<(), String>) -> Result<Value, String> {
        self.finish(job, &result);
        result?;
        self.status()
    }
    // Synchronous revocation happens before the close cleanup worker is scheduled.
    pub fn retire(&self) -> Option<(u64, Option<SharedRuntime>)> {
        let mut s = self.inner.lock().ok()?;
        s.cancel.store(true, Ordering::SeqCst);
        s.job += 1;
        s.closing = Some(s.job);
        s.phase = "unloading";
        s.profile = None;
        s.import_failure = None;
        Some((s.job, s.runtime.clone()))
    }
    pub fn close(&self, host: Option<&Host>, retired: Option<(u64, Option<SharedRuntime>)>) {
        let Some((job, _retired_runtime)) = retired else {
            return;
        };
        // Retirement remains synchronous/nonblocking on this worker gate.
        // A superseding close cannot release replacement admission before this
        // worker's already-authorized Host side effects have finished.
        let _close_worker = self.close_worker.lock().unwrap_or_else(|p| p.into_inner());
        // The evaluation drain precedes this call. Its final selected handoff
        // may have installed the actual owner AFTER synchronous retirement.
        // Validate this retirement, then capture that current slot under the
        // same gate; the earlier None snapshot is not a cleanup acknowledgement.
        let runtime = match self.inner.lock() {
            Ok(s) if s.job == job && s.closing == Some(job) => s.runtime.clone(),
            _ => return,
        };
        #[cfg(test)]
        CLOSE_REVOKE_PAUSE.with(|hook| {
            if let Some((entered, release)) = hook.borrow_mut().take() {
                let _ = entered.try_send(());
                let _ = release.recv_timeout(std::time::Duration::from_secs(5));
            }
        });
        // The closing ticket excludes a replacement while supplier revocation
        // waits outside the metadata lock. A duplicate stale close cannot revoke it.
        if let Some(host) = host {
            host.disable_local_provider();
        }
        let outcome = if let Some(owner) = &runtime {
            cleanup_owner(owner, |runtime| {
                runtime.terminate_and_reap().map_err(runtime_error)
            })
        } else {
            CleanupOutcome {
                confirmed: true,
                result: Ok(()),
            }
        };
        let _ = self.finish_cleanup(job, runtime.as_ref(), outcome);
    }
}

fn play_profile(runtime: &LocalRuntime, accelerated: bool) -> PlayProfile {
    PlayProfile {
        id: if accelerated { VULKAN_PROFILE } else { PROFILE }.into(),
        model_sha256: MODEL_SHA256.into(),
        runtime_revision: RUNTIME_COMMIT.into(),
        template_sha256: "57f1fd00f0013a2be96aa79b857391f27e23df5b5f847072b524c897e24d0361".into(),
        worker_sha256: runtime.worker_sha256().into(),
        profile_manifest_sha256: if accelerated {
            locallore_local_runtime::vulkan_profile_manifest_sha256()
        } else {
            locallore_local_runtime::profile_manifest_sha256()
        },
        context_tokens: 4096,
        director_tokens: 350,
        narrator_tokens: 350,
        deadline_ms: 120000,
        repair_limit: 1,
    }
}

fn provider_factory(owner: SharedRuntime) -> locallore::host::ProviderFactory {
    Arc::new(move || {
        Box::new(locallore_local_runtime::adapter::RuntimeProvider::new(
            owner.clone(),
        ))
    })
}

fn approved_shape(path: &Path) -> bool {
    fs::symlink_metadata(path)
        .is_ok_and(|meta| meta.is_file() && !is_reparse(&meta) && meta.len() == MODEL_BYTES)
}

fn runtime_error(error: locallore_local_runtime::Error) -> String {
    format!("{error:?}")
}

fn entry_exists(path: &Path) -> Result<bool, String> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(_) => Err("Io".into()),
    }
}

fn is_reparse(metadata: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        metadata.file_attributes() & 0x400 != 0
    }
    #[cfg(not(windows))]
    {
        metadata.file_type().is_symlink()
    }
}

fn commit_model_copy(root: &Path) -> Result<(), ImportFailure> {
    if entry_exists(&root.join(LEGACY_MODEL))
        .map_err(|code| ImportStage::Publication.failed(code))?
    {
        return Err(ImportStage::Publication.failed("ModelExists"));
    }
    // All model bytes have been flushed. Creating the empty directory commits
    // the fixed copy in one no-replace operation with no marker data to tear.
    fs::create_dir(root.join(COMMIT_MARKER)).map_err(publication_failure)
}

// A live import denies a second DELETE-access open. Reap only the uncommitted
// copy and abandoned files in the previous app-owned GUID namespace.
fn reap_imports(root: &Path) -> Result<(), String> {
    if !root.exists() {
        return Ok(());
    }
    let _pins = exports::pin_directory(root)?;
    let marker = root.join(COMMIT_MARKER);
    if !entry_exists(&marker)? {
        let _ = remove_abandoned_import(&root.join(MANAGED_COPY), Some(&marker));
    }
    for entry in fs::read_dir(root).map_err(|_| "Io")?.take(128) {
        let entry = entry.map_err(|_| "Io")?;
        let name = entry.file_name();
        let Some(id) = name
            .to_str()
            .and_then(|s| s.strip_prefix(".import-"))
            .and_then(|s| s.strip_suffix(".part"))
        else {
            continue;
        };
        if id.len() != 36
            || !id.bytes().enumerate().all(|(i, b)| {
                if [8, 13, 18, 23].contains(&i) {
                    b == b'-'
                } else {
                    b.is_ascii_hexdigit()
                }
            })
        {
            continue;
        }
        let _ = remove_abandoned_import(&entry.path(), None);
    }
    Ok(())
}
fn remove_abandoned_import(path: &Path, commit_marker: Option<&Path>) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        let handle = OpenOptions::new()
            .read(true)
            .access_mode(0x80000000 | 0x00010000)
            .share_mode(1)
            .custom_flags(0x00200000)
            .open(path)
            .map_err(|_| "Io")?;
        let meta = handle.metadata().map_err(|_| "Io")?;
        if !meta.is_file() || is_reparse(&meta) || meta.len() > MODEL_BYTES {
            return Err("InvalidInput".into());
        }
        // Another importer may have committed between the first marker check
        // and this open. No importer can publish while this handle denies writes.
        if let Some(marker) = commit_marker {
            if entry_exists(marker)? {
                return Ok(());
            }
        }
        mark_import_for_removal(&handle)
    }
    #[cfg(not(windows))]
    {
        let _ = (path, commit_marker);
        Err("Unsupported".into())
    }
}

fn mark_import_for_removal(handle: &fs::File) -> Result<(), String> {
    #[cfg(windows)]
    {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::{
            Foundation::HANDLE,
            Storage::FileSystem::{
                FileDispositionInfo, SetFileInformationByHandle, FILE_DISPOSITION_INFO,
            },
        };
        let info = FILE_DISPOSITION_INFO { DeleteFile: true };
        unsafe {
            SetFileInformationByHandle(
                HANDLE(handle.as_raw_handle()),
                FileDispositionInfo,
                (&info as *const FILE_DISPOSITION_INFO).cast(),
                std::mem::size_of::<FILE_DISPOSITION_INFO>() as u32,
            )
        }
        .map_err(|_| "Io".to_owned())
    }
    #[cfg(not(windows))]
    {
        let _ = handle;
        Err("Unsupported".into())
    }
}
fn copy_model(
    source: &Path,
    root: &Path,
    cancelled: impl Fn() -> bool,
    progress: impl Fn(&'static str, u64),
    publish: impl FnOnce() -> Result<(), ImportFailure>,
) -> Result<(), ImportFailure> {
    use ImportStage::{Destination, Publication, SourceAccess, Verification};
    progress("checking", 0);
    if cancelled() {
        return Err(SourceAccess.failed("Cancelled"));
    }
    let parent = source
        .parent()
        .ok_or_else(|| SourceAccess.failed("ModelInvalid"))?;
    let _source_pins = exports::pin_directory(parent).map_err(|code| SourceAccess.failed(code))?;
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1).custom_flags(0x00200000);
    }
    let mut input = options
        .open(source)
        .map_err(|_| SourceAccess.failed("ModelInvalid"))?;
    let meta = input
        .metadata()
        .map_err(|_| SourceAccess.failed("ModelInvalid"))?;
    if is_reparse(&meta) {
        return Err(SourceAccess.failed("ModelInvalid"));
    }
    if !meta.is_file() || meta.len() != MODEL_BYTES {
        return Err(Verification.failed("ModelInvalid"));
    }
    fs::create_dir_all(root).map_err(|_| Destination.failed("Io"))?;
    let _pins = exports::pin_directory(root).map_err(|code| Destination.failed(code))?;
    for name in [LEGACY_MODEL, COMMIT_MARKER] {
        if entry_exists(&root.join(name)).map_err(|code| Destination.failed(code))? {
            return Err(Destination.failed("ModelExists"));
        }
    }
    if available(root).map_err(|code| Destination.failed(code))? < MODEL_BYTES + 64 * 1024 * 1024 {
        return Err(Destination.failed("InsufficientSpace"));
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.access_mode(0x40000000 | 0x00010000).share_mode(1);
    }
    let mut output = options.open(root.join(MANAGED_COPY)).map_err(|error| {
        Destination.failed(if error.kind() == std::io::ErrorKind::AlreadyExists {
            "ModelExists"
        } else {
            "Io"
        })
    })?;
    let result = (|| {
        let mut digest = Sha256::new();
        let mut chunk = vec![0u8; 1024 * 1024];
        let mut count = 0;
        loop {
            if cancelled() {
                return Err(SourceAccess.failed("Cancelled"));
            }
            let n = input
                .read(&mut chunk)
                .map_err(|_| SourceAccess.failed("Io"))?;
            if n == 0 {
                break;
            }
            count += n as u64;
            if count > MODEL_BYTES {
                return Err(Verification.failed("ModelInvalid"));
            }
            digest.update(&chunk[..n]);
            output
                .write_all(&chunk[..n])
                .map_err(|_| Destination.failed("Io"))?;
            progress("copying", count * 100 / MODEL_BYTES);
        }
        if count != MODEL_BYTES || format!("{:x}", digest.finalize()) != MODEL_SHA256 {
            return Err(Verification.failed("ModelInvalid"));
        }
        output.sync_all().map_err(|_| Destination.failed("Io"))?;
        if cancelled() {
            return Err(Publication.failed("Cancelled"));
        }
        publish()
    })();
    if result.is_err() {
        let _ = mark_import_for_removal(&output);
    }
    result
}
fn available(path: &Path) -> Result<u64, String> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::{core::PCWSTR, Win32::Storage::FileSystem::GetDiskFreeSpaceExW};
        let wide = path
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>();
        let mut available = 0;
        unsafe { GetDiskFreeSpaceExW(PCWSTR(wide.as_ptr()), Some(&mut available), None, None) }
            .map_err(|_| "Io")?;
        Ok(available)
    }
    #[cfg(not(windows))]
    {
        let _ = path;
        Err("Unsupported".into())
    }
}
pub fn choose_model(owner: isize) -> Result<Option<PathBuf>, String> {
    #[cfg(windows)]
    {
        use windows::{
            core::HSTRING,
            Win32::{Foundation::HWND, System::Com::*, UI::Shell::*},
        };
        unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED)
                .ok()
                .map_err(|_| "PickerUnavailable")?;
            let result = (|| {
                let dialog: IFileOpenDialog =
                    CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)
                        .map_err(|_| "PickerUnavailable")?;
                dialog
                    .SetOptions(
                        FOS_FORCEFILESYSTEM
                            | FOS_FILEMUSTEXIST
                            | FOS_PATHMUSTEXIST
                            | FOS_NOCHANGEDIR
                            | FOS_DONTADDTORECENT,
                    )
                    .map_err(|_| "PickerUnavailable")?;
                dialog
                    .SetTitle(&HSTRING::from(
                        "Import the approved Qwen3-0.6B Q8_0 GGUF (local copy)",
                    ))
                    .map_err(|_| "PickerUnavailable")?;
                if let Err(e) = dialog.Show(Some(HWND(owner as *mut _))) {
                    return if e.code().0 as u32 == 0x800704c7 {
                        Ok(None)
                    } else {
                        Err("PickerUnavailable".into())
                    };
                }
                let item = dialog.GetResult().map_err(|_| "PickerUnavailable")?;
                let p = item
                    .GetDisplayName(SIGDN_FILESYSPATH)
                    .map_err(|_| "PickerUnavailable")?;
                let result = p
                    .to_string()
                    .map(|s| Some(PathBuf::from(s)))
                    .map_err(|_| "InvalidInput".into());
                CoTaskMemFree(Some(p.0.cast()));
                result
            })();
            CoUninitialize();
            result
        }
    }
    #[cfg(not(windows))]
    {
        let _ = owner;
        Err("Unsupported".into())
    }
}

#[cfg(test)]
mod literal_native_asset_tests;
#[cfg(test)]
mod owned_cleanup_tests;
#[cfg(test)]
mod selected_review_tests;
#[cfg(test)]
mod tests {
    use super::*;
    struct Root(PathBuf);
    impl Root {
        fn new() -> Self {
            let p = std::env::temp_dir().join(format!(
                "locallore-model-unit-{}",
                exports::identifier().unwrap()
            ));
            fs::create_dir(&p).unwrap();
            Self(p)
        }
    }
    impl Drop for Root {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn evaluation_reservation_is_atomic_and_raii_released_without_asset_access() {
        let root = Root::new();
        let manager = Arc::new(ModelManager::new(
            root.0.join("models"),
            root.0.join("missing-worker"),
        ));
        let lease = Arc::new(WindowLease::default());
        let epoch = lease.begin().unwrap();
        let first = manager.reserve_evaluation().unwrap();
        assert!(matches!(manager.reserve_evaluation(),Err(e) if e=="Busy"));
        assert_eq!(
            manager.load(&Host::new(true), &lease, epoch).unwrap_err(),
            "Busy"
        );
        assert_eq!(
            manager.unload(&Host::new(true), &lease, epoch).unwrap_err(),
            "Busy"
        );
        drop(first);
        let second = manager.reserve_evaluation().unwrap();
        drop(second);
        assert_eq!(manager.status().unwrap()["operation_id"], 0);
    }
    #[test]
    #[cfg(windows)]
    fn abandoned_import_cleanup_preserves_active_unrelated_and_approved_files() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = Root::new();
        let stale = root
            .0
            .join(format!(".import-{}.part", exports::identifier().unwrap()));
        let active = root
            .0
            .join(format!(".import-{}.part", exports::identifier().unwrap()));
        let unrelated = root.0.join(".import-not-a-guid.part");
        let approved = root.0.join(LEGACY_MODEL);
        for path in [&stale, &active, &unrelated, &approved] {
            fs::write(path, b"synthetic").unwrap();
        }
        let guard = OpenOptions::new()
            .write(true)
            .share_mode(1)
            .open(&active)
            .unwrap();
        reap_imports(&root.0).unwrap();
        assert!(!stale.exists());
        for path in [&active, &unrelated, &approved] {
            assert_eq!(fs::read(path).unwrap(), b"synthetic");
        }
        drop(guard);
        reap_imports(&root.0).unwrap();
        assert!(!active.exists());
        assert_eq!(fs::read(&approved).unwrap(), b"synthetic");
    }
    #[test]
    #[cfg(windows)]
    fn managed_copy_recovery_preserves_active_and_committed_files() {
        use std::os::windows::fs::OpenOptionsExt;
        let root = Root::new();
        let manager = ModelManager::new(root.0.clone(), root.0.join("missing-runtime"));
        let legacy = root.0.join(LEGACY_MODEL);
        let copy = root.0.join(MANAGED_COPY);
        let marker = root.0.join(COMMIT_MARKER);
        let mut writer = OpenOptions::new()
            .write(true)
            .create_new(true)
            .share_mode(1)
            .open(&copy)
            .unwrap();
        writer.write_all(b"interrupted copy").unwrap();
        assert_eq!(manager.path(), legacy);
        reap_imports(&root.0).unwrap();
        assert!(copy.exists());
        drop(writer);
        reap_imports(&root.0).unwrap();
        assert!(!copy.exists());

        fs::write(&copy, b"test copy").unwrap();
        fs::write(&marker, b"unknown file").unwrap();
        assert_eq!(manager.path(), legacy);
        reap_imports(&root.0).unwrap();
        assert_eq!(fs::read(&copy).unwrap(), b"test copy");
        assert_eq!(fs::read(&marker).unwrap(), b"unknown file");
        fs::remove_file(&marker).unwrap();
        commit_model_copy(&root.0)
            .map_err(|error| error.code)
            .unwrap();
        assert_eq!(manager.path(), copy);
        // Exercise the second marker check used if recovery opened the file
        // after a concurrent importer finished publication and closed it.
        remove_abandoned_import(&copy, Some(&marker)).unwrap();
        assert_eq!(fs::read(&copy).unwrap(), b"test copy");
        assert_eq!(manager.status().unwrap()["imported"], false);
    }
    #[test]
    #[cfg(windows)]
    #[ignore = "requires Windows symlink privilege; run explicitly when available"]
    fn abandoned_import_reparse_file_is_preserved() {
        let root = Root::new();
        let source = root.0.join("unrelated");
        fs::write(&source, b"synthetic").unwrap();
        let link = root
            .0
            .join(format!(".import-{}.part", exports::identifier().unwrap()));
        std::os::windows::fs::symlink_file(&source, &link).unwrap();
        reap_imports(&root.0).unwrap();
        assert!(fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(fs::read(&source).unwrap(), b"synthetic");
    }
    #[test]
    fn poisoned_runtime_reports_failure_and_unload_finishes_before_error() {
        let root = Root::new();
        let manager = ModelManager::new(root.0.clone(), root.0.clone());
        // Synthetic owner exercises the same lifecycle helpers without a model.
        let owner = Mutex::new(false);
        let _ = std::panic::catch_unwind(|| {
            let _guard = owner.lock().unwrap();
            panic!("synthetic owner panic");
        });
        assert!(owner_failed(&owner, |_| false));
        let (job, _) = manager.begin("unloading").unwrap();
        let cleanup = shutdown_owner(&owner, |drained| {
            *drained = true;
            Ok(())
        });
        assert!(*owner.lock().unwrap_err().into_inner());
        assert_eq!(manager.finish_unload(job, cleanup).unwrap_err(), "Cleanup");
        let status = manager.status().unwrap();
        assert_eq!(status["phase"], "failed");
        assert_eq!(status["error"], "Cleanup");
        assert_eq!(status["loaded"], false);
        assert_eq!(status["resident"], false);
        assert!(manager.begin("loading").is_ok());
    }
    #[test]
    fn delayed_same_window_cancel_cannot_cancel_a_new_operation() {
        let root = Root::new();
        let manager = ModelManager::new(root.0.clone(), root.0.clone());
        let (old, _) = manager.begin("loading").unwrap();
        manager.finish(old, &Ok(()));
        let (current, cancel) = manager.begin("loading").unwrap();
        assert_eq!(manager.cancel(old).unwrap_err(), "StaleModelOperation");
        assert!(!cancel.load(Ordering::SeqCst));
        assert!(manager.cancel(current).is_ok());
        assert!(cancel.load(Ordering::SeqCst));
    }
    #[test]
    fn old_window_cancellation_cannot_reach_a_new_model_operation() {
        let root = Root::new();
        let manager = ModelManager::new(root.0.clone(), root.0.clone());
        let lease = WindowLease::default();
        let old = lease.begin().unwrap();
        let closed = lease.invalidate("main-1").unwrap();
        lease.finish_close(closed, || {});
        let current = lease.begin().unwrap();
        let (job, cancel) = manager.begin("loading").unwrap();
        assert_eq!(
            lease.dispatch(old, || manager.cancel(job)).unwrap_err(),
            "Closed"
        );
        assert!(!cancel.load(Ordering::SeqCst));
        assert!(lease.dispatch(current, || manager.cancel(job)).is_ok());
        assert!(cancel.load(Ordering::SeqCst));
    }
    #[test]
    fn delayed_closed_operations_cannot_start_picker_or_unload_new_window() {
        let root = Root::new();
        let manager = ModelManager::new(root.0.clone(), root.0.clone());
        let lease = WindowLease::default();
        let old = lease.begin().unwrap();
        let closed = lease.invalidate("main-1").unwrap();
        lease.finish_close(closed, || {});
        let _new = lease.begin().unwrap();
        let called = AtomicBool::new(false);
        assert_eq!(
            manager
                .import(&lease, old, || {
                    called.store(true, Ordering::SeqCst);
                    Ok(None)
                })
                .unwrap_err(),
            "Closed"
        );
        assert!(!called.load(Ordering::SeqCst));
        assert_eq!(
            manager.unload(&Host::new(true), &lease, old).unwrap_err(),
            "Closed"
        );
        assert_eq!(manager.status().unwrap()["operation_id"], 0);
    }
    #[test]
    fn invalid_sources_cancel_and_missing_worker_are_honest() {
        let root = Root::new();
        let lease = Arc::new(WindowLease::default());
        let epoch = lease.begin().unwrap();
        let manager = Arc::new(ModelManager::new(
            root.0.join("models"),
            root.0.join("missing-runtime"),
        ));
        let missing = root.0.join("missing.gguf");
        let missing_parent = root.0.join("missing directory").join("model.gguf");
        let corrupt = root.0.join("corrupt model.gguf");
        fs::write(&corrupt, b"not GGUF").unwrap();
        for (source, code, stage) in [
            (&missing, "ModelInvalid", "source_access"),
            (&missing_parent, "Io", "source_access"),
            (&corrupt, "ModelInvalid", "verification"),
        ] {
            assert_eq!(
                manager
                    .import(&lease, epoch, || Ok(Some(source.clone())))
                    .unwrap_err(),
                code
            );
            let status = manager.status().unwrap();
            assert_eq!(status["phase"], "failed");
            assert_eq!(status["error"], code);
            assert_eq!(status["import_failure_stage"], stage);
        }
        assert_eq!(fs::read(&corrupt).unwrap(), b"not GGUF");
        let cancelled = manager.import(&lease, epoch, || Ok(None)).unwrap();
        assert_eq!(cancelled["phase"], "unloaded");
        assert_eq!(cancelled["error"], Value::Null);
        assert!(cancelled.get("import_failure_stage").is_none());
        assert!(!manager.path().exists());
        let host = Host::new(true);
        assert!(manager.load(&host, &lease, epoch).is_err());
        let load_failed = manager.status().unwrap();
        assert_eq!(load_failed["loaded"], false);
        assert!(load_failed.get("import_failure_stage").is_none());
    }
    #[test]
    fn import_status_distinguishes_picker_from_destination_and_clears_for_retry() {
        let root = Root::new();
        let lease = WindowLease::default();
        let epoch = lease.begin().unwrap();
        let models = root.0.join("models");
        let manager = ModelManager::new(models.clone(), root.0.join("missing-runtime"));
        assert_eq!(
            manager
                .import(&lease, epoch, || Err("PickerUnavailable".into()))
                .unwrap_err(),
            "PickerUnavailable"
        );
        assert_eq!(manager.status().unwrap()["import_failure_stage"], "picker");

        fs::write(&models, b"unrelated file").unwrap();
        assert_eq!(
            manager
                .import(&lease, epoch, || panic!(
                    "destination check precedes picker"
                ))
                .unwrap_err(),
            "UnsafeDestination"
        );
        let failed = manager.status().unwrap();
        assert_eq!(failed["import_failure_stage"], "destination");
        assert_eq!(failed["error"], "UnsafeDestination");
        assert_eq!(fs::read(&models).unwrap(), b"unrelated file");
        fs::remove_file(models).unwrap();

        let retried = manager
            .import(&lease, epoch, || {
                let pending = manager.status()?;
                assert!(pending.get("import_failure_stage").is_none());
                manager.cancel(pending["operation_id"].as_u64().unwrap())?;
                Ok(Some(root.0.join("source.gguf")))
            })
            .unwrap();
        assert_eq!(retried["phase"], "unloaded");
        assert_eq!(retried["error"], Value::Null);
        assert!(retried.get("import_failure_stage").is_none());
    }
    #[test]
    #[cfg(windows)]
    fn publication_status_keeps_public_codes_and_clears_reason_on_retry() {
        use windows::Win32::Foundation::{
            ERROR_ACCESS_DENIED, ERROR_ALREADY_EXISTS, ERROR_NOT_SAME_DEVICE,
            ERROR_SHARING_VIOLATION,
        };
        let root = Root::new();
        let manager = ModelManager::new(root.0.join("models"), root.0.join("missing-runtime"));
        for (native, code, reason) in [
            (ERROR_ACCESS_DENIED, "Io", Some("access_denied")),
            (ERROR_SHARING_VIOLATION, "Io", Some("file_in_use")),
            (ERROR_NOT_SAME_DEVICE, "Io", None),
            (ERROR_ALREADY_EXISTS, "ModelExists", None),
        ] {
            let (job, _) = manager.begin("choosing").unwrap();
            let pending = manager.status().unwrap();
            assert!(pending.get("import_failure_stage").is_none());
            assert!(pending.get("import_publication_reason").is_none());

            let failure = publication_failure(std::io::Error::from_raw_os_error(native.0 as i32));
            manager.finish_operation(job, Some(&failure.code), Some(failure.details));
            let status = manager.status().unwrap();
            assert_eq!(status["error"], code);
            assert_eq!(status["import_failure_stage"], "publication");
            assert_eq!(
                status
                    .get("import_publication_reason")
                    .and_then(Value::as_str),
                reason
            );
        }
    }
    #[test]
    fn truncated_model_at_managed_path_is_not_offered_for_load() {
        let root = Root::new();
        let models = root.0.join("models");
        fs::create_dir(&models).unwrap();
        let manager = Arc::new(ModelManager::new(models, root.0.join("missing-runtime")));
        let target = manager.path();
        let truncated = b"incomplete model";
        fs::write(&target, truncated).unwrap();

        assert_eq!(manager.status().unwrap()["imported"], false);
        let lease = Arc::new(WindowLease::default());
        let epoch = lease.begin().unwrap();
        assert_eq!(
            manager.load(&Host::new(true), &lease, epoch).unwrap_err(),
            "ModelInvalid"
        );
        assert_eq!(manager.status().unwrap()["imported"], false);
        assert_eq!(fs::read(&target).unwrap(), truncated);
    }
    #[test]
    #[cfg(windows)]
    #[ignore = "requires an approved local GGUF and space for one verified copy"]
    fn verified_import_preserves_atomic_publication_and_success_status() {
        let root = Root::new();
        let source = PathBuf::from(
            std::env::var_os("LOCALLORE_IMPORT_TEST_MODEL")
                .expect("explicit approved GGUF path required"),
        )
        .canonicalize()
        .unwrap();
        let models = root.0.join("models");
        let failure = copy_model(
            &source,
            &models,
            || false,
            |_, _| {},
            || Err(ImportStage::Publication.failed("Io")),
        )
        .expect_err("publication fault");
        assert!(matches!(failure.details.stage, ImportStage::Publication));
        assert_eq!(failure.code, "Io");
        assert!(fs::read_dir(&models).unwrap().next().is_none());

        let lease = WindowLease::default();
        let epoch = lease.begin().unwrap();
        let resource = root.0.join("missing-runtime");
        let manager = ModelManager::new(models.clone(), resource.clone());
        let success = manager
            .import(&lease, epoch, || Ok(Some(source.clone())))
            .unwrap();
        assert_eq!(success["phase"], "unloaded");
        assert_eq!(success["imported"], true);
        assert_eq!(success["percent"], 100);
        assert_eq!(success["error"], Value::Null);
        assert!(success.get("import_failure_stage").is_none());
        assert_eq!(fs::metadata(&source).unwrap().len(), MODEL_BYTES);
        assert_eq!(fs::metadata(manager.path()).unwrap().len(), MODEL_BYTES);
        drop(manager);

        let reopened = Arc::new(ModelManager::new(models.clone(), resource.clone()));
        let status = reopened.status().unwrap();
        assert_eq!(status["operation_id"], 0);
        assert_eq!(status["phase"], "unloaded");
        assert_eq!(status["imported"], true);
        assert_eq!(status["resident"], false);
        let lease = Arc::new(WindowLease::default());
        let epoch = lease.begin().unwrap();
        for selected in [source.clone(), reopened.path()] {
            assert_eq!(
                reopened
                    .import(&lease, epoch, || Ok(Some(selected)))
                    .unwrap_err(),
                "ModelExists"
            );
            let status = reopened.status().unwrap();
            assert_eq!(status["imported"], true);
            assert_eq!(status["import_failure_stage"], "destination");
        }
        // Only the approved bytes can reach the deliberately absent worker.
        assert_eq!(
            reopened.load(&Host::new(true), &lease, epoch).unwrap_err(),
            "WorkerUnavailable"
        );
        assert_eq!(fs::read_dir(&models).unwrap().count(), 2);
        assert_eq!(reopened.path(), models.join(MANAGED_COPY));
        assert!(models.join(COMMIT_MARKER).is_dir());

        let occupied = root.0.join("occupied-models");
        fs::create_dir(&occupied).unwrap();
        let manager = ModelManager::new(occupied.clone(), resource);
        let target = manager.path();
        let truncated = b"incomplete model";
        fs::write(&target, truncated).unwrap();
        assert_eq!(
            manager
                .import(&lease, epoch, || Ok(Some(source)))
                .unwrap_err(),
            "ModelExists"
        );
        let status = manager.status().unwrap();
        assert_eq!(status["imported"], false);
        assert_eq!(status["import_failure_stage"], "destination");
        assert_eq!(fs::read(&target).unwrap(), truncated);
        assert_eq!(fs::read_dir(occupied).unwrap().count(), 1);
    }
    #[test]
    fn retirement_fences_late_metadata_and_new_loads_until_cleanup() {
        let root = Root::new();
        let manager = ModelManager::new(root.0.clone(), root.0.clone());
        let (job, cancel) = manager.begin("checking").unwrap();
        let retired = manager.retire();
        assert!(cancel.load(Ordering::SeqCst));
        manager.progress(job, "loaded", 100);
        manager.finish(job, &Ok(()));
        assert_eq!(manager.status().unwrap()["phase"], "unloading");
        assert_eq!(manager.begin("loading").err().unwrap(), "Busy");
        manager.close(None, retired);
        assert_eq!(manager.status().unwrap()["loaded"], false);
        assert!(manager.begin("loading").is_ok());
    }
}
