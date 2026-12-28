// Actual archive controller/React render with controlled native doubles, not native execution.
import assert from "node:assert/strict";
import { build } from "esbuild";
import { mkdir, writeFile } from "node:fs/promises";
import { fileURLToPath, pathToFileURL } from "node:url";
import path from "node:path";
import { randomUUID } from "node:crypto";
const root = fileURLToPath(new URL(".", import.meta.url)),
    output =
        process.env.LOCALLORE_CHECK_OUTPUT_DIR ??
        path.join(root, "artifacts/checks");
await mkdir(output, { recursive: true });
const file = path.join(output, `archive-${randomUUID()}.cjs`),
    result = await build({
        stdin: {
            contents:
                'export {ArchiveController} from "./ui/archive-controller";export {ArchivePanel} from "./ui/ArchivePanel";export {Controller} from "./ui/controller";export {decodePreview,decodeStatus,decodeArchiveCompletion} from "./ui/archive-model";export {BrokerRetention} from "./ui/broker-retention";export {initializePlayerPreferences,getPlayerPreferenceGeneration,getPlayerPreference,getPlayerPreferenceEdit,writePlayerPreference} from "./ui/desktop-preferences";export {createElement} from "react";export {renderToStaticMarkup} from "react-dom/server";',
            resolveDir: root,
            loader: "tsx",
        },
        bundle: true,
        platform: "node",
        format: "cjs",
        write: false,
    });
await writeFile(file, result.outputFiles[0].contents);
const {
    ArchiveController,
    ArchivePanel,
    Controller,
    decodePreview,
    decodeStatus,
    decodeArchiveCompletion,
    BrokerRetention,
    initializePlayerPreferences,
    getPlayerPreferenceGeneration,
    getPlayerPreference,
    getPlayerPreferenceEdit,
    writePlayerPreference,
    createElement,
    renderToStaticMarkup,
} = (await import(pathToFileURL(file).href)).default;
const token = "11111111-1111-1111-1111-111111111111",
    scope = { story: "synthetic", branch: "main" };
const preview = {
    version: 1,
    token,
    kind: "import",
    warning: "Full private",
    preview: {
        version: 1,
        story_id: "synthetic",
        title: "<img onerror=alert(1)>",
        root_branch: "main",
        branch_heads: { main: 1 },
        committed_turns: 1,
        bytes: 1024,
        payload_sha256: "a".repeat(64),
        privacy_warning: "Full private",
        noncommitted_workflow_transferred: false,
    },
};
const retirement = structuredClone(preview);
retirement.preview.version = 2;
retirement.preview.branch_heads = { main: 1, parent: 1, child: 1 };
retirement.preview.retired_branch_ids = ["collected", "parent"];
assert.equal(decodePreview(retirement).preview.version, 2);
for (const mutate of [
    (v) => {
        v.preview.version = 4;
    },
    (v) => {
        v.preview.version = 1;
    },
    (v) => {
        v.preview.retired_branch_ids = [];
    },
    (v) => {
        v.preview.retired_branch_ids = ["parent", "parent"];
    },
    (v) => {
        v.preview.retired_branch_ids = ["parent", "collected"];
    },
    (v) => {
        v.preview.retired_branch_ids = ["main"];
    },
    (v) => {
        v.preview.retired_branch_ids = ["bad/id"];
    },
    (v) => {
        v.preview.retired_branch_ids = Array.from(
            { length: 257 },
            (_, i) => `retired-${String(i).padStart(3, "0")}`,
        );
    },
    (v) => {
        v.preview.retired_branch_ids = Array.from(
            { length: 255 },
            (_, i) => `retired-${String(i).padStart(3, "0")}`,
        );
    },
]) {
    const bad = structuredClone(retirement);
    mutate(bad);
    assert.throws(() => decodePreview(bad), /Wire/);
}
let release;
const calls = [];
const invoke = async (name, args) => {
    calls.push({ name, args });
    if (name === "archive_import_preview")
        return new Promise((r) => (release = r));
    return { version: 1, discarded: true };
};
const c = new ArchiveController(invoke, async () => {});
c.contextChanged("A|lab|omniscient", true);
c.show();
const pending = c.previewImport();
c.contextChanged("B|play|player", false);
release({
    version: 1,
    operation_id: 1,
    running: false,
    phase: "completed",
    error: null,
    result: preview,
});
await pending;
assert.equal(c.get().preview, null);
assert.equal(c.get().shown, false);
assert(
    calls.some((x) => x.name === "archive_discard" && x.args.token === token),
    "late private preview capability revoked",
);
decodePreview(preview);
assert.throws(() =>
    decodePreview({
        ...preview,
        preview: {
            ...preview.preview,
            noncommitted_workflow_transferred: true,
        },
    }),
);
assert.throws(() =>
    decodeStatus({
        version: 1,
        operation_id: 0,
        running: false,
        phase: "completed",
        error: null,
        result: null,
    }),
);
const ui = new ArchiveController(
    async () => ({
        version: 1,
        operation_id: 2,
        running: false,
        phase: "completed",
        error: null,
        result: preview,
    }),
    async () => {},
);
ui.contextChanged("A|lab|omniscient", true);
ui.show();
await ui.previewImport();
const html = renderToStaticMarkup(
    createElement(ArchivePanel, {
        archive: ui,
        controller: {
            get: () => ({ play: { revision: 1 } }),
            selected: () => ({ id: "session", scope }),
            resume: async () => {},
        },
        context: "A|lab|omniscient",
        allowed: true,
    }),
);
assert(html.includes("&lt;img"));
assert(!html.includes("<img"));
assert(html.includes("Confirm staged import"));
assert(html.includes("Existing story identity always conflicts"));
assert(html.includes("Hidden") || html.includes("hidden facts"));
const retiredUi = new ArchiveController(
    async () => ({
        version: 1,
        operation_id: 88,
        running: false,
        phase: "completed",
        error: null,
        result: retirement,
    }),
    async () => {},
);
retiredUi.contextChanged("A|lab|omniscient", true);
retiredUi.show();
await retiredUi.previewImport();
const retiredHtml = renderToStaticMarkup(
    createElement(ArchivePanel, {
        archive: retiredUi,
        controller: {
            get: () => ({ play: { revision: 1 } }),
            selected: () => ({ id: "session", scope }),
        },
        context: "A|lab|omniscient",
        allowed: true,
    }),
);
assert(retiredHtml.includes("Retired ancestry only"));
assert(retiredHtml.includes("Reserved retired identities"));
assert(retiredHtml.includes("collected, parent"));
assert(retiredHtml.includes("Playable"));
const n = calls.length;
await c.confirm();
assert.equal(calls.length, n, "Play cannot confirm");
const complete = (operation_id, result) => ({
    version: 1,
    operation_id,
    running: false,
    phase: "completed",
    error: null,
    result,
});
const running = {
    version: 1,
    operation_id: 3,
    running: true,
    phase: "validating",
    error: null,
    result: null,
};
assert.throws(() => decodeStatus({ ...running, extra: "synthetic" }), /Wire/);
for (const result of [
    { version: 1, status: "cancelled" },
    {
        version: 1,
        status: "failed",
        error: "ArchiveIo",
        cleanup_complete: false,
    },
    {
        version: 1,
        status: "failed",
        error: "Integrity",
        staging_cleanup_complete: true,
    },
]) {
    const status = decodeStatus(complete(7, result));
    assert.deepEqual(status.result, result);
    if (result.status === "failed") {
        const exportFailure = Object.hasOwn(result, "cleanup_complete");
        const owner = exportFailure ? "archive_export" : "archive_import";
        const other = exportFailure ? "archive_import" : "archive_export";
        assert.equal(decodeArchiveCompletion(status, owner), result);
        assert.throws(() => decodeArchiveCompletion(status, other), /Wire/);
        assert.throws(
            () => decodeArchiveCompletion(status, `${owner}_preview`),
            /Wire/,
        );
    }
    for (const extra of [
        { root: { story: "foreign", branch: "main" } },
        { location: "synthetic.locallore-story.json" },
    ]) {
        assert.throws(
            () => decodeStatus(complete(7, { ...result, ...extra })),
            /Wire/,
        );
    }
}

