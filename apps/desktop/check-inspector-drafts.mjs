import assert from "node:assert/strict";
import { build } from "esbuild";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { ownedChromiumOptions } from "./owned-chromium.mjs";

// Exercise unsent field values in the mounted legacy inspector using synthetic replies.
const bundle = await build({
    stdin: {
        resolveDir: fileURLToPath(new URL(".", import.meta.url)),
        loader: "tsx",
        contents: `
            import { createRoot } from "react-dom/client";
            import { App } from "./ui/App";
            import { Controller } from "./ui/controller";

            const scope = { story: "synthetic-inspection", branch: "main" };
            const calls = [];
            const c = new Controller({
                async call(command) {
                    if (command.op === "open") return { revision: 0 };
                    if (command.op === "play_snapshot") return {
                        scope, revision: 0, inventory: {}, receipts: [],
                        player: {scope, revision: 0, observer: "player", self_state: {
                            name: "Rowan", energy: 2, location: "quay"
                        }, facts: {}, beliefs: [], observations: []}
                    };
                    if (command.op === "inspect") return {
                        scope, observer: command.observer, revision: 0, rows: []
                    };
                    if (command.op !== "inspection_query") throw Error(command.op);
                    const q = command.query;
                    calls.push(q);
                    return {
                        version: 1, scope, head: 0, revision: 0, story_time: 0,
                        observer: q.observer, view: q.view, status: "supported",
                        privacy: q.observer.kind === "character" ? "private_character" :
                            q.observer.kind === "player" ? "player_visible" : "private_omniscient",
                        total: 0, rows: [], next_cursor: null, unsupported: []
                    };
                }
            });
            window.calls = calls;
            async function start() {
                await c.attach({id: "s", scope, revision: 0, name: "Synthetic"});
                c.requestLab();
                c.acknowledgeLab(true);
                await c.showQuery();
                createRoot(document.getElementById("root")).render(<App controller={c} />);
            }
            void start();
        `,
    },
    jsx: "automatic",
    bundle: true,
    write: false,
});
const browser = await chromium.launch(await ownedChromiumOptions(chromium));
try {
    const page = await browser.newPage();
    page.setDefaultTimeout(5000);
    page.on("pageerror", (error) => { throw error; });
    await page.route("**/*", (route) =>
        route.fulfill({ contentType: "text/html", body: '<div id="root"></div>' }),
    );
    await page.goto("https://locallore.invalid/");
    await page.addScriptTag({ content: bundle.outputFiles[0].text });
    const panel = page.locator("#memory-controls");
    const lens = panel.getByLabel("Inspection lens");
    const search = panel.getByLabel("Search permitted records");
    const snapshot = panel.getByLabel("Snapshot");
    const status = panel.locator(".query-status");
    await lens.selectOption("omniscient");
    assert.match(await status.innerText(), /0 matching permitted records/);
    await search.fill("synthetic unsubmitted lead");
    await snapshot.selectOption("historical");
    await panel.getByLabel("Completed revision", { exact: true }).fill("0");
    await panel.getByLabel("Rows per page").selectOption("12");
    await page.waitForFunction(() => window.calls.at(-1).limit === 12);
    assert.equal(await search.inputValue(), "synthetic unsubmitted lead");
    assert.equal(await snapshot.inputValue(), "historical");
    await lens.selectOption("mira");
    assert.deepEqual([await search.inputValue(), await snapshot.inputValue()], ["", "current"]);
    assert.equal(await panel.getByRole("spinbutton").count(), 0);
    await panel.getByRole("button", { name: "Search", exact: true }).click();
    const last = await page.evaluate(() => window.calls.at(-1));
    assert.equal(last.observer.id, "mira");
    assert.match(await status.innerText(), /private character/);
    assert.equal(last.search, "");
    assert.equal(last.at_revision, null);
    assert.equal(await page.evaluate(() => window.calls.some(q => q.search)), false);
    // Changing between two characters keeps the same observer kind.
    await search.fill("synthetic Mira note");
    await lens.selectOption("sable");
    assert.equal(await search.inputValue(), "");
    await search.fill("fresh search");
    await panel.getByRole("button", { name: "Search", exact: true }).click();
    const fresh = await page.evaluate(() => window.calls.at(-1));
    assert.deepEqual([fresh.observer.id, fresh.search], ["sable", "fresh search"]);
    console.log("PASS: Story Lab preserves same-lens drafts during page size changes and clears them on a lens switch.");
} finally {
    await browser.close();
}
