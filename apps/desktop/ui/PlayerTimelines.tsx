import { useSyncExternalStore } from "react";
import { sameScope } from "./model";
import { defaultTimelineName, scopeKey } from "./shell-catalog";
import type { TimelineController } from "./timeline-controller";
import type { TimelineBranch, TimelineContext } from "./timeline-model";

export function PlayerTimelines({
    timeline,
    context,
    names,
}: {
    timeline: TimelineController;
    context: TimelineContext | null;
    names: ReadonlyMap<string, string>;
}) {
    const state = useSyncExternalStore(
        timeline.subscribe,
        timeline.get,
        timeline.get,
    );
    if (!context?.persistent || !timeline.matchesContext(context))
        return <p role="status">Open a saved story to see its timelines.</p>;
    if (!state.shown)
        return (
            <button type="button" onClick={() => void timeline.show()}>
                Load timelines
            </button>
        );
    if (state.status === "unsupported")
        return <p role="status">Timelines are unavailable for this story.</p>;

    const catalog = state.catalog;
    const all = catalog?.branches ?? [];
    const rows = all
        .filter(({ retired }) => !retired)
        .sort(
            (left, right) =>
                Number(!!left.parent_branch) - Number(!!right.parent_branch),
        );
    const branches = new Map(all.map((row) => [row.scope.branch, row]));
    const name = (row: TimelineBranch) =>
        names.get(scopeKey(row.scope)) ??
        (row.parent_branch === null
            ? "Original timeline"
            : defaultTimelineName({ scope: row.scope, alternate: true }));

    return (
        <>
            {state.busy && (
                <p role="status">
                    {state.status === "resuming"
                        ? "Opening timeline…"
                        : "Loading timelines…"}
                </p>
            )}
            {state.error && (
                <div role="alert" className="shell-timeline-error">
                    <p>
                        {catalog
                            ? "Couldn’t open that timeline. Try resuming it again."
                            : "Couldn’t load the timelines."}
                    </p>
                    {!catalog && (
                        <button
                            type="button"
                            onClick={() => void timeline.refresh()}
                        >
                            Try again
                        </button>
                    )}
                </div>
            )}
            {rows.length ? (
                <ul
                    className="shell-timeline-list"
                    aria-label="Story timelines"
                >
                    {rows.map((row) => {
                        const current = sameScope(row.scope, context.scope);
                        const parent = row.parent_branch
                            ? branches.get(row.parent_branch)
                            : undefined;
                        const title = name(row);
                        return (
                            <li key={scopeKey(row.scope)}>
                                <div>
                                    <strong>{title}</strong>
                                    {parent ? (
                                        <small>
                                            Forked from {name(parent)} at
                                            progress {row.fork_revision}
                                        </small>
                                    ) : (
                                        names.has(scopeKey(row.scope)) && (
                                            <small>Original</small>
                                        )
                                    )}
                                </div>
                                {current ? (
                                    <span aria-current="true">Current</span>
                                ) : (
                                    <button
                                        type="button"
                                        disabled={state.busy}
                                        aria-label={`Resume ${title}`}
                                        onClick={() => {
                                            if (
                                                timeline.matchesContext(context)
                                            )
                                                void timeline.select(
                                                    row.scope.branch,
                                                );
                                        }}
                                    >
                                        Resume
                                    </button>
                                )}
                            </li>
                        );
                    })}
                </ul>
            ) : (
                !state.busy &&
                !state.error && (
                    <p role="status">
                        There are no saved timelines for this story.
                    </p>
                )
            )}
        </>
    );
}
