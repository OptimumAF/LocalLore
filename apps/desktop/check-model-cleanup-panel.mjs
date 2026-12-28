// Run from apps/desktop: node check-model-cleanup-panel.mjs
// Actual controller navigation/status and static panel HTML semantics.
// Synthetic native status/held action; no native IPC, WebView, image or model.
// refreshModel currently checks loaded/phase; this adds no replacement decoder.
import assert from "node:assert/strict";
import { build } from "esbuild";
import { mkdir, readFile, writeFile } from "node:fs/promises";
import { createHash, randomUUID } from "node:crypto";
import { fileURLToPath, pathToFileURL } from "node:url";
import path from "node:path";

const root = fileURLToPath(new URL(".", import.meta.url));
const output =
    process.env.LOCALLORE_CHECK_OUTPUT_DIR ??
    path.join(root, "artifacts/checks");
await mkdir(output, { recursive: true });
const cohort = randomUUID();
const prefix = `model-cleanup-panel-${cohort}`;
const bundle = path.join(output, `${prefix}.cjs`);
const built = await build({
    stdin: {
        contents:
            'export {Controller} from "./ui/controller";export {InspectionPanel} from "./ui/InspectionPanel";export {ModelPanel} from "./ui/ModelPanel";export {createElement} from "react";export {renderToStaticMarkup} from "react-dom/server";',
        resolveDir: root,
        loader: "tsx",
    },
    bundle: true,
    platform: "node",
    format: "cjs",
    write: false,
});
await writeFile(bundle, built.outputFiles[0].contents, { flag: "wx" });
const {
    Controller,
    InspectionPanel,
    ModelPanel,
    createElement,
    renderToStaticMarkup,
} = (await import(pathToFileURL(bundle).href)).default;
const sourceHashes = Object.fromEntries(
    await Promise.all(
        ["ui/controller.ts", "ui/InspectionPanel.tsx", "ui/ModelPanel.tsx"].map(
            async (name) => [
                name,
                createHash("sha256")
                    .update(await readFile(path.join(root, name)))
                    .digest("hex"),
            ],
        ),
    ),
);
const warning =
    "Local worker cleanup could not be confirmed. Choose Unload model to retry cleanup before loading another model.";
const cases = [
    {
        name: "resident-cleanup",
        phase: "failed",
        resident: true,
        loaded: false,
        error: "Cleanup",
        busy: false,
        disabled: [true, true, false],
    },
    {
        name: "resident-loaded",
        phase: "loaded",
        resident: true,
        loaded: true,
        error: null,
        busy: false,
        disabled: [true, true, false],
    },
    {
        name: "clean-unloaded-imported",
        phase: "unloaded",
        resident: false,
        loaded: false,
        error: null,
        busy: false,
        disabled: [false, false, true],
    },
    {
        name: "background-missing-model",
        phase: "failed",
        resident: false,
        loaded: false,
        imported: false,
        pickerAvailable: false,
        error: "ModelInvalid",
        message: "Keep your existing saves and player data.",
        busy: false,
        disabled: [true, true],
    },
    {
        name: "background-unloaded-installed-model",
        phase: "unloaded",
        resident: false,
        loaded: false,
        imported: true,
        pickerAvailable: false,
        error: null,
        busy: false,
        disabled: [false, true],
    },
    {
        name: "pending-unloading",
        phase: "unloading",
        resident: true,
        loaded: false,
        error: null,
        busy: true,
        disabled: [true, true, true],
    },
    ...[
        ["picker", "PickerUnavailable", "The file picker could not complete."],
        ["source_access", "Io", "could not read the selected file."],
        ["source_access", "ModelInvalid", "Choose a readable local copy"],
        ["verification", "ModelInvalid", "did not match the approved model."],
        ["destination", "Io", "could not write the model to app storage."],
        ["destination", "InsufficientSpace", "Free space on the drive"],
        [
            "publication",
            "Io",
            "verified the selected file and could not finish saving the copy",
        ],
        [
            "publication",
            "Io",
            "Windows denied LocalLore access while saving the verified model. Check the app storage permissions",
            "access_denied",
        ],
        [
            "publication",
            "Io",
            "Windows reported a file in use while LocalLore was saving the verified model. Close other apps",
            "file_in_use",
        ],
        [
            "publication",
            "ModelExists",
            "A file already occupies the model storage location.",
        ],
        [undefined, "Io", "Io. Choose the approved artifact"],
    ].map(([stage, error, message, publicationReason]) => ({
        name: `${stage ?? "legacy"}-${publicationReason ?? error}`,
        phase: "failed",
        resident: false,
        loaded: false,
        imported: false,
        error,
        stage,
        message,
        publicationReason,
        busy: false,
        disabled: [false, true, true],
    })),
];
function status(item) {
    return {
        operation_id: 7,
        phase: item.phase,
        resident: item.resident,
        loaded: item.loaded,
        imported: item.imported ?? true,
        ...(item.pickerAvailable !== undefined && {
            file_picker_available: item.pickerAvailable,
        }),
        error: item.error,
        ...(item.stage && { import_failure_stage: item.stage }),
        ...(item.publicationReason && {
            import_publication_reason: item.publicationReason,
        }),
        percent: item.busy ? 40 : 100,
        profile: null,
        available_profile: {
            id: "synthetic-profile",
            model_bytes: 1,
            model_sha256: "a".repeat(64),
            runtime_revision: "synthetic-only",
            device: "Synthetic CPU fixture",
            qualification: "Synthetic plumbing; no model execution.",
        },
    };
}
const text = (html) =>
    html
        .replace(/<[^>]*>/g, "")
        .replaceAll("&amp;", "&")
        .replace(/\s+/g, " ")
        .trim();
