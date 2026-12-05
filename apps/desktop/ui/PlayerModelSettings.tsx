import { useEffect, useState, useSyncExternalStore } from "react";
import {
    getPlayerPreferenceEdit,
    modelOnLaunchKey,
    subscribePlayerPreferences,
    writePlayerPreference,
} from "./desktop-preferences";
import type { Controller } from "./controller";
import type { ModelState, State } from "./model";
import {
    activeModelBackend,
    loadOnLaunch,
    modelStatus,
} from "./player-model-status";
import { importFailureMessage } from "./ModelPanel";

const chooseModelLabel = "Choose model file";
const loadModelLabel = "Load model";

function modelIssue(model: ModelState | null, visibleError: string | null) {
    if (
        visibleError === "ModelOperationUnknown" ||
        visibleError === "StaleModelOperation"
    )
        return "The model operation has changed. Refresh status before trying again.";
    if (!model?.error) return;
    if (model.resident)
        return "Unload the model to finish stopping it before loading it again.";
    const importIssue = importFailureMessage(
        model,
        chooseModelLabel,
        loadModelLabel,
    );
    if (importIssue) return importIssue;
    if (model.error === "WorkerUnavailable")
        return "The dialogue engine could not start. Verify the installed files in Steam or restore the runtime folder from the standalone ZIP, then choose Load model. If it still fails, check that the Microsoft Visual C++ x64 runtime with OpenMP is installed.";
    if (model.bundled && model.error === "ModelInvalid")
        return "The included model failed verification. Verify the installed files in Steam or extract the standalone ZIP again. You can also choose a verified local copy.";
    return model.imported
        ? "The model could not start. Try loading it again. If it keeps failing, check local model management in Story Lab."
        : "The model is unavailable. Choose the approved model file to try again.";
}

