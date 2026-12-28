// Mounted App and V2PlayPanel with synthetic, checked Host transport. No native
// replay, private saves, model calls, or OS input are used by this probe.
import assert from "node:assert/strict";
import { build } from "esbuild";
import { chromium } from "playwright";
import { fileURLToPath } from "node:url";
import { ownedChromiumOptions } from "./owned-chromium.mjs";

const bundled = await build({
    stdin: {
        resolveDir: fileURLToPath(new URL(".", import.meta.url)),
        loader: "tsx",
        contents: `
            import { createRoot } from "react-dom/client";
            import { Controller } from "./ui/controller";
            import { V2PlayController } from "./ui/v2-play-controller";
            import { App } from "./ui/App";
            const a = {story:"original-" + "a".repeat(32), branch:"main"};
            const b = {story:"original-" + "b".repeat(32), branch:"main"};
            const actor = (n, i) => "a-" + n.repeat(20) + "-" + i;
            const hero = scope => actor(scope.story.at(-1), 0);
            const cast = scope => scope.story === a.story
                ? [[actor("a", 1), "Same name"], [actor("a", 2), "Same name"]]
                : [[actor("b", 1), "Different cast"]];
            const snap = scope => ({version:2, domain_version:1, scope, revision:1,
                rules:"narrative_v1", player:{observer:hero(scope), self_state:{name:"Hero",
                location:"place", alive:true, energy:0, abilities:{}, attributes:{}, injuries:[], affiliations:[], goals:[]}}, inventory:{}});
            const calls = [];
            let hold = false, held = null, invalid = false;
            const gateway = {playSnapshotV2:true, async call(command) {
                calls.push(structuredClone(command));
                switch(command.op) {
                    case "workspace": return {persistent:true, location:"synthetic", schema_version:1,
                        stories:[{scope:a,title:"First creator title",revision:1},{scope:b,title:"Second creator title",revision:1}]};
                    case "resume": return {session:"session-"+command.scope.story.at(-1), scope:command.scope,revision:1};
                    case "open": return {revision:1};
                    case "play_snapshot_v2": return snap(command.scope);
                    case "trace_read": return {scope:command.scope,head:command.expected_head,base_revision:command.base_revision,
                        observer:command.observer,configuration_scope:"window_host",capture:"metadata_only",full_capture:"unsupported",
                        snapshot:{version:1,status:"disabled",exact_reconstruction:false,attempts:[]}};
                    case "inspection_query": {
                        const q = command.query;
                        const roster = q.view === "profiles" && q.search === '\"field\":\"name\"';
                        let rows = [];
                        if (roster) {
                            if (hold) { hold = false; await new Promise(resolve => held = resolve); }
                            rows = [[hero(q.scope),"Hero"], ...cast(q.scope)].map(([id,name]) => ({
                                kind:"field",key:"name-"+id,actor:id,field:"name",value:{type:"text",value:name},
                                source:{kind:"seed",value:"synthetic"},origin:"canonical_field"}));
                        }
                        if (q.view === "history" && q.observer.kind === "character" && q.observer.id === actor("a", 1)) {
                            rows = [{kind:"event",key:"witnessed",origin:"recorded_observation",event:{sequence:1,scope:q.scope,
                                turn:"witnessed-turn",story_time:1,participants:[hero(q.scope)],witnesses:[hero(q.scope),actor("a",1)],
                                consequence:{effect:"time_advanced",from:0,to:1}}}];
                        }
                        const wrong = roster && invalid; if (wrong) invalid=false;
                        return {version:2,scope:wrong?b:q.scope,head:q.expected_head,revision:q.at_revision??q.expected_head,
                            story_time:1,observer:q.observer,view:q.view,
                            privacy:q.observer.kind==="omniscient"?"private_omniscient":q.observer.kind==="character"?"private_character":"player_visible",
                            status:"supported",total:rows.length,rows,next_cursor:null,unsupported:[]};
                    }
                    case "close": return {};
                    default: throw Error("Unexpected " + command.op);
                }
            }};
            const controller = new Controller(gateway);
            const v2 = new V2PlayController(gateway, () => controller.refresh());
            controller.subscribe(() => {
                const s=controller.get(), selected=controller.selected(), play=s.playV2;
                v2.selectedContextChanged(selected && play ? {session:selected.id,scope:selected.scope,revision:play.revision,
                    player:play.player.observer,view:s.view,observer:s.view==="play"||s.observer==="player"?{kind:"player"}:
                    s.observer==="omniscient"?{kind:"omniscient"}:{kind:"character",id:s.observer},persistent:true,
                    pending:!!s.pending,blocked:false,playMode:s.playMode,inputKind:s.inputKind,action:s.action,fakeMode:s.fakeMode}:null);
            });
            createRoot(document.getElementById("root")).render(<App controller={controller} v2={v2}/>);
            window.fixture={a,b,actor,calls,controller,holdNext:()=>hold=true,hasHeld:()=>!!held,
                release:()=>{held();held=null;},invalidNext:()=>invalid=true};
            void controller.start();
        `,
    },
    bundle: true,
    jsx: "automatic",
    write: false,
});

