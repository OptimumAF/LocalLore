// Privacy/race regressions run the actual frontend controller, not a parallel reducer.
import { build } from "esbuild";
import { mkdirSync, writeFileSync } from "node:fs";
import { fileURLToPath, pathToFileURL } from "node:url";
import evidencePath from "node:path";
import { randomUUID } from "node:crypto";
import assert from "node:assert/strict";
const folder = process.env.LOCALLORE_CHECK_OUTPUT_DIR
    ? pathToFileURL(
          evidencePath.resolve(process.env.LOCALLORE_CHECK_OUTPUT_DIR) +
              evidencePath.sep,
      )
    : new URL("./artifacts/checks/", import.meta.url);
mkdirSync(folder, { recursive: true });
const file = new URL(`export-controller-${randomUUID()}.mjs`, folder);
const compiled = await build({
    entryPoints: [fileURLToPath(new URL("ui/controller.ts", import.meta.url))],
    bundle: true,
    platform: "node",
    format: "esm",
    write: false,
});
writeFileSync(file, compiled.outputFiles[0].contents);
const { Controller } = await import(file.href);
const scope = { story: "synthetic", branch: "main" };
let cancelRelease,
    previewRelease,
    holdPreview = false,
    heldMode = "full",
    saveRelease,
    cancelSaved = false;
const gateway = {
    async call(command) {
        if (command.op === "open")
            return { session: "session-1", scope, revision: 0 };
        if (command.op === "play_snapshot")
            return {
                scope,
                revision: 0,
                rules: "fantasy_v1",
                inventory: {},
                receipts: [],
                player: {
                    scope,
                    revision: 0,
                    observer: "player",
                    self_state: { name: "Rowan", energy: 2, location: "quay" },
                    facts: {},
                    beliefs: [],
                    observations: [],
                },
            };
        if (command.op === "inspect" || command.op === "close") return {};
        throw new Error("Unsupported");
    },
    async native(command, args) {
        if (command === "inspection_cancel")
            return new Promise((resolve) => {
                cancelRelease = () =>
                    resolve({ status: cancelSaved ? "saved" : "cancelled" });
            });
        if (command === "inspection_save")
            return new Promise((resolve) => {
                saveRelease = () =>
                    resolve({ status: "saved", location: "old-private-full" });
            });
        if (command === "inspection_preview") {
            heldMode = args.mode;
            if (holdPreview)
                await new Promise((resolve) => {
                    previewRelease = resolve;
                });
            return {
                token: randomUUID(),
                manifest: { scope, revision: 0, mode: heldMode },
                expires_seconds: 300,
                files: [{ path: "manifest.json", bytes: 2 }],
            };
        }
        throw new Error("Unsupported");
    },
};
const c = new Controller(gateway);
await c.attach({ id: "session-1", scope, revision: 0, name: "Synthetic" });
c.setView("lab");
c.setExportMode("full");
await c.previewExport();
assert.equal(c.get().exports.preview.manifest.mode, "full");
c.setExportMode("diagnostics");
assert.equal(c.get().exports.mode, "diagnostics");
assert.equal(c.get().exports.preview, null);
assert.equal(c.get().exports.opened, null);
cancelRelease();
c.setExportMode("full");
await c.previewExport();
c.setView("play");
assert.equal(c.get().exports.mode, "diagnostics");
assert.equal(c.get().exports.preview, null);
cancelRelease();
c.setView("lab");
c.setExportMode("full");
holdPreview = true;
const pending = c.previewExport();
while (!previewRelease) await new Promise((resolve) => setTimeout(resolve, 0));
c.setView("play");
previewRelease();
await new Promise((resolve) => setTimeout(resolve, 0));
cancelRelease();
await pending;
assert.equal(c.get().exports.preview, null);
assert.equal(c.get().exports.mode, "diagnostics");
holdPreview = false;
previewRelease = null;
c.setView("lab");
c.setExportMode("full");
await c.previewExport();
const saving = c.saveExport();
while (!saveRelease) await new Promise((r) => setTimeout(r, 0));
cancelSaved = true;
const attaching = c.attach({
    id: "session-2",
    scope,
    revision: 0,
    name: "Another",
});
assert.equal(c.get().exports.preview, null);
assert.equal(c.get().exports.savedLocation, null);
cancelRelease();
await attaching;
saveRelease();
await saving;
assert.equal(c.get().exports.preview, null);
assert.equal(c.get().exports.savedLocation, null);
await c.dispose();
console.log(
    "PASS: delayed native cancellation and stale Full preview cannot appear under Diagnostics or Play.",
);