const offers = [];
const retiredDuringDispatch = new ArchiveController(
    async (name) => {
        offers.push(name);
        return complete(7, preview);
    },
    async () => {},
);
retiredDuringDispatch.contextChanged("A|lab|omniscient", true);
retiredDuringDispatch.show();
const releaseDispatchListener = retiredDuringDispatch.subscribe(() => {
    const { shown, busy } = retiredDuringDispatch.get();
    if (shown && busy)
        retiredDuringDispatch.contextChanged("B|play|player", false);
});
await retiredDuringDispatch.previewImport();
releaseDispatchListener();
assert.deepEqual(offers, [], "retiring during dispatch must prevent the offer");
assert.equal(retiredDuringDispatch.get().shown, false);

const exportPreview = {
    ...preview,
    kind: "export",
    preview: { ...preview.preview, branch_heads: { main: 1, child: 2 } },
};
for (const [reply, valid] of [
    [exportPreview, true],
    [
        {
            ...exportPreview,
            preview: { ...exportPreview.preview, story_id: "foreign" },
        },
        false,
    ],
    [
        {
            ...exportPreview,
            preview: { ...exportPreview.preview, branch_heads: { main: 1 } },
        },
        false,
    ],
    [
        {
            ...exportPreview,
            preview: {
                ...exportPreview.preview,
                branch_heads: { main: 1, child: 3 },
            },
        },
        false,
    ],
]) {
    const offeredScope = { story: "synthetic", branch: "child" };
    const exposed = [];
    const commands = [];
    const exporting = new ArchiveController(
        async (name, args) => {
            commands.push(name);
            assert.deepEqual(args.scope, {
                story: "synthetic",
                branch: "child",
            });
            return complete(8, reply);
        },
        async () => {},
    );
    exporting.contextChanged("A|lab|omniscient", true);
    exporting.subscribe(() => {
        offeredScope.branch = "later-selection";
        const value = exporting.get();
        if (value.status?.result) {
            exposed.push(value.status.result);
            assert.equal(
                value.preview?.token,
                token,
                "validated terminal status and preview publish together",
            );
        }
    });
    await exporting.previewExport("session", offeredScope, 2);
    assert.deepEqual(commands, ["archive_export_preview"]);
    assert.equal(exposed.length > 0, valid);
    assert.equal(exporting.get().preview?.token, valid ? token : undefined);
    assert.equal(exporting.get().error, valid ? null : "Wire");

    const retained = new BrokerRetention(() => false);
    await retained.start(
        {
            surface: "archive",
            action: "archive_export_preview",
            session: "session",
            story: "synthetic",
            branch: "child",
            head: 2,
        },
        async () => complete(8, reply),
    );
    assert.equal(retained.get().unknown, !valid);
    assert.equal(retained.get().terminal, valid);
    assert.equal(retained.get().consumed, valid);
    if (valid) {
        const verified = retained.get();
        retained.observe({ ...running, operation_id: 8 });
        assert.equal(
            retained.get(),
            verified,
            "late cancel snapshot cannot reopen a verified terminal archive",
        );
        await retained.start(
            { surface: "archive", action: "archive_import_preview" },
            async () => complete(9, preview),
        );
        assert.equal(retained.get().operation, 9);
    }
}

