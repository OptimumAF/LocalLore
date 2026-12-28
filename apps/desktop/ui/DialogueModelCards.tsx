import { useId, useLayoutEffect, useRef, useState } from "react";
import type { DialogueModel, DialogueModelCatalog } from "./model";

const numbers = new Intl.NumberFormat();

function formatBytes(bytes: number) {
    return `${numbers.format(bytes)} bytes`;
}

function needsSpace(
    catalog: DialogueModelCatalog,
    model: DialogueModel,
    action: "install" | "import",
) {
    const required =
        action === "install" ? model.download_space : model.import_space;
    return (
        catalog.free_bytes != null &&
        catalog.free_bytes < (required ?? model.bytes)
    );
}

function Notice({ notice }: { notice: string }) {
    const [copyStatus, setCopyStatus] = useState<"copied" | "failed">();
    if (!notice) return null;
    const url = notice.startsWith("https://") ? notice : null;
    const externalLinksBlocked = "__TAURI_INTERNALS__" in window;
    return (
        <>
            <p className="player-model-notice">
                {url && "Model terms and notices: "}
                {url && !externalLinksBlocked ? (
                    <a href={url} target="_blank" rel="noopener noreferrer">
                        {url}
                    </a>
                ) : (
                    notice
                )}
            </p>
            {url && externalLinksBlocked && (
                <p>Copy the link to open it in your browser.</p>
            )}
            <button
                type="button"
                className="shell-text-button"
                onClick={async () => {
                    try {
                        await navigator.clipboard.writeText(notice);
                        setCopyStatus("copied");
                    } catch {
                        setCopyStatus("failed");
                    }
                }}
            >
                {url ? "Copy notice link" : "Copy notice"}
            </button>
            {copyStatus === "copied" && (
                <p role="status">
                    {url ? "Notice link copied." : "Notice copied."}
                </p>
            )}
            {copyStatus === "failed" && (
                <p role="status">
                    Could not copy. Select the notice text above to copy it.
                </p>
            )}
        </>
    );
}

function InstallConsent({
    model,
    action,
    disabled,
    onDismiss,
    onConfirm,
}: {
    model: DialogueModel;
    action: "install" | "import";
    disabled: boolean;
    onDismiss: () => void;
    onConfirm: () => void;
}) {
    const dialog = useRef<HTMLDialogElement>(null);
    const title = useId();
    const description = useId();
    const importing = action === "import";
    useLayoutEffect(() => {
        const element = dialog.current;
        element?.showModal();
        return () => element?.close();
    }, []);
    return (
        <dialog
            ref={dialog}
            className="shell-dialog"
            aria-labelledby={title}
            aria-describedby={description}
            onCancel={(event) => {
                event.preventDefault();
                onDismiss();
            }}
        >
            <header>
                <h2 id={title}>
                    {importing ? "Import" : "Get"} {model.name}?
                </h2>
            </header>
            <div className="shell-dialog-content">
                <p id={description}>
                    {importing ? (
                        <>
                            Choose a previously downloaded GGUF from the listed
                            source. LocalLore will verify the file, save a local
                            copy ({formatBytes(model.bytes)}), and try to switch
                            to this model.
                        </>
                    ) : (
                        <>
                            LocalLore will connect to the listed source to
                            download{" "}
                            {formatBytes(model.download_bytes ?? model.bytes)},
                            verify the file, and try to switch to this model.
                        </>
                    )}{" "}
                    Your story and messages stay on this device.
                </p>
                <p className="player-model-notice">Source: {model.source}</p>
                <Notice key={model.notice} notice={model.notice} />
                <p>Continue to agree to the model terms.</p>
                <div className="shell-actions">
                    <button
                        type="button"
                        className="shell-secondary"
                        onClick={onDismiss}
                        autoFocus
                    >
                        Back
                    </button>
                    <button
                        type="button"
                        className="shell-primary"
                        disabled={disabled}
                        onClick={onConfirm}
                    >
                        {importing
                            ? "Agree and choose file"
                            : "Agree and download"}
                    </button>
                </div>
            </div>
        </dialog>
    );
}

export type DialogueModelAction = "install" | "import" | "select" | "remove";

