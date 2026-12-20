// Mounted scoped-history panel with checked synthetic Host rows. This verifies
// rendering and unchanged native read routing, not native event eligibility.
import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";
import { chromium } from "playwright";
import { ownedChromiumOptions } from "./owned-chromium.mjs";

const statement =
    "The lantern is missing.\n" +
    "Long recorded wording ".repeat(20) +
    "unbroken".repeat(45);
const deadline = "18446744073709551615";
const outcomes = [
    { effect: "given", item: "rope", from: "player", to: "mira", quantity: 2 },
    {
        effect: "consumed",
        item: "potion",
        actor: "player",
        healed: "sprained wrist",
    },
    {
        effect: "ability_used",
        actor: "player",
        ability: "healing light",
        cost: 2,
    },
    {
        effect: "learned",
        actor: "player",
        ability: "read tide charts",
        rank: 3,
    },
    { effect: "moved", actor: "player", from: "quay", to: "watchtower" },
    {
        effect: "said",
        speaker: "mira",
        text: statement,
        audience: ["player"],
        source: 6,
    },
    {
        effect: "believed",
        believer: "player",
        proposition: "The lantern is missing.",
        source_claim: 6,
        source: { kind: "event", value: 6 },
        confidence: "suspected",
    },
    { effect: "discovered", actor: "player", fact: "empty-lantern-hook" },
    {
        effect: "promised",
        id: "return-rope",
        commitment: {
            from: "mira",
            to: "player",
            terms: "Return the rope at the next watch.\nKeep both ends dry.",
            deadline,
            source: { kind: "event", value: 9 },
            return_item: "rope",
            completed_by: null,
        },
    },
    { effect: "promise_completed", id: "return-rope", return_event: 10 },
    { effect: "time_advanced", from: 100, to: 102 },
    {
        effect: "believed",
        believer: "player",
        proposition: "The tide will turn.",
        source_claim: null,
        source: { kind: "seed", value: "lantern-seed" },
        confidence: "uncertain",
    },
    { effect: "consumed", item: "bread", actor: "player", healed: null },
];
const titles = [
    "Item given",
    "Item consumed",
    "Ability used",
    "Ability learned",
    "Movement recorded",
    "Recorded statement",
    "Recorded belief",
    "Discovery recorded",
    "Promise recorded",
    "Commitment completed",
    "Story time advanced",
    "Recorded belief",
    "Item consumed",
];
const scope = { story: "event-evidence-synthetic", branch: "main" };
const bundle = await build({
    stdin: {
        resolveDir: fileURLToPath(new URL(".", import.meta.url)),
        loader: "tsx",
        contents: `
            import {createRoot} from "react-dom/client";
            import {V2PlayPanel} from "./ui/V2PlayPanel";
            import {V2PlayController} from "./ui/v2-play-controller";
            const effects=${JSON.stringify(outcomes)};
            const scope=${JSON.stringify(scope)};
            const head=effects.length;
            const snapshot={version:2,domain_version:2,scope,revision:head,rules:"fantasy_v1",inventory:{},
              player:{observer:"player",self_state:{name:"Rowan",location:"watchtower",alive:true,energy:8,abilities:{},attributes:{},injuries:[],affiliations:[],goals:[]}}};
            const events=effects.map((consequence,index)=>({kind:"event",key:"event-"+(index+1),origin:"recorded_observation",
                event:{sequence:index+1,scope,turn:"turn-"+(index+1),story_time:100,participants:["player","mira"],witnesses:["player","mira"],consequence}}));
            const calls=[];
            const gateway={async call(command){
                calls.push(structuredClone(command));
                if(command.op==="play_snapshot_v2")return snapshot;
                if(command.op!=="inspection_query")throw Error("Unexpected "+command.op);
                const q=command.query;
                const selected=/^"sequence":(\\d+),$/.exec(q.search);
                const rows=q.view==="history"?selected?events.filter(row=>row.event.sequence===Number(selected[1])):events:[];
                return {version:2,scope,head,revision:q.at_revision??head,story_time:102,observer:q.observer,view:q.view,
                    privacy:"player_visible",status:"supported",total:rows.length,rows,next_cursor:null,unsupported:[]};
            }};
            const controller=new V2PlayController(gateway,async()=>{});
            controller.selectedContextChanged({session:"session-evidence",scope,revision:head,player:"player",view:"play",
                observer:{kind:"player"},persistent:true,pending:false,blocked:false,playMode:"fixture",inputKind:"action",action:"give",fakeMode:"accepted"});
            window.fixture={calls,controller};
            createRoot(document.getElementById("root")).render(<V2PlayPanel controller={controller}/>);
        `,
    },
    bundle: true,
    jsx: "automatic",
    write: false,
});
const css = await readFile(new URL("ui/style.css", import.meta.url), "utf8");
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
                      body: '<meta name="viewport" content="width=device-width, initial-scale=1"><div id="root"></div>',
                  })
                : route.abort(),
        );
        await page.goto("https://locallore.test/");
        await page.addStyleTag({ content: css });
        await page.addScriptTag({ content: bundle.outputFiles[0].text });
        const history = page.getByRole("region", {
            name: "Accepted scoped history",
        });
        const rows = history.locator('li[data-native-kind="event"]');
        await rows.last().waitFor();
        assert.equal(await rows.count(), outcomes.length);
        const callsBefore = await page.evaluate(
            () => window.fixture.calls.length,
        );
        for (const [index, title] of titles.entries()) {
            const row = rows.nth(index);
            const evidence = row.getByRole("group", {
                name: "Recorded consequence",
            });
            await evidence.getByText(title, { exact: true }).waitFor();
            await row.getByText(new RegExp(`^Event ${index + 1} ·`)).waitFor();
            assert.match(
                await row.innerText(),
                new RegExp(`Turn turn-${index + 1}`),
            );
            assert.match(
                await row.innerText(),
                /Participants: player, mira · witnesses: player, mira/,
            );
            assert.equal(await evidence.locator("pre").isVisible(), false);
            const bounds = await evidence
                .locator("dl")
                .evaluate((el) => ({
                    client: el.clientWidth,
                    scroll: el.scrollWidth,
                }));
            assert(
                bounds.client > 0 && bounds.scroll <= bounds.client + 1,
                JSON.stringify({ width, title, ...bounds }),
            );
            const summary = evidence.getByText(
                "Exact shared consequence record",
                { exact: true },
            );
            await summary.focus();
            await summary.press("Enter");
            const pre = evidence.locator("pre");
            await pre.waitFor();
            assert.deepEqual(
                JSON.parse(await pre.innerText()),
                outcomes[index],
            );
            await summary.press("Enter");
            assert.equal(await pre.isVisible(), false);
        }
        const terms = rows
            .nth(8)
            .getByRole("group", { name: "Recorded consequence" });
        await terms.getByText(deadline, { exact: true }).waitFor();
        assert.match(
            await terms.innerText(),
            /Completion in this record\s+None recorded/,
        );
        assert.match(
            await rows.nth(5).innerText(),
            /Recorded statement\s+Speaker\s+mira/,
        );
        assert.match(
            await rows.nth(6).innerText(),
            /Recorded belief\s+Believer\s+player/,
        );
        assert.match(await rows.nth(6).innerText(), /Confidence\s+suspected/);
        assert.match(
            await rows.nth(11).innerText(),
            /Recorded evidence\s+Seed lantern-seed/,
        );
        // Opening exact evidence is passive. The original source link still
        // addresses the same scoped event through the existing inspector.
        assert.equal(
            await page.evaluate(() => window.fixture.calls.length),
            callsBefore,
        );
        await rows
            .nth(8)
            .getByRole("button", { name: /event 9$/ })
            .click();
        await page.waitForFunction(
            () => window.fixture.controller.get().sourceMatched === true,
        );
        const calls = await page.evaluate(() => window.fixture.calls);
        assert.equal(calls.at(-1).query.search, '"sequence":9,');
        assert.deepEqual(calls.at(-1).query.observer, { kind: "player" });
        assert(
            calls.every(
                (call) =>
                    call.op === "play_snapshot_v2" ||
                    call.op === "inspection_query",
            ),
        );
        assert.deepEqual(errors, []);
        await page.close();
        console.log(
            `Scoped event evidence at ${width}px: ${outcomes.length} recorded outcomes, exact expandable records and existing source navigation passed.`,
        );
    }
} finally {
    await browser.close();
}