function disabled(html, label) {
    const buttons = [
        ...html.matchAll(/<button\b([^>]*)>([\s\S]*?)<\/button>/g),
    ].filter((match) => text(match[2]) === label);
    assert.equal(buttons.length, 1, `one actual panel button: ${label}`);
    return /\bdisabled(?:=|\s|$)/.test(buttons[0][1]);
}
const realSetInterval = globalThis.setInterval;
const realClearInterval = globalThis.clearInterval;
const intervals = new Set();
let intervalId = 0;
globalThis.setInterval = () => {
    const id = ++intervalId;
    intervals.add(id);
    return id;
};
globalThis.clearInterval = (id) => intervals.delete(id);
const results = [];
try {
    for (const item of cases) {
        let nativeStatus = status(item),
            release,
            action;
        const calls = [];
        const controller = new Controller({
            async native(command) {
                calls.push(command);
                if (command === "model_status")
                    return structuredClone(nativeStatus);
                assert.equal(command, "model_unload");
                assert.equal(item.busy, true);
                return new Promise((resolve) => {
                    release = resolve;
                });
            },
            async call() {
                throw new Error("UnexpectedSyntheticHostCall");
            },
        });
        try {
            controller.showModel();
            await controller.refreshModel();
            if (item.busy) {
                action = controller.modelAction("model_unload");
                await controller.refreshModel();
            }
            const state = controller.get();
            assert.deepEqual(state.model, nativeStatus);
            assert.equal(state.modelShown, true);
            assert.equal(state.modelBusy, item.busy);
            assert.equal(state.visibleError, null);
            const html = renderToStaticMarkup(
                createElement(ModelPanel, { controller, state }),
            );
            assert.ok(Buffer.byteLength(html) <= 32768);
            await writeFile(
                path.join(output, `${prefix}-${item.name}.html`),
                html,
                { flag: "wx" },
            );
            const controls = [
                ...(item.pickerAvailable === false
                    ? []
                    : ["Choose GGUF & import local copy"]),
                "Load CPU model",
                "Unload model & cancel local work",
            ];
            assert.deepEqual(
                controls.map((label) => disabled(html, label)),
                item.disabled,
            );
            if (item.pickerAvailable === false) {
                assert(!text(html).includes("Choose GGUF & import local copy"));
                assert(!text(html).includes("Import copies approximately"));
                const before = calls.length;
                await controller.modelAction("model_import");
                assert.equal(calls.length, before);
            }
            const alerts = [
                ...html.matchAll(/<p\b[^>]*role="alert"[^>]*>([\s\S]*?)<\/p>/g),
            ].map((match) => text(match[1]));
            if (item.message) {
                assert.equal(alerts.length, 1);
                assert.ok(alerts[0].includes(item.message), alerts[0]);
            } else {
                assert.deepEqual(
                    alerts,
                    item.error === "Cleanup" ? [warning] : [],
                );
            }
            const phase = item.busy
                ? "Unloading and waiting for local work to stop - 40%"
                : item.phase;
            assert.ok(html.includes(`role="status">${phase}</p>`));
            assert.equal(html.includes("<progress"), item.busy);
            assert.ok(text(html).includes("No downloads or cloud fallback."));
            assert.ok(
                calls.every(
                    (command) =>
                        command === "model_status" ||
                        (item.busy && command === "model_unload"),
                ),
            );
            results.push({
                name: item.name,
                passed: true,
                model: state.model,
                busy: state.modelBusy,
            });
        } catch (error) {
            results.push({
                name: item.name,
                passed: false,
                error: String(error.message).slice(0, 600),
            });
        } finally {
            if (release) {
                nativeStatus = status({
                    ...item,
                    phase: "unloaded",
                    resident: false,
                    loaded: false,
                    error: null,
                    busy: false,
                });
                release({});
            }
            await action;
            await controller.dispose();
        }
    }
    assert.equal(
        intervals.size,
        0,
        "held synthetic action leaves no polling interval",
    );
} finally {
    globalThis.setInterval = realSetInterval;
    globalThis.clearInterval = realClearInterval;
}