let statusRelease,
    first = true;
const cancelRejectors = [];
const heldCalls = [];
const held = new ArchiveController(
    async (name, args) => {
        heldCalls.push({ name, args });
        if (name === "archive_import_preview") {
            if (first) {
                first = false;
                return running;
            }
            return complete(4, {
                ...preview,
                token: "22222222-2222-2222-2222-222222222222",
            });
        }
        if (name === "archive_status")
            return new Promise((r) => (statusRelease = r));
        if (name === "archive_cancel" && args.operationId === 3)
            return new Promise((_, reject) => cancelRejectors.push(reject));
        return { version: 1, discarded: true };
    },
    async () => {},
);
held.contextChanged("A|lab|omniscient", true);
const reading = held.previewImport();
while (!statusRelease) await new Promise((r) => setTimeout(r, 1));
const cancellation = held.cancel();
held.contextChanged("A|play|player", false);
held.contextChanged("B|lab|omniscient", true);
await held.previewImport();
statusRelease(complete(3, preview));
for (const reject of cancelRejectors) reject(Error("Closed"));
await reading;
await cancellation;
assert.equal(held.get().preview.token, "22222222-2222-2222-2222-222222222222");
assert.equal(held.get().error, null);
assert(
    heldCalls
        .filter((x) => x.name === "archive_cancel")
        .every((x) => x.args.operationId === 3),
);
assert(
    heldCalls.some(
        (x) => x.name === "archive_discard" && x.args.token === token,
    ),
    "a late result for the polled operation still revokes its own token",
);

function deferred() {
    let resolve, reject;
    const promise = new Promise((ok, fail) => {
        resolve = ok;
        reject = fail;
    });
    return { promise, resolve, reject };
}

const newerPreview = {
    ...preview,
    token: "33333333-3333-3333-3333-333333333333",
};
const wrongPollStarted = deferred(),
    wrongPollReply = deferred(),
    wrongPollDiscards = [];
let wrongPollOffers = 0;
const wrongPoll = new ArchiveController(
    async (name, args) => {
        if (name === "archive_import_preview")
            return ++wrongPollOffers === 1
                ? running
                : complete(9, newerPreview);
        if (name === "archive_status") {
            wrongPollStarted.resolve();
            return wrongPollReply.promise;
        }
        if (name === "archive_discard") wrongPollDiscards.push(args.token);
        return running;
    },
    async () => {},
);
wrongPoll.contextChanged("A|lab|omniscient", true);
const retiredPoll = wrongPoll.previewImport();
await wrongPollStarted.promise;
wrongPoll.contextChanged("B|lab|omniscient", true);
await wrongPoll.previewImport();
wrongPollReply.resolve(complete(9, newerPreview));
await retiredPoll;
assert.deepEqual(
    wrongPollDiscards,
    [],
    "wrong-operation poll cannot revoke a newer preview",
);
assert.equal(wrongPoll.get().preview.token, newerPreview.token);

const activePollStarted = deferred(),
    activePollReply = deferred(),
    lateCancel = deferred();
let archiveOffers = 0,
    cancellations = 0;
const cancelling = new ArchiveController(
    async (name) => {
        if (name === "archive_import_preview") {
            archiveOffers++;
            return running;
        }
        if (name === "archive_status") {
            activePollStarted.resolve();
            return activePollReply.promise;
        }
        if (name === "archive_cancel") {
            if (++cancellations === 1) throw Error("Closed");
            if (cancellations === 2) return { ...running, operation_id: 99 };
            if (cancellations === 3) return running;
            return lateCancel.promise;
        }
        throw Error("unexpected command");
    },
    async () => {},
);
cancelling.contextChanged("A|lab|omniscient", true);
const activeAction = cancelling.previewImport();
await activePollStarted.promise;
await cancelling.cancel();
assert.equal(cancelling.get().error, "Closed");
assert.equal(cancelling.get().busy, true);
await cancelling.cancel();
assert.equal(cancelling.get().error, "Wire");
assert.equal(cancelling.get().busy, true);
await cancelling.previewImport();
assert.equal(
    archiveOffers,
    1,
    "cancel failure cannot release the active offer",
);
await cancelling.cancel();
assert.match(cancelling.get().notice, /^Cancellation requested/);
assert.equal(cancelling.get().busy, true);
const pendingCancel = cancelling.cancel();
activePollReply.resolve(complete(3, preview));
await activeAction;
assert.equal(cancelling.get().preview.token, token);
assert.equal(cancelling.get().error, null);
const settledArchive = cancelling.get();
lateCancel.reject(Error("Closed"));
await pendingCancel;
assert.equal(
    cancelling.get(),
    settledArchive,
    "late cancel failure leaves completion intact",
);

