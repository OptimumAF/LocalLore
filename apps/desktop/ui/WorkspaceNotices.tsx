import { useEffect, useRef, useSyncExternalStore } from "react";
import type { Controller } from "./controller";
import type { NativeCloseController } from "./native-close-controller";

export function LabAcknowledgement({
    controller: c,
}: {
    controller: Controller;
}) {
    const dialog = useRef<HTMLDialogElement>(null);
    useEffect(() => {
        dialog.current?.showModal();
        return () => dialog.current?.close();
    }, []);
    return (
        <dialog
            ref={dialog}
            className="spoiler-dialog"
            aria-labelledby="spoiler-title"
            onCancel={(event) => {
                event.preventDefault();
                c.acknowledgeLab(false);
            }}
        >
            <h2 id="spoiler-title">Open Story Lab?</h2>
            <p>
                Private character and omniscient inspection can reveal spoilers.
                This lens never grants characters knowledge or changes the
                player.
            </p>
            <button autoFocus onClick={() => c.acknowledgeLab(true)}>
                I understand; reveal spoilers
            </button>
            <button onClick={() => c.acknowledgeLab(false)}>
                Stay in Play
            </button>
        </dialog>
    );
}

export function NativeCloseNotice({
    controller,
}: {
    controller: NativeCloseController;
}) {
    const phase = useSyncExternalStore(
        controller.subscribe,
        controller.get,
        controller.get,
    );
    if (phase === "open") return null;
    return (
        <aside
            role="status"
            aria-live="assertive"
            className="comparison-unavailable"
            data-native-close={phase}
        >
            {phase === "close_failed" ? (
                <>
                    Worker cleanup is confirmed. LocalLore could not close its
                    window.{" "}
                    <button onClick={() => void controller.retry()}>
                        Retry close
                    </button>
                </>
            ) : phase === "cleanup_required" ? (
                <>
                    Worker cleanup is not confirmed. LocalLore is staying open
                    and new work is blocked.{" "}
                    <button onClick={() => void controller.retry()}>
                        Retry cleanup and close
                    </button>
                </>
            ) : phase === "closing" ? (
                "Stopping work and confirming local worker cleanup…"
            ) : (
                "Cleanup confirmed. Closing LocalLore…"
            )}
        </aside>
    );
}
