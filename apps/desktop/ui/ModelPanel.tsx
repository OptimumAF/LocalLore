import type { Controller } from "./controller";
import type { ModelState, State } from "./model";
import { activeModelBackend, modelPackageRecovery } from "./player-model-status";

export function importFailureMessage(
    model: ModelState,
    chooseLabel = "Choose GGUF & import local copy",
    loadLabel = "Load CPU model",
): string | undefined {
    switch (model.import_failure_stage) {
        case "picker":
            return `The file picker could not complete. Select “${chooseLabel}” to try again.`;
        case "source_access":
            return "LocalLore could not read the selected file. Choose a readable local copy of the approved GGUF and retry import.";
        case "verification":
            return "The selected file did not match the approved model. Choose the approved Qwen3-0.6B Q8_0 GGUF and retry import.";
        case "destination":
            if (model.error === "InsufficientSpace")
                return "App storage is low on space. Free space on the drive that holds LocalLore’s app data and retry import.";
            if (model.error !== "ModelExists")
                return "LocalLore could not write the model to app storage. Check free space and that LocalLore can write to its app data, then retry import.";
            break;
        case "publication":
            if (model.error === "ModelExists") break;
            if (model.error === "Io") {
                switch (model.import_publication_reason) {
                    case "access_denied":
                        return "Windows denied LocalLore access while saving the verified model. Check the app storage permissions, then retry import.";
                    case "file_in_use":
                        return "Windows reported a file in use while LocalLore was saving the verified model. Close other apps using LocalLore's model storage, then retry import.";
                }
            }
            return "LocalLore verified the selected file and could not finish saving the copy to app storage. Check that LocalLore can write to its app data and retry import.";
        default:
            return undefined;
    }
    return model.imported
        ? `A local model is already imported. Select “${loadLabel}”.`
        : "A file already occupies the model storage location. Refresh status and check LocalLore’s app storage before retrying import.";
}

export function ModelPanel({
    controller: c,
    state: s,
}: {
    controller: Controller;
    state: State;
}) {
    if (!s.modelShown) return null;
    const model = s.model;
    const pickerUnavailable = model?.file_picker_available === false;
    const loadLabel = model?.hardware_acceleration
        ? "Load model"
        : "Load CPU model";
    const backend = !s.modelBusy && activeModelBackend(model);
    return (
        <section className="model-panel" aria-label="Local model management">
            <h2>Local model</h2>
            <p>
                Experimental Windows x64 profile. One verified Qwen3-0.6B
                Q8_0 model serves separate director and narrator contexts.
                Constrained English scene actions only. Quality and offline
                qualification remain pending. No downloads or cloud fallback.
            </p>
            {model &&
                (pickerUnavailable ? (
                    <p>This session uses installed model files.</p>
                ) : (
                    <p>
                        Import copies approximately 640 MB into app-local storage.
                        Only the approved artifact is accepted; your source file
                        stays unchanged.
                    </p>
                ))}
            <div className="export-actions">
                {model && !pickerUnavailable && (
                    <button
                        disabled={s.modelBusy || model.resident}
                        onClick={() => void c.modelAction("model_import")}
                    >
                        Choose GGUF & import local copy
                    </button>
                )}
                <button
                    disabled={s.modelBusy || !model?.imported || model.resident}
                    onClick={() => void c.modelAction("model_load")}
                >
                    {loadLabel}
                </button>
                <button
                    disabled={s.modelBusy || !model?.resident}
                    onClick={() => void c.modelAction("model_unload")}
                >
                    Unload model & cancel local work
                </button>
                <button
                    disabled={!s.modelBusy || !s.modelCancelReady}
                    onClick={() => void c.cancelModel()}
                >
                    Cancel model operation
                </button>
                <button onClick={() => void c.refreshModel()}>
                    Refresh status
                </button>
            </div>
            {["ModelOperationUnknown", "StaleModelOperation"].includes(
                s.visibleError ?? "",
            ) && (
                <p role="alert">
                    Operation status changed or is not yet available. Refresh
                    status and retry cancellation for the current operation.
                </p>
            )}
            <p role="status">
                {model?.phase === "unloading"
                    ? "Unloading and waiting for local work to stop"
                    : (model?.phase ?? "Checking status")}
                {s.modelBusy ? ` - ${model?.percent ?? 0}%` : ""}
            </p>
            {backend && <p>Active backend: {backend}</p>}
            {pickerUnavailable && !model?.imported && !model?.error && (
                <p role="alert">{modelPackageRecovery}</p>
            )}
            {s.modelBusy && (
                <progress
                    max={100}
                    value={model?.percent ?? 0}
                    aria-label="Model operation progress"
                />
            )}
            {model?.error && (
                <p role="alert">
                    {model.resident && model.error === "Cleanup" ? (
                        <>
                            Local worker cleanup could not be confirmed. Choose
                            Unload model to retry cleanup before loading another
                            model.
                        </>
                    ) : pickerUnavailable ? (
                        <>
                            {model.error}.{" "}
                            {model.resident
                                ? "Unload the model to finish stopping it before loading again."
                                : model.imported
                                  ? "Retry loading after checking the installed runtime."
                                  : modelPackageRecovery}
                        </>
                    ) : (
                        (importFailureMessage(model, undefined, loadLabel) ?? (
                            <>
                                {model.error}. Choose the approved artifact,
                                free disk space or retry loading. Real-model
                                failure never selects a fake provider.
                            </>
                        ))
                    )}
                </p>
            )}
            <details>
                <summary>Verified profile & provenance</summary>
                <pre>
                    {JSON.stringify(
                        model?.profile ?? model?.available_profile,
                        null,
                        2,
                    )}
                </pre>
            </details>
        </section>
    );
}