let refreshed = 0;
const bad = new ArchiveController(
    async (name) =>
        name === "archive_import_preview"
            ? complete(5, preview)
            : complete(6, {
                  version: 1,
                  status: "imported",
                  root: { story: "foreign", branch: "main" },
                  branches: 1,
                  committed_turns: 1,
                  staging_cleanup_complete: true,
                  pending_workflow_resumed: false,
                  model_loaded: false,
              }),
    async () => {
        refreshed++;
    },
);
bad.contextChanged("A|lab|omniscient", true);
await bad.previewImport();
await bad.confirm();
assert.equal(
    bad.get().preview.token,
    token,
    "unchecked consent never invokes import",
);
bad.consent(true);
await bad.confirm();
assert.equal(bad.get().error, "Wire");
assert.equal(
    refreshed,
    0,
    "wrong imported identity never refreshes as success",
);

const playerCalls = [];
const playerArchive = new ArchiveController(
    async (command, args) => {
        playerCalls.push({ command, args });
        if (command === "archive_import_preview") return complete(7, preview);
        assert.equal(command, "archive_import");
        return complete(8, {
            version: 1,
            status: "imported",
            root: scope,
            branches: 1,
            committed_turns: 1,
            staging_cleanup_complete: true,
            pending_workflow_resumed: false,
            model_loaded: false,
        });
    },
    async () => {
        refreshed++;
    },
);
const playerContext = "A|play|player";
playerArchive.contextChanged(playerContext, true, false);
playerArchive.show();
await playerArchive.previewExport("session", scope, 1);
assert.deepEqual(playerCalls, []);
await playerArchive.previewImport();
const playerHtml = renderToStaticMarkup(
    createElement(ArchivePanel, {
        archive: playerArchive,
        controller: {
            get: () => ({ play: { revision: 1 } }),
            selected: () => ({ id: "session", scope }),
        },
        context: playerContext,
        allowed: true,
        onOpenImportedStory: () => {},
    }),
);
assert.match(playerHtml, /&lt;img/);
assert.match(playerHtml, /disabled="">Import story<\/button>/);
assert.match(
    playerHtml,
    /I reviewed this archive and want to import the full private story/,
);
assert.doesNotMatch(playerHtml, /Payload SHA256|Preview private export|Selected restore file SHA-256|Original saved identity/);
await playerArchive.confirm();
assert.equal(playerCalls.length, 1);
playerArchive.consent(true);
await playerArchive.confirm();
assert.deepEqual(playerCalls[1], {
    command: "archive_import",
    args: { token, consent: true },
});
assert.equal(playerArchive.get().result.status, "imported");
// Startup may still be using the read-only legacy fallback. A native
// acknowledgement by itself cannot establish that dialogue is readable.
assert.equal(refreshed, 0);
assert.equal(playerArchive.needsReopen(scope.story), true);
assert.match(playerArchive.get().notice, /Adventure imported.*Restart LocalLore/);

// A removed parent can still carry history. A collected identity alone cannot.
for (const kind of ["import", "export"]) {
    for (const retained of [true, false]) {
        const transfer = structuredClone(retirement);
        transfer.kind = kind;
        if (!retained) delete transfer.preview.branch_heads.parent;
        const broker = new ArchiveController(
            async () => complete(45, transfer),
            async () => {},
        );
        broker.contextChanged(playerContext, true);
        broker.show();
        if (kind === "export") await broker.previewExport("session", scope, 1);
        else await broker.previewImport();
        const review = renderToStaticMarkup(createElement(ArchivePanel, {
            archive: broker,
            controller: { get: () => ({}), selected: () => null },
            context: playerContext,
            allowed: true,
            ...(kind === "export"
                ? { exportStory: { title: "Private save", preparing: false, capture: async () => {} } }
                : { onOpenImportedStory: () => {} }),
        }));
        assert.equal(review.includes("shared history from removed timelines"), retained);
        assert.match(review, /Playable timelines<\/dt><dd>2<\/dd>/);
        assert.doesNotMatch(review, /collected|parent|Retired ancestry only/);
        assert.equal(broker.get().consent, false);
    }
}

