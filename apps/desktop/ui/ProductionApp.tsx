import {
    Component,
    useCallback,
    useSyncExternalStore,
    type ReactNode,
} from "react";
import type { WorkspaceProps } from "./App";
import { ProductionShell } from "./ProductionShell";
import { LabAcknowledgement, NativeCloseNotice } from "./WorkspaceNotices";
import { ComparisonRunCleanupView } from "./comparison-run-view";
import type { ComparisonRunController } from "./comparison-run-controller";

function PendingCleanup({
    controller,
}: {
    controller: ComparisonRunController;
}) {
    const subscribe = useCallback(
        (listener: () => void) => controller.subscribe(listener),
        [controller],
    );
    const get = useCallback(() => controller.get(), [controller]);
    const s = useSyncExternalStore(subscribe, get, get);
    if (s.mode !== "approved_native") return null;
    if (
        !s.cleanupPending &&
        !s.cleanupUncertain &&
        !s.cleanupError &&
        !s.cleanup?.cleanup_required &&
        !s.cleanup?.running &&
        !s.cleanup?.error &&
        !s.status?.cleanup_required &&
        !s.status?.cleanup_running
    )
        return null;
    return <ComparisonRunCleanupView controller={controller} />;
}

type ProductionProps = WorkspaceProps & { workspace: ReactNode };

class ScreenErrorBoundary extends Component<{ children: ReactNode }> {
    state = { failed: false };

    static getDerivedStateFromError() {
        return { failed: true };
    }

    render() {
        if (!this.state.failed) return this.props.children;
        return (
            <main className="shell-start-failure">
                <h1 role="alert">Couldn’t open this screen</h1>
                <button
                    type="button"
                    onClick={() => this.setState({ failed: false })}
                    autoFocus
                >
                    Reopen screen
                </button>
            </main>
        );
    }
}

export function ProductionApp(props: ProductionProps) {
    return (
        <ScreenErrorBoundary>
            <DesktopShell {...props} />
        </ScreenErrorBoundary>
    );
}

function DesktopShell({
    controller,
    timeline,
    fork,
    archive,
    nativeClose,
    nativeComparisonRun,
    workspace,
}: ProductionProps) {
    const s = useSyncExternalStore(controller.subscribe, controller.get);
    return (
        <ProductionShell
            controller={controller}
            timeline={timeline}
            fork={fork}
            archive={archive}
            nativeNotice={
                nativeClose && <NativeCloseNotice controller={nativeClose} />
            }
            labNotice={
                s.labPending && <LabAcknowledgement controller={controller} />
            }
            cleanup={
                nativeComparisonRun && (
                    <PendingCleanup controller={nativeComparisonRun} />
                )
            }
            workspace={workspace}
        />
    );
}
