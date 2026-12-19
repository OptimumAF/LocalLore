// Normal App and Controller with synthetic saved-story replies.
import assert from "node:assert/strict";
import { randomUUID } from "node:crypto";
import { mkdir, writeFile } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";
import { build } from "esbuild";

const root = fileURLToPath(new URL(".", import.meta.url));
const output =
    process.env.LOCALLORE_CHECK_OUTPUT_DIR ??
    path.join(root, "artifacts/checks");
const compiled = await build({
    stdin: {
        contents: `
            export { App } from "./ui/App";
            export { Controller } from "./ui/controller";
            export { createElement } from "react";
            export { renderToStaticMarkup } from "react-dom/server";
        `,
        resolveDir: root,
    },
    bundle: true,
    platform: "node",
    format: "cjs",
    write: false,
    define: { __DEV_HARNESS__: "false" },
    plugins: [
        {
            name: "app-server-snapshot",
            setup(plugin) {
                // Supply the client-only App's snapshot during static rendering.
                plugin.onResolve({ filter: /^react$/ }, (args) =>
                    /[\\/]App\.tsx$/.test(args.importer)
                        ? { path: "snapshot", namespace: "app-server" }
                        : undefined,
                );
                plugin.onLoad(
                    { filter: /.*/, namespace: "app-server" },
                    () => ({
                        contents: `
                        import { useSyncExternalStore as useStore } from "react";
                        export * from "react";
                        export function useSyncExternalStore(subscribe, get, server = get) {
                            return useStore(subscribe, get, server);
                        }
                    `,
                        resolveDir: root,
                    }),
                );
            },
        },
    ],
});
await mkdir(output, { recursive: true });
const bundle = path.join(output, `play-receipt-labels-${randomUUID()}.cjs`);
await writeFile(bundle, compiled.outputFiles[0].contents, { flag: "wx" });
const { App, Controller, createElement, renderToStaticMarkup } = (
    await import(pathToFileURL(bundle).href)
).default;

const scope = { story: "mixed-play-receipts", branch: "main" };
const local = "qwen3-0.6b-q8-cpu-v1";
const scene = "scene-native-fixture-v1";
const explicit = { kind: "actions", value: [{ op: "wait", ticks: 1 }] };
const dialogue = {
    kind: "dialogue",
    value: { text: "The tide is rising.", audience: ["mira"] },
};
const generated = {
    kind: "free_text",
    value: { kind: "action", text: "Wait one tide tick." },
};
const cases = [
    [
        "fixture-action",
        explicit,
        "Story time advances from 0 to 1.",
        null,
        null,
        0,
    ],
    [
        "legacy-dialogue",
        dialogue,
        "Your words are heard by the chosen listeners.",
        null,
        null,
        0,
    ],
    ["local-generated", generated, "The tide swells.", local, false, 0],
    ["local-fallback", generated, "You wait by the quay.", local, true, 1],
    ["scene-generated", generated, "The water laps.", scene, false, 0],
    ["scene-fallback", generated, "A tick passes at the quay.", scene, true, 1],
];
const receipts = cases.map(
    ([turn, intent, narration, profile, fallback, repairs], index) => ({
        request: { version: 1, scope, turn, expected_revision: index, intent },
        proposal: {},
        events: [{ scope, turn, sequence: index + 1, outcome: {} }],
        narration,
        ...(profile && {
            play: { version: 2, profile: { id: profile }, fallback, repairs },
        }),
    }),
);
const revision = receipts.length;
const self_state = { name: "Rowan", energy: 2, location: "quay" };
const calls = [];
const gateway = (domainVersion) => ({
    playSnapshotV2: true,
    async call(command) {
        calls.push(command.op);
        switch (command.op) {
            case "workspace":
                return {
                    persistent: true,
                    location: "synthetic/stories-v1.sqlite",
                    schema_version: 1,
                    stories: [{ scope, revision, title: "Lantern Quay" }],
                };
            case "resume":
                assert.deepEqual(command.scope, scope);
                return { session: "resumed", scope, revision };
            case "open":
                return { revision };
            case "inspection_query": {
                const { observer, view } = command.query;
                return {
                    version: 1,
                    scope,
                    head: revision,
                    revision,
                    story_time: 0,
                    observer,
                    view,
                    privacy:
                        observer.kind === "player"
                            ? "player_visible"
                            : observer.kind === "character"
                              ? "private_character"
                              : "private_omniscient",
                    status: "supported",
                    total: 0,
                    rows: [],
                    next_cursor: null,
                    unsupported: [],
                };
            }
            case "play_snapshot_v2":
                return {
                    version: 2,
                    domain_version: domainVersion,
                    scope,
                    revision,
                    rules: "fantasy_v1",
                    inventory: {},
                    player: {
                        observer: "player",
                        self_state: {
                            ...self_state,
                            alive: true,
                            abilities: {},
                            attributes: {},
                            injuries: [],
                            affiliations: [],
                            goals: [],
                        },
                    },
                };
            case "play_snapshot":
                return structuredClone({
                    scope,
                    revision,
                    inventory: {},
                    player: { scope, revision, observer: "player", self_state },
                    receipts,
                });
            default:
                throw Error(`Unexpected command ${command.op}`);
        }
    },
    async native(command) {
        assert.equal(command, "model_status");
        return {
            loaded: true,
            phase: "loaded",
            profile: { id: "active-model-profile" },
        };
    },
});
const controller = new Controller(gateway(1));
await controller.start();
assert.deepEqual(calls, [
    "workspace",
    "resume",
    "open",
    "play_snapshot_v2",
    "play_snapshot",
]);
assert.equal(controller.get().visibleError, null);
assert.equal(controller.get().view, "play");