const exactFile = "b".repeat(64);
const restorePreview = {
    ...preview,
    preview: { ...preview.preview, title: "Lantern Quay backup" },
    restore_file_sha256: exactFile,
};
const oldKey = "locallore.reader-notes.v1.story:synthetic";
const draftKey = 'locallore.reader.draft.v1:["synthetic","main","player"]';
const voiceKey = 'locallore.reader.response.v1.["authored-model-v2","synthetic","main","player","turn",0,1]';
const oldScopedKeys = [
    'locallore.timeline-name.v1:["synthetic","main"]',
    "locallore.reader.persona.v1:synthetic",
    'locallore.reader.persona.v1:["synthetic","main"]',
    'locallore.reader.bookmark.v1:["synthetic","main","player"]',
    'locallore.reader.response.v1.["reply-length","synthetic","main"]',
    'locallore.reader.response.v1.["synthetic","main","player","speaker","turn",0,1]',
    'locallore.reader.response.v1.["authored-interpretation-v1","synthetic","main","player","turn",0,1]',
    "locallore.imported-episode.v1:synthetic",
];
const unrelatedKeys = [
    "locallore.reader.persona.v1:synthetic-neighbor",
    "locallore.reader-notes.v1.story:synthetic-neighbor",
    'locallore.reader.draft.v1:["neighbor","synthetic","player"]',
    "locallore.reader-notes.v1.title:synthetic",
];
const recentKey = "locallore.recent-sessions.v1";
const previewsKey = "locallore.session-previews.v1";
const restoredRecent = 'native:["synthetic","main"]';
const attemptedRecent = 'native:["synthetic","old"]';
const unrelatedRecent = 'native:["neighbor","new"]';
const stalePreview = ['["synthetic","old"]', { revision: 2, place: "Stale", exchange: "Stale draft" }];
const restoredPreview = ['["synthetic","main"]', { revision: 1, place: "Restored", exchange: "Accepted" }];
const neighborPreview = ['["neighbor","main"]', { revision: 4, place: "Neighbor", exchange: "Accepted" }];
let releaseOldDraft;
const oldDraftGate = new Promise((resolve) => { releaseOldDraft = resolve; });
let generation = 3;
let values = { [oldKey]: "stale local value" };
const restoreCalls = [];
let restoreRefreshed = 0;
const restoreInvoke = async (command, args) => {
    restoreCalls.push({ command, args });
    if (command === "player_preferences") {
        if (args.changes) {
            if (args.generation === 3) {
                if (Object.hasOwn(args.changes, draftKey)) {
                    await oldDraftGate;
                    assert.equal(generation, 4);
                    throw Error("StaleWriteGeneration");
                }
                throw Error("WriteFailed");
            }
            assert.equal(args.generation, 4);
            Object.assign(values, args.changes);
            return values;
        }
        assert.equal(args.seed, null);
        return { generation, values };
    }
    if (command === "archive_import_preview") {
        assert.deepEqual(args, { restoreRemoved: true });
        return {
            version: 1,
            operation_id: 9,
            running: false,
            phase: "completed",
            error: null,
            result: restorePreview,
        };
    }
    if (command === "archive_import") {
        assert.deepEqual(args, {
            token,
            consent: true,
            restoreFileSha256: exactFile,
        });
        generation = 4;
        values = {
            [voiceKey]: "Authoritative restored reply",
            [recentKey]: JSON.stringify([restoredRecent, 'native:["neighbor","old"]']),
            [previewsKey]: JSON.stringify([restoredPreview, neighborPreview]),
        };
        releaseOldDraft();
        return {
            version: 1,
            operation_id: 10,
            running: false,
            phase: "completed",
            error: null,
            result: {
                version: 1,
                status: "restored",
                root: scope,
                branches: 1,
                committed_turns: 1,
                restore_file_sha256: exactFile,
            },
        };
    }
    throw Error(command);
};
await initializePlayerPreferences(restoreInvoke);
assert.equal(getPlayerPreferenceGeneration(), 3);
assert.equal(getPlayerPreference(oldKey), "stale local value");
for (const key of [oldKey, voiceKey, ...oldScopedKeys, ...unrelatedKeys]) {
    await assert.rejects(writePlayerPreference(key, "Failed edit"), /WriteFailed/);
    assert.deepEqual(getPlayerPreferenceEdit(key), { value: "Failed edit", status: "error" });
}
await assert.rejects(writePlayerPreference(recentKey, JSON.stringify([attemptedRecent, unrelatedRecent])), /WriteFailed/);
await assert.rejects(writePlayerPreference(previewsKey, JSON.stringify([stalePreview, neighborPreview])), /WriteFailed/);
const oldDraft = assert.rejects(writePlayerPreference(draftKey, "Old delayed draft"), /StaleWriteGeneration/);
const restoreArchive = new ArchiveController(restoreInvoke, async () => {
    restoreRefreshed++;
});
restoreArchive.contextChanged("restore|library", true, false);
restoreArchive.show();
await restoreArchive.previewImport(true);
const restoreHtml = renderToStaticMarkup(
    createElement(ArchivePanel, {
        archive: restoreArchive,
        controller: { get: () => ({}), selected: () => null },
        context: "restore|library",
        allowed: true,
        onOpenImportedStory: () => {},
    }),
);
assert.match(restoreHtml, /disabled="">Restore original adventure<\/button>/);
assert.match(restoreHtml, /Review original adventure restore: Lantern Quay backup/);
assert.match(restoreHtml, /Original saved identity<\/dt><dd><code>synthetic<\/code>/);
assert.match(restoreHtml, /Original root branch<\/dt><dd>main<\/dd>/);
assert.match(restoreHtml, /Root revision<\/dt><dd>1<\/dd>/);
assert.match(restoreHtml, new RegExp(`Selected restore file SHA-256<\\/dt><dd><code[^>]*>${exactFile}`));
assert.doesNotMatch(restoreHtml, /Import adds a story only/);
const labRestoreHtml = renderToStaticMarkup(createElement(ArchivePanel, {
    archive: restoreArchive,
    controller: { get: () => ({}), selected: () => null },
    context: "restore|library",
    allowed: true,
}));
assert.match(labRestoreHtml, /Payload SHA256/);
assert.match(labRestoreHtml, new RegExp(`Selected restore file SHA-256<\\/dt><dd><code[^>]*>${exactFile}`));
assert.doesNotMatch(labRestoreHtml, /Existing story identity always conflicts/);
await restoreArchive.confirm();
assert.equal(
    restoreCalls.filter((x) => x.command === "archive_import").length,
    0,
);
restoreArchive.consent(true);
await restoreArchive.confirm();
await oldDraft;
assert.equal(restoreArchive.get().result.status, "restored");
assert.equal(restoreArchive.needsReopen(scope.story), false);
assert.equal(restoreRefreshed, 1);
assert.equal(getPlayerPreferenceGeneration(), 4);
assert.equal(getPlayerPreference(oldKey), undefined);
for (const key of [oldKey, draftKey, ...oldScopedKeys]) {
    assert.deepEqual(getPlayerPreferenceEdit(key), { value: null, status: "saved" });
}
assert.deepEqual(getPlayerPreferenceEdit(voiceKey), { value: "Authoritative restored reply", status: "saved" });
for (const key of unrelatedKeys) {
    assert.deepEqual(getPlayerPreferenceEdit(key), { value: "Failed edit", status: "error" });
}
assert.deepEqual(getPlayerPreferenceEdit(recentKey), {
    value: JSON.stringify([restoredRecent, unrelatedRecent]), status: "error",
});
assert.deepEqual(getPlayerPreferenceEdit(previewsKey), {
    value: JSON.stringify([restoredPreview, neighborPreview]), status: "saved",
});
assert.equal(restoreCalls.filter(({ command, args }) => command === "player_preferences" && args.changes && args.generation === 4).length, 0);
await writePlayerPreference(draftKey, "New first line.\nNew second line.");
assert.equal(values[draftKey], "New first line.\nNew second line.");
await writePlayerPreference(unrelatedKeys[0], getPlayerPreferenceEdit(unrelatedKeys[0]).value);
assert.deepEqual(getPlayerPreferenceEdit(unrelatedKeys[0]), { value: "Failed edit", status: "saved" });
await writePlayerPreference(recentKey, getPlayerPreferenceEdit(recentKey).value);
assert.deepEqual(JSON.parse(values[recentKey]), [restoredRecent, unrelatedRecent]);
assert.doesNotMatch(values[recentKey], /"old"/);