export function DialogueModelCards({
    catalog,
    blocked,
    onAction,
}: {
    catalog: DialogueModelCatalog;
    blocked: boolean;
    onAction: (action: DialogueModelAction, modelId: string) => void;
}) {
    const [consenting, setConsenting] = useState<{
        model: DialogueModel;
        action: "install" | "import";
    } | null>(null);
    const manageFiles = catalog.manage_files !== false;
    return (
        <div className="player-model-options">
            <h4>Dialogue models</h4>
            {!manageFiles && (
                <p>
                    This background session can switch between models installed
                    in its own profile. Download, import and removal are only
                    available in desktop Settings.
                </p>
            )}
            {catalog.free_bytes != null && (
                <p>Free space: {formatBytes(catalog.free_bytes)}</p>
            )}
            {catalog.models.map((model) => {
                const bundled = model.id === "bundled";
                const downloadTooLarge = needsSpace(catalog, model, "install");
                const importTooLarge = needsSpace(catalog, model, "import");
                const acquisitionBlocked =
                    blocked || !model.notice || !model.source;
                return (
                    <article
                        key={model.id}
                        className="player-model-card"
                        aria-label={model.name}
                    >
                        <h5>{model.name}</h5>
                        {model.preview && <p>Preview</p>}
                        <p>
                            {model.installed
                                ? model.selected
                                    ? "Selected"
                                    : "Installed"
                                : model.selected
                                  ? "Selected · Not installed"
                                  : "Not installed"}
                            {" · "}
                            {formatBytes(model.bytes)}
                        </p>
                        <p className="player-model-notice">
                            Source: {model.source}
                        </p>
                        {model.preview && model.id === "gemma3-4b" && (
                            <p>
                                A larger model for dialogue and writing.
                                Previewed on RTX 3080; startup checks your
                                current hardware.
                            </p>
                        )}
                        <Notice key={model.notice} notice={model.notice} />
                        <div className="shell-actions">
                            {manageFiles && !bundled && !model.installed && (
                                <>
                                    <button
                                        type="button"
                                        className="shell-primary"
                                        disabled={
                                            acquisitionBlocked ||
                                            downloadTooLarge
                                        }
                                        onClick={() =>
                                            setConsenting({
                                                model,
                                                action: "install",
                                            })
                                        }
                                    >
                                        Get free model
                                    </button>
                                    <button
                                        type="button"
                                        className="shell-secondary"
                                        disabled={
                                            acquisitionBlocked || importTooLarge
                                        }
                                        onClick={() =>
                                            setConsenting({
                                                model,
                                                action: "import",
                                            })
                                        }
                                    >
                                        Import downloaded GGUF…
                                    </button>
                                </>
                            )}
                            {model.installed && !model.selected && (
                                <button
                                    type="button"
                                    className="shell-secondary"
                                    disabled={blocked}
                                    onClick={() => onAction("select", model.id)}
                                >
                                    {bundled
                                        ? "Use included model"
                                        : "Use this model"}
                                </button>
                            )}
                            {manageFiles &&
                                !bundled &&
                                model.installed &&
                                !model.selected && (
                                    <button
                                        type="button"
                                        className="shell-secondary"
                                        disabled={blocked}
                                        onClick={() => onAction("remove", model.id)}
                                    >
                                        Remove model
                                    </button>
                                )}
                        </div>
                        {manageFiles &&
                            !bundled &&
                            !model.installed &&
                            downloadTooLarge &&
                            importTooLarge && (
                                <p>
                                    Free up disk space, then refresh status to
                                    try again.
                                </p>
                            )}
                        {manageFiles &&
                            !bundled &&
                            model.installed &&
                            model.selected && (
                                <p>
                                    Switch to the included model before removing
                                    this model.
                                </p>
                            )}
                    </article>
                );
            })}
            {manageFiles && consenting && (
                <InstallConsent
                    model={consenting.model}
                    action={consenting.action}
                    disabled={
                        blocked ||
                        !catalog.models.some(
                            (model) =>
                                model.id === consenting.model.id &&
                                !model.installed &&
                                model.source === consenting.model.source &&
                                model.bytes === consenting.model.bytes &&
                                model.notice === consenting.model.notice,
                        ) ||
                        needsSpace(catalog, consenting.model, consenting.action)
                    }
                    onDismiss={() => setConsenting(null)}
                    onConfirm={() => {
                        setConsenting(null);
                        onAction(consenting.action, consenting.model.id);
                    }}
                />
            )}
        </div>
    );
}