async function checkInspectorNavigation() {
    const scope = { story: "synthetic-navigation", branch: "fork" };
    const lateRead = Promise.withResolvers();
    const modelStatus = Promise.withResolvers();
    const nativeCalls = [];
    const controller = new Controller({
        async call(command) {
            if (command.op === "open") return { revision: 2 };
            if (command.op === "play_snapshot")
                return {
                    scope,
                    revision: 2,
                    inventory: {},
                    receipts: [],
                    player: {
                        scope,
                        revision: 2,
                        observer: "player",
                        self_state: {
                            name: "Rowan",
                            energy: 2,
                            location: "quay",
                        },
                        facts: {},
                        beliefs: [],
                        observations: [],
                    },
                };
            if (command.op === "inspect" || command.op === "close") return {};
            assert.equal(command.op, "inspection_query");
            if (command.query.search) await lateRead.promise;
            throw Error("Unsupported");
        },
        async native(op) {
            nativeCalls.push(op);
            assert.equal(op, "model_status");
            return modelStatus.promise;
        },
    });
    const state = controller.get;
    const render = (panel) =>
        renderToStaticMarkup(
            createElement(panel, { controller, state: state() }),
        );
    const privacy = /Privacy scope/;
    try {
        await controller.attach({
            id: "session",
            scope,
            revision: 2,
            name: "Synthetic",
        });
        const selected = controller.selected();
        const play = state().play;
        await controller.showQuery();
        controller.setView("play");
        const reading = controller.browseInspection({ search: "held" });
        assert.equal(state().query.shown, true);
        assert.equal(state().query.busy, true);
        controller.showExports();
        assert.equal(
            state().query.shown,
            false,
            "Play snapshot tools must be reachable",
        );
        assert.equal(state().observer, "player");
        assert.match(render(InspectionPanel), privacy);
        assert.match(
            render(InspectionPanel),
            /<option[^>]*disabled=""[^>]*>Private full story/,
        );
        lateRead.resolve();
        await reading;
        assert.equal(state().query.error, null);
        controller.showExports(false);
        assert.doesNotMatch(render(InspectionPanel), privacy);

        controller.setView("lab");
        controller.setObserver("mira");
        await controller.showQuery();
        controller.showExports();
        assert.equal(state().query.shown, false);
        assert.match(render(InspectionPanel), privacy);
        assert.equal(state().exports.mode, "diagnostics");
        assert.deepEqual(nativeCalls, []);

        await controller.showQuery();
        controller.showModel();
        assert.equal(state().query.shown, false);
        assert.match(render(ModelPanel), /<h2>Local model<\/h2>/);
        await controller.showQuery();
        controller.showModel();
        assert.equal(state().query.shown, false);
        assert.equal(
            state().modelShown,
            true,
            "reveal the already open model panel",
        );
        controller.showModel();
        assert.equal(state().modelShown, false);
        controller.showModel();
        assert.equal(state().modelShown, true);
        assert.equal(controller.selected(), selected);
        assert.equal(state().play, play);
        assert.equal(state().view, "lab");
        assert.equal(state().observer, "mira");
    } finally {
        lateRead.resolve();
        modelStatus.resolve({ loaded: false, phase: "unloaded" });
        await controller.dispose();
    }
}
await checkInspectorNavigation();
results.push({ name: "inspector-navigation", passed: true });

const report = {
    suite: "model-cleanup-panel",
    execution:
        "synthetic actual-controller status + React static HTML semantics",
    native_ipc: false,
    native_rendering: false,
    render_images: false,
    model_execution: false,
    sourceHashes,
    passed: results.filter((result) => result.passed).length,
    failed: results.filter((result) => !result.passed).length,
    results,
};
await writeFile(
    path.join(output, `${prefix}.json`),
    JSON.stringify(report, null, 2),
    { flag: "wx" },
);
console.log(JSON.stringify(report));
if (report.failed) process.exitCode = 1;
await import("./check-play-receipt-labels.mjs");