export function PlayerModelSettings({
    controller: c,
    state: s,
}: {
    controller: Controller;
    state: State;
}) {
    const [checking, setChecking] = useState(true);
    const [accelerationError, setAccelerationError] = useState<string | null>(
        null,
    );
    const modelOnLaunch = useSyncExternalStore(subscribePlayerPreferences, () =>
        getPlayerPreferenceEdit(modelOnLaunchKey),
    );
    useEffect(() => {
        let active = true;
        void c.refreshModel().then(() => {
            if (active) setChecking(false);
        });
        return () => {
            active = false;
        };
    }, [c]);

    const model = s.model;
    const blocked = s.modelBusy || checking || s.disposed || !model;
    const copying = s.modelBusy && model?.phase === "copying";
    const issue = s.modelBusy ? undefined : modelIssue(model, s.visibleError);
    const acceleration = model?.hardware_acceleration;
    const backend = !checking && !s.modelBusy && activeModelBackend(model);
    const offerBundled =
        !blocked &&
        model.bundled_available === true &&
        !model.bundled &&
        !model.loaded &&
        !model.resident &&
        model.phase === "failed" &&
        Boolean(model.error) &&
        !model.import_failure_stage;
    return (
        <section className="shell-settings-section player-model-settings">
            <div className="player-model-heading">
                <h3>Local model</h3>
                <span className="player-model-status" role="status">
                    {backend
                        ? `Active backend: ${backend}`
                        : modelStatus(model, checking, s.modelBusy)}
                </span>
            </div>
            <p>
                {model?.bundled
                    ? "The 640 MB Qwen3-0.6B model is included in this installation. Your dialogue stays on this device."
                    : model?.imported
                      ? "Your installed model runs on this device. You can change when it starts below."
                      : "Choose the approved local model to interpret your actions and voice character replies."}
            </p>
            {model?.bundled && !model.imported && (
                <p role="alert">The included model is incomplete. Verify the installed files in Steam or extract the full standalone ZIP again. You can also choose a local model file.</p>
            )}
            {copying && (
                <progress
                    max={100}
                    value={model.percent}
                    aria-label="Model installation progress"
                />
            )}
            {issue && <p role="alert">{issue}</p>}
            {offerBundled && (
                <p>The included model is still available as a fallback.</p>
            )}
            {model?.resident && !s.modelBusy ? (
                <p>Unloading stops model work and keeps the installed copy.</p>
            ) : (
                !model?.imported &&
                !model?.bundled &&
                !s.modelBusy && (
                    <p>
                        Install the approved Qwen3-0.6B Q8_0 GGUF from a local
                        file. LocalLore saves its own copy, which uses about 640
                        MB.
                    </p>
                )
            )}
            <div className="shell-actions">
                {offerBundled && (
                    <button
                        type="button"
                        className="shell-secondary"
                        disabled={s.pending !== null}
                        onClick={() => void c.useBundledModel()}
                    >
                        Use included model
                    </button>
                )}
                {model?.resident ? (
                    <button
                        type="button"
                        className="shell-secondary"
                        disabled={blocked}
                        onClick={() => void c.modelAction("model_unload")}
                    >
                        Unload model
                    </button>
                ) : model?.imported ? (
                    <button
                        type="button"
                        className="shell-primary"
                        disabled={blocked}
                        onClick={() => void c.modelAction("model_load")}
                    >
                        {loadModelLabel}
                    </button>
                ) : (
                    <button
                        type="button"
                        className="shell-primary"
                        disabled={blocked}
                        onClick={() => void c.modelAction("model_import")}
                    >
                        {chooseModelLabel}…
                    </button>
                )}
                {model?.bundled && model.imported && !model.resident && (
                    <button type="button" className="shell-secondary" disabled={blocked}
                        onClick={() => void c.modelAction("model_import")}>
                        {chooseModelLabel}…
                    </button>
                )}
                {s.modelBusy && (
                    <button
                        type="button"
                        className="shell-secondary"
                        disabled={
                            !s.modelCancelReady || model?.phase === "choosing"
                        }
                        onClick={() => void c.cancelModel()}
                    >
                        Cancel model operation
                    </button>
                )}
                <button
                    type="button"
                    className="shell-text-button"
                    disabled={checking || s.modelBusy || s.disposed}
                    onClick={() => {
                        setChecking(true);
                        void c.refreshModel().then(() => setChecking(false));
                    }}
                >
                    Refresh status
                </button>
            </div>
            {(acceleration === "auto" || acceleration === "cpu_only") && (
                <>
                    <div className="shell-actions player-hardware-settings">
                        <label>
                            Hardware acceleration{" "}
                            <select
                                value={acceleration}
                                disabled={blocked || s.pending !== null}
                                onChange={async (event) => {
                                    const mode = event.currentTarget.value;
                                    if (mode !== "auto" && mode !== "cpu_only")
                                        return;
                                    setAccelerationError(null);
                                    if (
                                        (await c.setHardwareAcceleration(mode)) ===
                                        false
                                    )
                                        setAccelerationError(
                                            "Could not change hardware acceleration. Check the model status and try again.",
                                        );
                                }}
                            >
                                <option value="auto">Auto</option>
                                <option value="cpu_only">CPU only</option>
                            </select>
                        </label>
                        <button
                            type="button"
                            className="shell-secondary"
                            disabled={
                                blocked ||
                                s.pending !== null ||
                                acceleration !== "auto"
                            }
                            onClick={async () => {
                                setAccelerationError(null);
                                if (
                                    (await c.retryHardwareAcceleration()) === false
                                )
                                    setAccelerationError(
                                        "Could not retry hardware acceleration. Check the model status and try again.",
                                    );
                            }}
                        >
                            Retry acceleration
                        </button>
                    </div>
                    <p>
                        Auto uses acceleration when available and can fall back
                        to CPU. Retry after changing your hardware or drivers.
                    </p>
                    {!s.modelBusy && accelerationError && (
                        <p role="alert">{accelerationError}</p>
                    )}
                    {model?.acceleration_status && (
                        <details>
                            <summary>Acceleration details</summary>
                            <p>{model.acceleration_status}</p>
                        </details>
                    )}
                </>
            )}
            {model?.imported && (
                <label>
                    <input
                        type="checkbox"
                        checked={loadOnLaunch(model, modelOnLaunch.value)}
                        disabled={modelOnLaunch.status === "saving"}
                        onChange={(event) => {
                            void writePlayerPreference(
                                modelOnLaunchKey,
                                event.target.checked ? "true" : "false",
                            ).catch(() => {});
                        }}
                    />
                    Load this model when I open LocalLore
                </label>
            )}
            {modelOnLaunch.status === "error" && model?.imported && (
                <p role="status">The startup preference could not be saved.</p>
            )}
        </section>
    );
}
