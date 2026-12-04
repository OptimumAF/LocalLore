import { useEffect, useState, useSyncExternalStore } from "react";
import {
    getPlayerPreferenceEdit,
    modelOnLaunchKey,
    subscribePlayerPreferences,
    writePlayerPreference,
} from "./desktop-preferences";
import type { Controller } from "./controller";
import type { ModelState, State } from "./model";
import { loadOnLaunch, modelStatus } from "./player-model-status";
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
    return (
        <section className="shell-settings-section player-model-settings">
            <div className="player-model-heading">
                <h3>Local model</h3>
                <span className="player-model-status" role="status">
                    {modelStatus(model, checking, s.modelBusy)}
                </span>
            </div>
            <p>
                {model?.bundled
                    ? "Qwen3-0.6B runs on your CPU. Its 640 MB model is included in this installation. Your dialogue stays on this device."
                    : model?.imported
                      ? "Your installed Qwen3-0.6B copy runs on this device. You can change when it starts below."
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
