import { useId, useState } from "react";
import type { Controller } from "./controller";
import type { ContextWindowSetting, ContextWindowStatus } from "./model";

const minimum = 4096;
const initial = 8192;
const step = 1024;
const contextMarks = [minimum, initial, 16384, 32768];
const numbers = new Intl.NumberFormat();
const refusalReasons: Record<string, string> = {
    Timeout: "The context check took too long.",
    ModelVerificationTooSlow:
        "The model did not complete verification within the playback budget.",
    InsufficientMemory:
        "Available system memory is too low for this context window.",
    OffloadMemory: "Available GPU memory is too low for this context window.",
    ContextLimit:
        "The worker could not fit the verification prompt in this window.",
    ContextUnsupported:
        "The selected model does not support this context window.",
};

export function ContextWindowSettings({
    controller,
    status,
    blocked,
}: {
    controller: Controller;
    status: ContextWindowStatus;
    blocked: boolean;
}) {
    const [draft, setDraft] = useState<{
        mode: ContextWindowSetting["mode"];
        tokens: number;
    } | null>(null);
    const [refusal, setRefusal] = useState<string | null>(null);
    const slider = useId();
    const ticks = useId();
    const guidance = useId();
    const maximum = Math.floor(status.max_tokens / step) * step;
    const manualAvailable = maximum >= minimum;
    const marks = contextMarks.filter((mark) => mark <= maximum);
    const mode = draft?.mode ?? status.mode;
    const proposed =
        draft?.tokens ??
        (status.mode === "manual" ? status.requested_tokens : initial);
    const tokens = Math.max(
        minimum,
        Math.min(maximum, Math.round(proposed / step) * step),
    );

    async function apply() {
        const setting: ContextWindowSetting =
            mode === "auto" ? { mode } : { mode, tokens };
        setRefusal(null);
        // Keep the draft across polling and refusal. Only clear it when the
        // native status reports the requested setting and a successful check.
        setDraft({ mode, tokens });
        const previous = controller.get().model;
        const accepted = await controller.setContextWindow(setting);
        const { model, visibleError } = controller.get();
        const current = model?.context_window;
        if (
            model?.phase === "cancelled" ||
            (!accepted && visibleError === "Cancelled")
        ) {
            setRefusal("Context check cancelled. Your draft is still here.");
        } else if (
            accepted &&
            !model?.error &&
            current?.mode === mode &&
            (mode === "auto" ||
                (current.requested_tokens === tokens &&
                    current.effective_tokens === tokens))
        ) {
            setDraft(null);
        } else {
            const detail =
                model?.operation_id !== previous?.operation_id ||
                model?.operation_detail !== previous?.operation_detail
                    ? model?.operation_detail
                    : undefined;
            const reason =
                refusalReasons[model?.error ?? visibleError ?? ""] ??
                "The context check did not confirm this setting.";
            setRefusal(
                detail ?? `${reason} Try fewer tokens or switch to Auto.`,
            );
        }
    }

    return (
        <fieldset className="player-context-window" disabled={blocked}>
            <legend>Context window</legend>
            <p>
                Requested: {numbers.format(status.requested_tokens)} tokens (
                {status.mode === "auto" ? "Auto" : "Manual"}). In use:{" "}
                {status.effective_tokens == null
                    ? "Not active"
                    : `${numbers.format(status.effective_tokens)} tokens`}
                .
            </p>
            {status.supported_tokens != null && (
                <p>
                    Last verified on this setup:{" "}
                    {numbers.format(status.supported_tokens)} tokens.
                </p>
            )}
            <label>
                <input
                    type="checkbox"
                    role="switch"
                    aria-label="Manual context"
                    checked={mode === "manual"}
                    disabled={!manualAvailable}
                    onChange={(event) => {
                        setRefusal(null);
                        setDraft({
                            mode: event.currentTarget.checked
                                ? "manual"
                                : "auto",
                            tokens,
                        });
                    }}
                />{" "}
                {mode === "manual" ? "Manual" : "Auto"}
            </label>
            {mode === "manual" && manualAvailable && (
                <div className="player-context-range">
                    <label htmlFor={slider}>
                        Manual context: {numbers.format(tokens)} tokens
                    </label>
                    <input
                        id={slider}
                        type="range"
                        aria-valuetext={`${numbers.format(tokens)} tokens`}
                        aria-describedby={guidance}
                        min={minimum}
                        max={maximum}
                        step={step}
                        list={ticks}
                        value={tokens}
                        onChange={(event) => {
                            setRefusal(null);
                            setDraft({
                                mode,
                                tokens: event.currentTarget.valueAsNumber,
                            });
                        }}
                    />
                    <datalist id={ticks}>
                        {marks.map((mark) => (
                            <option
                                key={mark}
                                value={mark}
                                label={`${mark / step}K`}
                            />
                        ))}
                    </datalist>
                    <div className="player-context-ticks" aria-hidden="true">
                        <span>4K</span>
                        {marks.slice(1).map((mark) => (
                            <span
                                key={mark}
                                style={{
                                    left: `${(100 * (mark - minimum)) / (maximum - minimum)}%`,
                                }}
                            >
                                {mark / step}K
                            </span>
                        ))}
                    </div>
                </div>
            )}
            <p id={guidance}>
                Auto defaults to 4K.{" "}
                {manualAvailable
                    ? "Larger windows can use more memory and take longer. Apply and test runs a live check on this model and hardware."
                    : "Manual context is unavailable for this model and hardware. Use Auto."}
            </p>
            <button
                type="button"
                className="shell-secondary"
                disabled={mode === "manual" && !manualAvailable}
                onClick={() => void apply()}
            >
                Apply and test
            </button>
            {!blocked && refusal && <p role="alert">{refusal}</p>}
        </fieldset>
    );
}
