import { sameScope } from "./model";
import type { Scope } from "./model";
import { timelineId, timelineNumber } from "./timeline-model";

export interface RetirementTarget {
    scope: Scope;
    expected_revision: number;
}

export interface RetirementPreview {
    token: string;
    target: RetirementTarget;
    retainedDescendants: Record<string, number>;
    retainedHeads: Record<string, number>;
    removedBranches: string[];
    removedCommitted: number;
    removedDrafts: number;
    warning: string;
}

function object(value: unknown): value is Record<string, unknown> {
    return !!value && typeof value === "object" && !Array.isArray(value);
}

function exact(
    value: unknown,
    keys: string[],
): value is Record<string, unknown> {
    return (
        object(value) &&
        Object.keys(value).length === keys.length &&
        keys.every((key) => Object.hasOwn(value, key))
    );
}

function countedBranches(value: unknown): value is Record<string, number> {
    return (
        object(value) &&
        Object.keys(value).length <= 256 &&
        Object.entries(value).every(
            ([branch, count]) => timelineId(branch) && timelineNumber(count),
        )
    );
}

export function decodeRetirementPreview(
    value: unknown,
    target: RetirementTarget,
    root: string,
): RetirementPreview {
    if (!exact(value, ["token", "preview"]) || !timelineId(value.token))
        throw Error("Wire");
    const p = value.preview;
    if (
        !exact(p, [
            "version",
            "scope",
            "title",
            "root_branch",
            "expected_revision",
            "retained_descendants",
            "retained_heads",
            "removed_branches",
            "removed_rows",
            "removed_committed_turns",
            "removed_noncommitted_turns",
            "privacy_warning",
        ]) ||
        p.version !== 2 ||
        !exact(p.scope, ["story", "branch"]) ||
        !timelineId(p.scope.story) ||
        !timelineId(p.scope.branch) ||
        !sameScope(
            { story: p.scope.story, branch: p.scope.branch },
            target.scope,
        ) ||
        typeof p.title !== "string" ||
        !p.title ||
        p.title.includes("\0") ||
        [...p.title].length > 256 ||
        p.root_branch !== root ||
        p.expected_revision !== target.expected_revision ||
        !countedBranches(p.retained_descendants) ||
        !countedBranches(p.retained_heads) ||
        !countedBranches(p.removed_rows) ||
        !Array.isArray(p.removed_branches) ||
        p.removed_branches.length > 256 ||
        !p.removed_branches.every(timelineId) ||
        new Set(p.removed_branches).size !== p.removed_branches.length ||
        !timelineNumber(p.removed_committed_turns) ||
        !timelineNumber(p.removed_noncommitted_turns) ||
        typeof p.privacy_warning !== "string" ||
        !p.privacy_warning ||
        p.privacy_warning.length > 1024 ||
        new TextEncoder().encode(JSON.stringify(p)).length > 60 * 1024
    )
        throw Error("Wire");
    return {
        token: value.token,
        target,
        retainedDescendants: p.retained_descendants,
        retainedHeads: p.retained_heads,
        removedBranches: p.removed_branches,
        removedCommitted: p.removed_committed_turns,
        removedDrafts: p.removed_noncommitted_turns,
        warning: p.privacy_warning,
    };
}