const browser = await chromium.launch(await ownedChromiumOptions(chromium));
try {
    for (const width of [1280, 390]) {
        const page = await browser.newPage({
            viewport: { width, height: 900 },
        });
        page.setDefaultTimeout(8000);
        const errors = [];
        page.on("pageerror", (error) => errors.push(error));
        await page.route("**/*", (route) =>
            route.request().url() === "https://locallore.test/"
                ? route.fulfill({
                      contentType: "text/html",
                      body: '<div id="root"></div>',
                  })
                : route.abort(),
        );
        await page.goto("https://locallore.test/");
        await page.addScriptTag({ content: bundled.outputFiles[0].text });
        const rosterCalls = () =>
            page.evaluate(() =>
                window.fixture.calls.filter(
                    (c) =>
                        c.op === "inspection_query" &&
                        c.query.view === "profiles",
                ),
            );
        const mainLens = page.getByLabel("Inspection lens", { exact: true });
        const traceLens = page.getByLabel("Trace inspection lens", {
            exact: true,
        });
        const optionValues = (locator) =>
            locator
                .locator("option")
                .evaluateAll((options) =>
                    options.map((option) => option.value),
                );
        await page.waitForFunction(
            () => window.fixture.controller.get().playV2?.domain_version === 1,
        );
        assert.equal((await rosterCalls()).length, 0);
        await page
            .getByRole("button", { name: "Story Lab · spoilers" })
            .click();
        await page
            .getByRole("button", { name: "I understand; reveal spoilers" })
            .click();
        await mainLens
            .locator("option", { hasText: "Same name" })
            .first()
            .waitFor({ state: "attached" });
        const ids = await page.evaluate(() => [
            window.fixture.actor("a", 1),
            window.fixture.actor("a", 2),
        ]);
        assert.deepEqual(await optionValues(mainLens), [
            "omniscient",
            "player",
            ...ids,
        ]);
        await page
            .getByRole("button", { name: "Turn debugger", exact: true })
            .click();
        await traceLens
            .locator("option", { hasText: "Same name" })
            .first()
            .waitFor({ state: "attached" });
        assert.deepEqual(
            await optionValues(traceLens),
            await optionValues(mainLens),
        );
        assert.equal((await rosterCalls()).length, 1);
        await mainLens.selectOption(ids[0]);
        await page.waitForFunction(
            (id) =>
                window.fixture.calls.some(
                    (c) =>
                        c.op === "inspection_query" &&
                        c.query.view === "history" &&
                        c.query.observer.id === id,
                ),
            ids[0],
        );
        assert.equal(await traceLens.inputValue(), ids[0]);
        const history = page.getByRole("region", {
            name: "Accepted scoped history",
        });
        await history.getByText(/^Event 1 ·/).waitFor();
        await traceLens.selectOption(ids[1]);
        await page.waitForFunction(
            (id) =>
                window.fixture.calls.some(
                    (c) =>
                        c.op === "inspection_query" &&
                        c.query.view === "history" &&
                        c.query.observer.id === id,
                ),
            ids[1],
        );
        assert.equal(await mainLens.inputValue(), ids[1]);
        await history
            .getByText("No permitted rows at this boundary.")
            .waitFor();
        assert.equal(await history.getByText(/^Event 1 ·/).count(), 0);
        assert.equal((await rosterCalls()).length, 1);
        await page.evaluate(() => window.fixture.holdNext());
        await page
            .getByRole("button", { name: /Second creator title/ })
            .first()
            .click();
        await page.waitForFunction(() => window.fixture.hasHeld());
        assert.deepEqual(await optionValues(mainLens), [
            "omniscient",
            "player",
        ]);
        assert.equal(await mainLens.inputValue(), "player");
        await page
            .getByRole("button", { name: /First creator title/ })
            .first()
            .click();
        await mainLens
            .locator("option", { hasText: "Same name" })
            .first()
            .waitFor({ state: "attached" });
        await page.evaluate(() => window.fixture.release());
        await page.waitForFunction(() => !window.fixture.hasHeld());
        assert.deepEqual(await optionValues(mainLens), [
            "omniscient",
            "player",
            ...ids,
        ]);
        await page.getByRole("button", { name: "Play", exact: true }).click();
        assert.equal(await mainLens.count(), 0);
        assert.equal(await traceLens.count(), 0);
        assert.equal(
            await page.evaluate(
                () => window.fixture.controller.get().labActorRoster,
            ),
            null,
        );
        await page.evaluate(() => window.fixture.invalidNext());
        await page
            .getByRole("button", { name: "Story Lab · spoilers" })
            .click();
        await page
            .getByRole("button", { name: "I understand; reveal spoilers" })
            .click();
        await page.getByRole("button", { name: "Retry cast read" }).waitFor();
        assert.deepEqual(await optionValues(mainLens), [
            "omniscient",
            "player",
        ]);
        await page.getByRole("button", { name: "Retry cast read" }).click();
        await mainLens
            .locator("option", { hasText: "Same name" })
            .first()
            .waitFor({ state: "attached" });
        assert.deepEqual(await optionValues(mainLens), [
            "omniscient",
            "player",
            ...ids,
        ]);
        await page
            .getByRole("button", { name: /Second creator title/ })
            .first()
            .click();
        await mainLens
            .locator("option", { hasText: "Different cast" })
            .waitFor({ state: "attached" });
        const secondId = await page.evaluate(() =>
            window.fixture.actor("b", 1),
        );
        assert.deepEqual(await optionValues(mainLens), [
            "omniscient",
            "player",
            secondId,
        ]);
        await page.getByRole("button", { name: "Play", exact: true }).click();
        await page.evaluate(() => window.fixture.holdNext());
        await page
            .getByRole("button", { name: "Story Lab · spoilers" })
            .click();
        await page
            .getByRole("button", { name: "I understand; reveal spoilers" })
            .click();
        await page.waitForFunction(() => window.fixture.hasHeld());
        await page.getByRole("button", { name: "Play", exact: true }).click();
        await page.evaluate(async () => {
            window.fixture.release();
            await new Promise((resolve) => setTimeout(resolve, 0));
        });
        assert.equal(await mainLens.count(), 0);
        assert.equal(await traceLens.count(), 0);
        assert.equal(
            await page.evaluate(
                () => window.fixture.controller.get().labActorRoster,
            ),
            null,
        );
        assert.equal(
            await page.evaluate(() =>
                window.fixture.calls.some((c) =>
                    ["prepare", "commit", "free_text"].includes(c.op),
                ),
            ),
            false,
        );
        assert.deepEqual(errors, []);
        await page.close();
        console.log(
            `Creator Lab roster mounted at ${width}px: consent, matching selectors, scoped history, stale reply, Play exit, invalid reply and retry passed.`,
        );
    }
} finally {
    await browser.close();
}