// A private file read can finish after the player chose a different file.
// The open request belongs to one selection, including when the name is reused.
const opens = [];
const files = {
    "events.jsonl": "PRIVATE_SYNTHETIC_EVENT",
    "state.json": "SYNTHETIC_STATE",
    "manifest.json": "{}",
};
const lab = new Controller({
    ...gateway,
    async native(command, args) {
        if (command === "inspection_preview") {
            const preview = await gateway.native(command, args);
            return {
                ...preview,
                files: Object.entries(files).map(([path, text]) => ({ path, bytes: text.length })),
            };
        }
        if (command === "inspection_save") return { status: "saved", location: "synthetic-save" };
        if (command === "inspection_cancel") return { status: "cancelled" };
        assert.equal(command, "inspection_open");
        const reply = Promise.withResolvers();
        opens.push({ file: args.file, ...reply });
        return reply.promise;
    },
});
await lab.attach({ id: "reader", scope, revision: 0, name: "Synthetic" });
lab.setView("lab");
lab.setExportMode("full");
await lab.previewExport();
await lab.saveExport();
function resolveRead() {
    const read = opens.at(-1);
    const text = files[read.file];
    read.resolve({ read_only: true, path: read.file, bytes: text.length, text, truncated: false });
}
lab.selectExportFile("events.jsonl");
const delayed = lab.openExport();
lab.selectExportFile("state.json");
resolveRead();
await delayed;
assert.equal(lab.get().exports.selectedFile, "state.json");
assert.equal(lab.get().exports.opened, null, "private events must not return under State");
assert.equal(lab.get().exports.busy, false);
assert.doesNotMatch(lab.get().exports.notice, /opened read-only/);

const leaveAndReturn = lab.openExport();
lab.selectExportFile("events.jsonl");
lab.selectExportFile("state.json");
resolveRead();
await leaveAndReturn;
assert.equal(lab.get().exports.opened, null, "reselecting a name is not fresh consent");

const rejected = lab.openExport();
lab.selectExportFile("events.jsonl");
opens.at(-1).reject(Error("Busy"));
await rejected;
assert.equal(lab.get().exports.error, null, "ignore an earlier file's failure");
assert.equal(lab.get().exports.busy, false);

const current = lab.openExport();
lab.selectExportFile("unknown.file");
resolveRead();
await current;
assert.equal(lab.get().exports.opened.text, files["events.jsonl"]);
assert.match(lab.get().exports.notice, /opened read-only/);
const reread = lab.openExport();
assert.equal(lab.get().exports.opened, null, "rechecking hides superseded text");
assert.doesNotMatch(lab.get().exports.notice, /opened read-only/);
opens.at(-1).reject(Error("Busy"));
await reread;
assert.equal(lab.get().exports.error, "Busy");
assert.equal(lab.get().exports.opened, null);
assert.doesNotMatch(lab.get().exports.notice, /opened read-only/);
lab.selectExportFile("state.json");
assert.equal(lab.get().exports.error, null);
const retry = lab.openExport();
resolveRead();
await retry;
assert.equal(lab.get().exports.opened.text, files["state.json"]);
const leavingLab = lab.openExport();
lab.setView("play");
resolveRead();
await leavingLab;
assert.equal(lab.get().exports.mode, "diagnostics");
assert.equal(lab.get().exports.opened, null);
assert.equal(lab.get().exports.savedLocation, null);
assert.equal(lab.get().exports.busy, false);
await lab.dispose();
console.log("PASS: saved inspection text and open notices stay with the exact file selection.");