// White-box scheduling check on the actual Controller, without native IPC.
// A queued pointer remembers the generation at scheduling, not when it runs.
let pointerGeneration = 3;
let releasePointer;
const pointerCalls = [];
const pointerController = new Controller({}, undefined, "restore-pointer-test", undefined, false, {
    read: async () => null,
    generation: () => pointerGeneration,
    write: async (session, generation) => {
        pointerCalls.push({ session, generation });
        if (generation !== pointerGeneration) throw Error("StaleWriteGeneration");
    },
});
const pointerSession = { id: "pointer-session", scope, revision: 1 };
pointerController.state = { ...pointerController.get(), workspace: { stories: [] }, selectedId: pointerSession.id };
pointerController.preferenceWrite = new Promise((resolve) => { releasePointer = resolve; });
const delayedPointer = pointerController.rememberSelectedStory(pointerSession, 0, 1);
pointerGeneration = 4;
releasePointer();
await delayedPointer;
assert.deepEqual(pointerCalls, [{ session: pointerSession, generation: 3 }]);
assert.equal(pointerController.persistedScope, null);
await pointerController.rememberSelectedStory(pointerSession, 0, 1);
assert.deepEqual(pointerCalls.map(({ generation }) => generation), [3, 4]);
assert.deepEqual(pointerController.persistedScope, scope);

const variantCalls = [];
const variantArchive = new ArchiveController(async (command, args) => {
    variantCalls.push({ command, args });
    if (command === "archive_discard") return true;
    const result = command === "archive_export_preview"
        ? { ...preview, kind: "export" }
        : restorePreview;
    return { version: 1, operation_id: 12, running: false, phase: "completed", error: null, result };
}, async () => {});
variantArchive.contextChanged("archive-variants", true, true);
variantArchive.show();
await variantArchive.previewExport("session", scope, 1, "newer-edition-story");
assert.deepEqual(variantCalls[0], {
    command: "archive_export_preview",
    args: { session: "session", scope, expectedRevision: 1, editionStory: "newer-edition-story" },
});
const editionHtml = renderToStaticMarkup(createElement(ArchivePanel, {
    archive: variantArchive,
    controller: { get: () => ({}), selected: () => null },
    context: "archive-variants",
    allowed: true,
    exportStory: { title: "Garden", editionCopyLabel: "Garden · Edition 2", capture: async () => {}, preparing: false },
}));
assert.match(editionHtml, /Edition in this private archive: Garden · Edition 2/);
assert.match(editionHtml, /export all timelines with Garden · Edition 2/);
assert.doesNotMatch(editionHtml, /Selected restore file SHA-256|Restore original adventure/);
variantArchive.discardPreview();
assert.deepEqual(variantCalls[1], { command: "archive_discard", args: { token } });
await variantArchive.previewImport(true);
assert.deepEqual(variantCalls[2], { command: "archive_import_preview", args: { restoreRemoved: true } });
assert.equal(variantArchive.get().preview.restore_file_sha256, exactFile);

const incorrect = decodeStatus({
    version: 1,
    operation_id: 11,
    running: false,
    phase: "completed",
    error: null,
    result: {
        version: 1,
        status: "restored",
        root: scope,
        branches: 1,
        committed_turns: 1,
        restore_file_sha256: "c".repeat(64),
    },
});
assert.throws(
    () =>
        decodeArchiveCompletion(incorrect, "archive_import", {
            token,
            kind: "import",
            story: scope.story,
            branch: scope.branch,
            payload_sha256: preview.preview.payload_sha256,
            restore_file_sha256: exactFile,
        }),
    /Wire/,
);

