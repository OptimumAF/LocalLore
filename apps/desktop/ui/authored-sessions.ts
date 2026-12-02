import {
    getPlayerPreference,
    personaKey,
    writePlayerPreference,
} from "./desktop-preferences";
import { creatorHost, type CreatorTitle } from "./creator-library";
import {
    closeCreator,
    resumeCreator,
    type CreatorSession,
} from "./creator-play";
import type { CreatorAlternateOpening } from "./creator-rules";
import { ForkController, type ForkRequest } from "./fork-controller";
import { writeTimelineName } from "./shell-catalog";
import { decodeBranchCatalog } from "./timeline-model";

type Invoke = (
    command: string,
    args?: Record<string, unknown>,
) => Promise<unknown>;

let nativeInvoke: Invoke | undefined;
let notifyForkFinished = () => {};
let gameplayBlocked = () => false;
let forkRunning = false;

export function bindCreatorSessionFork(
    invoke: Invoke,
    blocked: () => boolean,
    onFinished: () => void,
) {
    nativeInvoke = invoke;
    gameplayBlocked = blocked;
    notifyForkFinished = onFinished;
}

export function creatorSessionForkRunning() {
    return forkRunning;
}

export async function readCreatorSessions(title: CreatorTitle) {
    const catalog = decodeBranchCatalog(
        await creatorHost.call({ op: "branches", story: title.scope.story }),
        title.scope.story,
    );
    if (catalog.root_branch !== title.scope.branch) throw Error("Scope");
    return catalog.branches
        .filter((row) => !row.retired)
        .sort(
            (left, right) =>
                Number(left.parent_branch !== null) -
                    Number(right.parent_branch !== null) ||
                left.scope.branch.localeCompare(right.scope.branch),
        );
}

export function creatorSessionName(
    title: CreatorTitle,
    branch: string,
    subject?: string,
) {
    if (branch === title.scope.branch)
        return title.kind === "character"
            ? "Original conversation"
            : "Original playthrough";
    const opening = creatorSessionOpening(title, branch)?.title;
    const context = subject || opening || title.title;
    if (branch.startsWith("reply-")) return `Edited turn at ${context}`;
    if (branch.startsWith("continue-")) return `Continuation at ${context}`;
    return (
        opening ??
        (title.kind === "character" ? "New conversation" : "New playthrough")
    );
}

export function creatorOpenings(
    title: CreatorTitle,
): readonly CreatorAlternateOpening[] {
    return title.creator_rules?.alternate_openings ?? [];
}

export function creatorSessionOpening(title: CreatorTitle, branch: string) {
    const id =
        /^(?:session|reply|continue)-o-([A-Za-z0-9_-]{1,32})-[a-f0-9]{20}$/.exec(
            branch,
        )?.[1];
    return id
        ? creatorOpenings(title).find((opening) => opening.id === id)
        : undefined;
}

export type CreatorForkPoint =
    | {
          session?: CreatorSession;
          boundary: 0;
          kind: "session";
          opening?: string;
      }
    | {
          session: CreatorSession;
          boundary: number;
          kind: "reply" | "continue";
          subject?: string;
          audience?: { speaker: string; listeners: string[] };
      };

function sessionBranch(title: CreatorTitle, point?: CreatorForkPoint) {
    const kind = point?.kind ?? "session";
    const id =
        point?.kind === "session"
            ? point.opening
            : point &&
              creatorSessionOpening(title, point.session.scope.branch)?.id;
    if (!id) return `${kind}-${crypto.randomUUID()}`;
    if (!creatorOpenings(title).some((opening) => opening.id === id))
        throw Error("Stale");
    // The fork's native identity preserves the immutable opening selection.
    // A compact random suffix keeps even a 32-character opening ID within 64 bytes.
    return `${kind}-o-${id}-${crypto.randomUUID().replaceAll("-", "").slice(0, 20)}`;
}

export async function forkCreatorSession(
    title: CreatorTitle,
    point?: CreatorForkPoint,
) {
    const invoke = nativeInvoke;
    if (!invoke) throw Error("Unsupported");
    if (forkRunning || gameplayBlocked()) throw Error("Busy");
    forkRunning = true;
    let opened: CreatorSession | undefined;
    let request: ForkRequest | undefined;
    async function finish(scope: CreatorSession["scope"]) {
        if (point && point.kind !== "session") {
            const profile = getPlayerPreference(
                personaKey(point.session.scope),
            );
            if (profile !== undefined)
                await writePlayerPreference(personaKey(scope), profile).catch(
                    () => {},
                );
        }
        if (point && point.kind !== "session" && point.subject) {
            const name = creatorSessionName(title, scope.branch, point.subject);
            await writeTimelineName(scope, name).catch(() => {});
        }
        return scope.branch;
    }
    const controller = new ForkController(
        invoke,
        async () => {},
        (prepared) => {
            // Keep the exact identity through acknowledgement and lookup. The
            // native session catalog retains any accepted child across relaunch.
            request = prepared;
        },
    );
    try {
        const session = point?.session ?? (opened = await resumeCreator(title));
        if (session.scope.story !== title.scope.story) throw Error("Scope");
        const context = {
            session: session.session,
            scope: session.scope,
            revision: session.revision,
            view: "play" as const,
            observer: "player",
            persistent: true,
        };
        controller.contextChanged(context);
        await controller.refreshBoundaries(context);
        const { boundaryCatalog, boundaryError } = controller.get();
        if (!boundaryCatalog) throw Error(boundaryError ?? "Wire");
        if (gameplayBlocked()) throw Error("Busy");
        controller.prepareFromCatalog(
            point?.boundary ?? 0,
            sessionBranch(title, point),
            context,
            boundaryCatalog,
        );
        if (!request) throw Error("Stale");
        controller.setConsent(true);
        await controller.confirmExact(request, context);
        const result = controller.get();
        if (result.result) return await finish(result.result.scope);
        const failure = result.error ?? "Wire";
        if (
            [
                "Transport",
                "Wire",
                "Internal",
                "UnknownArchiveOperation",
                "ArchiveInternal",
            ].includes(failure)
        ) {
            // A lost acknowledgement can be recovered by a read of the exact
            // native child identity. A missing child never triggers a retry.
            await controller.lookup();
            const recovered = controller.get().result;
            if (recovered) return await finish(recovered.scope);
        }
        throw Error(failure);
    } finally {
        controller.dispose();
        try {
            if (opened) await closeCreator(opened).catch(() => {});
        } finally {
            forkRunning = false;
            notifyForkFinished();
        }
    }
}

export function creatorSessionError(error: unknown) {
    const message = error instanceof Error ? error.message : "";
    switch (message) {
        case "Stale":
            return "This session changed. Reopen it and choose the exchange again.";
        case "ArchiveBusy":
        case "Busy":
            return "Another story or save operation is in progress. Try again after it finishes.";
        case "SessionLimit":
            return "Close another open story in Settings and try again.";
        case "TooLarge":
        case "Rule":
            return "The story store could not create a session at this point.";
        default:
            return "Couldn't confirm the new session. Check the saved sessions before trying again.";
    }
}