const unrecorded =
    "Deterministic engine narration · Inference profile unrecorded";
const expected = [
    unrecorded,
    unrecorded,
    `Generated narration accepted by shared policy · Local play v2 · Repairs 0 · Profile ${local}`,
    `Engine fallback narration after validation · Local play v2 · Repairs 1 · Profile ${local}`,
    `Synthetic scene fixture narration · Local play v2 · Repairs 0 · Profile ${scene}`,
    `Engine fallback narration after validation · Local play v2 · Repairs 1 · Profile ${scene}`,
];
function assertTranscript() {
    const html = renderToStaticMarkup(createElement(App, { controller }));
    const rows = [
        ...html.matchAll(/<article class="turn">([\s\S]*?)<\/article>/g),
    ];
    assert.equal(rows.length, cases.length);
    for (const [index, [, row]] of rows.entries()) {
        const { request, narration } = receipts[index];
        assert(row.includes(`aria-label="Inspect receipt ${request.turn}"`));
        assert(row.includes(`<p>${narration}</p>`));
        assert.equal(
            row.match(/<p class="muted">([^<]*)<\/p>/)?.[1],
            expected[index],
            request.turn,
        );
    }
    assert.deepEqual(controller.get().play.receipts, receipts);
}
assert.equal(controller.get().playMode, "fixture");
assertTranscript();
await controller.refreshModel();
controller.setPlayMode("local");
assert.equal(controller.get().playMode, "local");
assertTranscript();
controller.setPlayMode("fixture");
assert.equal(controller.get().playMode, "fixture");
assertTranscript();
assert.equal(
    calls.length,
    5,
    "Changing inference profiles leaves history loaded",
);
console.log(
    "PASS: 6 stored narration sources survive startup and profile switches in the normal Play transcript.",
);

function assertLens(html, name, actor) {
    const options = html.match(
        new RegExp(`<label>${name}<select[^>]*>([\\s\\S]*?)</select></label>`),
    )?.[1];
    assert(options, name);
    assert.deepEqual(
        [...options.matchAll(/<option value="([^"]+)"/g)].map(([, id]) => id),
        ["omniscient", "player", "mira", "sable", "oren"],
        name,
    );
    assert(options.includes(`value="${actor}" selected=""`), name);
    assert(!options.includes("unwitnessed"), name);
}
const nativeController = new Controller(gateway(2));
await nativeController.start();
assert.equal(nativeController.get().playV2.domain_version, 2);
assert.equal(nativeController.get().play, null);
for (const current of [controller, nativeController]) {
    current.requestLab();
    current.acknowledgeLab(true);
    for (const actor of ["mira", "sable", "oren"]) {
        current.setObserver(actor);
        for (const shown of [false, true]) {
            await current.showTrace(shown);
            const html = renderToStaticMarkup(
                createElement(App, { controller: current }),
            );
            if (!shown || current === nativeController) {
                assertLens(html, "Inspection lens", actor);
            }
            if (shown) assertLens(html, "Trace inspection lens", actor);
        }
    }
}
console.log(
    "PASS: Legacy and V2 Story Lab and trace lenses share all fixture actors and their selected observer.",
);

// Memory & evidence has a separate selector inside the legacy workspace.
// A missing option can make the browser show the first actor instead.
async function memoryLens() {
    await controller.showQuery();
    const html = renderToStaticMarkup(createElement(App, { controller }));
    const panel = html.split('id="memory-controls"')[1];
    assert(panel, "Memory inspector opened");
    const lens = panel.match(
        /<label>Inspection lens<select[^>]*>([\s\S]*?)<\/select><\/label>/,
    )?.[1];
    assert(lens);
    const observer = controller.get().query.page.observer;
    const selected = observer.id ?? observer.kind;
    assert(lens.includes(`value="${selected}" selected=""`), selected);
    return [...lens.matchAll(/<option value="([^"]+)"/g)].map(([, id]) => id);
}
for (const actor of ["oren", "mira", "sable", "player", "omniscient"]) {
    controller.setObserver(actor);
    assert.deepEqual(await memoryLens(), [
        "player",
        "mira",
        "sable",
        "oren",
        "omniscient",
    ]);
}
controller.returnToPlay();
assert.deepEqual(await memoryLens(), ["player"]);
console.log(
    "PASS: Memory inspector names its queried observer, with only the player in Play.",
);