// Closing Save archives must not discard the only receipt that advances
// the profile's write generation. Cancellation can lose to a native commit.
const commit = deferred();
let profileGeneration = 8;
let restoreReloads = 0;
const delayedRestore = async (command, args) => {
    if (command === "player_preferences") {
        if (args.changes) {
            if (args.generation !== profileGeneration) throw Error("StaleWriteGeneration");
            return args.changes;
        }
        return { generation: profileGeneration, values: {} };
    }
    if (command === "archive_import_preview") return complete(41, restorePreview);
    if (command === "archive_import") {
        await commit.promise;
        profileGeneration++;
        return complete(42, {
            version: 1,
            status: "restored",
            root: scope,
            branches: 1,
            committed_turns: 1,
            restore_file_sha256: exactFile,
        });
    }
    if (command === "archive_discard") return true;
    throw Error(command);
};
await initializePlayerPreferences(delayedRestore);
const inFlight = new ArchiveController(delayedRestore, async () => { restoreReloads++; });
inFlight.contextChanged("picker|library", true);
inFlight.show();
await inFlight.previewImport(true);
inFlight.consent(true);
const restoringStory = inFlight.confirm();
assert.equal(inFlight.hide(), false);
assert.equal(inFlight.get().shown, true);
assert.equal(inFlight.get().busy, true);
commit.resolve();
await restoringStory;
await writePlayerPreference(draftKey, "After restoring");
assert.equal(restoreReloads, 1);
assert.equal(inFlight.get().result.status, "restored");
assert.equal(inFlight.hide(), true);
assert.equal(inFlight.get().shown, false);

for (const restoring of [true, false]) {
    for (const stale of [false, true]) {
        const refreshStarted = deferred(),
            refreshResult = deferred();
        const transferCalls = [];
        let generation = 10;
        const invokeTransfer = async (command, args) => {
            if (command === "player_preferences")
                return { generation, values: {} };
            transferCalls.push({ command, args });
            if (command === "archive_import_preview")
                return complete(20, restoring ? restorePreview : preview);
            assert.equal(command, "archive_import");
            assert.deepEqual(args, {
                token,
                consent: true,
                ...(restoring ? { restoreFileSha256: exactFile } : {}),
            });
            if (restoring) generation++;
            return complete(21, {
                version: 1,
                status: restoring ? "restored" : "imported",
                root: scope,
                branches: 1,
                committed_turns: 1,
                ...(restoring
                    ? { restore_file_sha256: exactFile }
                    : {
                          staging_cleanup_complete: true,
                          pending_workflow_resumed: false,
                          model_loaded: false,
                      }),
            });
        };
        await initializePlayerPreferences(invokeTransfer);
        const archive = new ArchiveController(invokeTransfer, () => {
            refreshStarted.resolve();
            return refreshResult.promise;
        });
        archive.contextChanged("refresh|library", true);
        archive.show();
        await archive.previewImport(restoring);
        archive.consent(true);
        const confirmation = archive.confirm();
        await refreshStarted.promise;
        const acknowledged = archive.get().result;
        assert.equal(
            acknowledged.status,
            restoring ? "restored" : "imported",
        );
        if (stale) archive.contextChanged("new|library", true);
        const current = archive.get();
        refreshResult.reject(Error("Closed"));
        await confirmation;
        if (stale) {
            assert.equal(
                archive.get(),
                current,
                "stale refresh failure cannot replace the new context",
            );
        } else {
            const settled = archive.get();
            assert.equal(settled.result, acknowledged);
            assert.equal(settled.error, null);
            assert.equal(settled.preview, null);
            assert.equal(settled.consent, false);
            assert.equal(settled.busy, false);
            assert.equal(archive.needsReopen(scope.story), false);
            assert.deepEqual(settled.result.root, scope);
            assert.match(
                settled.notice,
                /Adventure (?:imported|restored)\. Library couldn't refresh/i,
            );
            assert.match(settled.notice, /restart LocalLore/);
            for (const player of [false, true]) {
                const markup = renderToStaticMarkup(
                    createElement(ArchivePanel, {
                        archive,
                        controller: { get: () => ({}), selected: () => null },
                        context: "refresh|library",
                        allowed: true,
                        ...(player ? { onOpenImportedStory: () => {} } : {}),
                    }),
                );
                assert.match(markup, /Library couldn/);
                assert.match(
                    markup,
                    restoring ? /Open restored adventure/ : /Open imported story/,
                );
                assert.doesNotMatch(
                    markup,
                    /Archive error|acknowledgement was lost/,
                );
            }
            await archive.confirm();
        }
        assert.equal(
            transferCalls.filter(({ command }) => command === "archive_import")
                .length,
            1,
        );
    }
}

