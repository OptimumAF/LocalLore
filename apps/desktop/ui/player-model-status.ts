import type { ModelState } from "./model";

export const modelPackageRecovery =
    "Verify the installed files in Steam or use a complete standalone extraction in a separate folder. Keep your existing saves and player data.";

const operationLabels: Record<string, string> = {
    choosing: "Waiting for you to choose a file",
    checking: "Verifying the model file",
    copying: "Installing the model",
    loading: "Loading the model",
    unloading: "Unloading the model",
};

export function loadOnLaunch(model: ModelState | null, preference: string | null | undefined) {
    if (preference === "false") return false;
    return preference === "true" || Boolean(model?.imported || model?.bundled);
}

export function modelStatus(
    model: ModelState | null,
    checking: boolean,
    busy: boolean,
) {
    if (busy)
        return (
            operationLabels[model?.phase ?? ""] ?? "Starting model operation"
        );
    if (checking) return "Checking model status";
    if (!model) return "Model status unavailable";
    if (model.loaded) return "Active on this device";
    if (model.phase === "cancelled") return "Startup cancelled · Ready to load";
    if (model.error || model.resident) return "Model needs attention";
    if (model.imported) return "Installed · Ready to load";
    return "Model not installed";
}

export function activeModelBackend(model: ModelState | null) {
    if (!model?.loaded) return;
    const backend =
        model.backend === "cpu"
            ? "CPU"
            : model.backend === "vulkan"
              ? "Vulkan"
              : null;
    if (!backend) return;
    return model.device ? `${backend} — ${model.device}` : backend;
}