let restoredWithoutPreferences = false;
let restoreLibraryRefreshes = 0;
const unavailablePreferences = async (command) => {
    if (command === "player_preferences") {
        if (restoredWithoutPreferences) throw Error("Closed");
        return { generation: 15, values: {} };
    }
    if (command === "archive_import_preview") return complete(30, restorePreview);
    assert.equal(command, "archive_import");
    restoredWithoutPreferences = true;
    return complete(31, {
        version: 1,
        status: "restored",
        root: scope,
        branches: 1,
        committed_turns: 1,
        restore_file_sha256: exactFile,
    });
};
await initializePlayerPreferences(unavailablePreferences);
const needsReopen = new ArchiveController(unavailablePreferences, async () => {
    restoreLibraryRefreshes++;
});
needsReopen.contextChanged("reopen|library", true);
needsReopen.show();
await needsReopen.previewImport(true);
needsReopen.consent(true);
await needsReopen.confirm();
assert.equal(restoreLibraryRefreshes, 0);
assert.equal(needsReopen.get().result.status, "restored");
assert.equal(needsReopen.needsReopen(scope.story), true);
assert.equal(needsReopen.get().error, null);
const reopenMarkup = renderToStaticMarkup(
    createElement(ArchivePanel, {
        archive: needsReopen,
        controller: { get: () => ({}), selected: () => null },
        context: "reopen|library",
        allowed: true,
        onOpenImportedStory: () => {},
    }),
);
assert.match(reopenMarkup, /Adventure restored\. Close and reopen LocalLore/);
assert.doesNotMatch(reopenMarkup, /Open (?:imported story|restored adventure)/);

// A native import can commit before its final reply reaches the reader.
for (const error of ["ArchiveAcknowledgementUnavailable", "Transport", "Conflict", "Cancelled"]) {
    const uncertain = error !== "Conflict" && error !== "Cancelled";
    let confirmations = 0;
    const archive = new ArchiveController(async (command) => {
        if (command === "archive_import_preview") return complete(70, preview);
        if (command === "archive_import") {
            confirmations++;
            return running;
        }
        assert.equal(command, "archive_status");
        if (error === "Transport") throw Error(error);
        return { ...running, running: false, phase: "error", error };
    }, async () => assert.fail("No confirmed receipt"));
    archive.contextChanged(playerContext, true);
    archive.show();
    await archive.previewImport();
    archive.consent(true);
    await archive.confirm();
    assert.equal(archive.get().error, error);
    assert.equal(archive.get().result, null);
    assert.equal(archive.needsReopen(scope.story), uncertain, error);
    assert.equal(archive.needsReopen(scope.story + "-other"), false);
    const render = (workspace) => renderToStaticMarkup(createElement(ArchivePanel, {
        archive, controller: { get: () => ({ workspace }), selected: () => null },
        context: playerContext, allowed: true,
        onOpenImportedStory: () => {}, onOpenExistingStory: () => {},
    }));
    assert.equal(render().includes("Restart LocalLore"), uncertain);
    archive.hide();
    archive.show();
    await archive.previewImport();
    const collision = render({ stories: [{ scope }] });
    assert.equal(collision.includes("Continue my local campaign"), !uncertain);
    assert.equal(collision.includes("Restart LocalLore"), uncertain);
    assert.equal(confirmations, 1);
}

for (const mode of ["loaded", "unavailable", "changed generation"]) {
    const preferences = deferred();
    const reading = deferred();
    let committed = false;
    let imports = 0;
    let libraryReads = 0;
    const native = async (command) => {
        if (command === "player_preferences") {
            if (!committed) return { generation: 8, values: {} };
            reading.resolve();
            return preferences.promise;
        }
        if (command === "archive_import_preview") return complete(70, preview);
        assert.equal(command, "archive_import");
        imports++;
        committed = true;
        return complete(71, playerArchive.get().result);
    };
    await initializePlayerPreferences(native);
    const transfer = new ArchiveController(native, async () => { libraryReads++; });
    transfer.contextChanged(playerContext, true);
    transfer.show();
    await transfer.previewImport();
    transfer.consent(true);
    const confirmation = transfer.confirm();
    await reading.promise;
    assert.equal(transfer.hide(), false, "closing cannot abandon a committed archive");
    if (mode === "unavailable") preferences.reject(Error("StorageUnavailable"));
    else preferences.resolve({ generation: mode === "loaded" ? 8 : 9, values: {} });
    await confirmation;
    const ready = mode === "loaded";
    assert.equal(imports, 1);
    assert.equal(libraryReads, ready ? 1 : 0);
    assert.equal(transfer.get().error, null);
    assert.equal(transfer.get().result.status, "imported");
    assert.equal(transfer.needsReopen(scope.story), !ready);
    assert.equal(transfer.needsReopen(scope.story + "-other"), false);
    for (const player of [false, true]) {
        const html = renderToStaticMarkup(createElement(ArchivePanel, {
            archive: transfer,
            controller: { get: () => ({}), selected: () => null },
            context: playerContext,
            allowed: true,
            ...(player ? { onOpenImportedStory: () => {} } : {}),
        }));
        assert.equal(html.includes("Open imported story"), ready);
        assert.equal(html.includes("Restart LocalLore"), !ready);
    }
    assert.equal(transfer.hide(), true);
    transfer.contextChanged("other|library", true);
    assert.equal(transfer.needsReopen(scope.story), !ready);
    transfer.show();
    await transfer.previewImport();
    const conflictHtml = renderToStaticMarkup(createElement(ArchivePanel, {
        archive: transfer,
        controller: {
            get: () => ({ workspace: { stories: [{ scope }] } }),
            selected: () => null,
        },
        context: "other|library",
        allowed: true,
        onOpenImportedStory: () => {},
        onOpenExistingStory: () => {},
    }));
    assert.equal(conflictHtml.includes("Continue my local campaign"), ready);
    assert.equal(conflictHtml.includes("Restart LocalLore"), !ready);
}

console.log(
    "PASS: actual archive controller stale-context/consent, private metadata fences, and confirmed import/restore recovery; inert React previews and explicit consent (native doubles).",
);
