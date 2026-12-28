import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import { build } from "esbuild";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { ownedChromiumOptions } from "./owned-chromium.mjs";

// Production panel, controller and strict decoders, synthetic observer-scoped IPC.
const bundle = await build({
    stdin: {
        resolveDir: fileURLToPath(new URL(".", import.meta.url)),
        loader: "tsx",
        contents: `
            import { createRoot } from "react-dom/client";
            import { MemoryInspectionController } from "./ui/memory-inspection-controller";
            import { MemoryInspectionPanel } from "./ui/MemoryInspectionPanel";
            let pending;
            const c = new MemoryInspectionController((...args) => {
                pending = window.invokeFixture(...args);
                return pending;
            });
            const root = createRoot(document.getElementById("root"));
            window.change = context => {
                c.contextChanged(context);
                root.render(<MemoryInspectionPanel inspection={c} context={context} />);
            };
            window.settled = () => pending;
        `,
    },
    bundle: true,
    jsx: "automatic",
    define: { "process.env.NODE_ENV": '"production"' },
    write: false,
});

const scope = { story: "test-story", branch: "corrected" };
const context = {
    session: "session-a",
    scope,
    expected_head: 4,
    player: "alex",
    observer: "alex",
    view: "lab",
    epoch: 1,
    persistent: true,
    domainVersion: 1,
    lab: true,
};
const parent = { story: scope.story, branch: "original" };
const packet = {
    kind: "packet",
    index: 0,
    version: 2,
    method: "deterministic-event-extractive-v2",
    from_exclusive: 0,
    through_revision: 3,
    receipt_count: 3,
    closure: { kind: "open_tail" },
    entry_count: 3,
    source_event_count: 3,
};
const source = { scope: parent, sequence: 1 };
const binding = "3".repeat(64);
const snapshot = {
    version: 1,
    session: context.session,
    scope,
    head: 4,
    observer: "alex",
    privacy: "player_visible",
    binding,
};
const header = {
    ...snapshot,
    kind: "memory_inspection",
    coverage: {
        status: "verified",
        verified_head: 4,
        covered_through: 3,
        raw_delta_after: 3,
        fallback: null,
    },
};
const observed = (scope, sequence, origin, outcome) => ({
    kind: "entry",
    packet_index: 0,
    index: sequence - 1,
    value: {
        class: "observation",
        origin,
        source: { scope, sequence },
        event: {
            version: 1,
            scope,
            sequence,
            turn: "t" + sequence,
            rules: "fantasy_v1",
            seed: "synthetic",
            story_time: 5,
            participants: ["alex", "mira"],
            witnesses: ["alex"],
            outcome,
        },
    },
});
const rows = [
    observed(parent, 1, "statement", {
        effect: "said",
        speaker: "mira",
        text: "<img> the quay is open",
        audience: ["alex"],
        source: 1,
    }),
    observed(scope, 2, "belief", {
        effect: "believed",
        believer: "alex",
        proposition: "Nobody saw the boat.",
        source_claim: null,
        source: { kind: "event", value: 1 },
        confidence: "uncertain",
    }),
    observed(scope, 3, "canonical_observation", {
        effect: "given",
        from: "mira",
        to: "alex",
        item: "coin",
        quantity: 2,
    }),
];
const browser = await chromium.launch(await ownedChromiumOptions(chromium));
try {
    for (const width of [1280, 390]) {
        const page = await browser.newPage({
            viewport: { width, height: 860 },
        });
        page.setDefaultTimeout(5000);
        await page.route("**/*", (route) =>
            route.fulfill({
                contentType: "text/html",
                body: '<div id="root"></div>',
            }),
        );
        await page.goto("https://locallore.invalid/");
        await page.addStyleTag({
            content: await readFile(new URL("./ui/style.css", import.meta.url), "utf8"),
        });
        await page.addScriptTag({ content: bundle.outputFiles[0].text });
        const calls = [];
        let holdSource;
        let wrongObserver = false;
        let corrected = false;
        let duplicate = false;
        let incompleteSources = false;
        let onlyOtherBranch = false;
        let clock = false;
        // The next request confirms that the host boundary was reached before
        // the test moves the keyboard focus or retires the observer.
        function pauseNextSource() {
            let started, release;
            const pending = new Promise(resolve => { started = resolve; });
            const resume = new Promise(resolve => { release = resolve; });
            holdSource = async () => {
                started();
                await resume;
            };
            return { pending, release };
        }
        await page.exposeFunction("invokeFixture", async (command, args) => {
            assert.equal(command, "memory_inspection");
            const query = JSON.parse(args.request);
            calls.push(query);
            const now = {
                ...header,
                binding: corrected ? "d".repeat(64) : binding,
            };
            const visible = structuredClone(rows);
            if (corrected)
                visible[0].value.event.outcome.text =
                    "A corrected recorded line.";
            // One turn straddles a page; its ID is also used in the parent scope.
            visible[1].value.event.turn = "t1";
            visible[2].value.event.turn = "t1";
            if (duplicate) {
                visible[2] = structuredClone(visible[0]);
                visible[2].index = 2;
            }
            if (wrongObserver) visible[0].value.event.witnesses = ["mira"];
            if (clock) {
                visible[1].value = {
                    class: "observed_time_span",
                    from: 8,
                    to: 10,
                    source_events: [
                        { scope, sequence: 2 },
                        { scope, sequence: 3 },
                    ],
                };
            }
            if (args.action === "packets")
                return {
                    ...now,
                    view: "packets",
                    packet_index: null,
                    total: 1,
                    rows: [
                        {
                            ...packet,
                            receipt_count: 2,
                            entry_count: clock ? 2 : 3,
                            source_event_count: incompleteSources ? 4 : 3,
                        },
                    ],
                    next_cursor: null,
                };
            if (args.action === "entries")
                return {
                    ...now,
                    view: "entries",
                    packet_index: 0,
                    total: clock ? 2 : 3,
                    rows: query.cursor ? visible.slice(2) : visible.slice(0, 2),
                    next_cursor:
                        query.cursor || clock
                            ? null
                            : "mp1:2:" + "b".repeat(64),
                };
            assert.equal(args.action, "source");
            const result = {
                kind: "memory_source",
                ...snapshot,
                binding: now.binding,
                packet_index: 0,
                source,
                matched: true,
                page: {
                    version: 2,
                    scope,
                    head: 4,
                    revision: 3,
                    story_time: 5,
                    observer: { kind: "player" },
                    view: "history",
                    privacy: "player_visible",
                    status: "supported",
                    total: 1,
                    next_cursor: null,
                    unsupported: [],
                    rows: [
                        {
                            kind: "event",
                            key: "event-original-1",
                            event: {
                                sequence: 1,
                                scope: parent,
                                turn: "t1",
                                story_time: 5,
                                participants: ["alex", "mira"],
                                witnesses: ["alex"],
                                consequence: visible[0].value.event.outcome,
                            },
                            origin: "recorded_observation",
                        },
                    ],
                },
            };
            // The bounded history search may include a sibling-scope event
            // with the same sequence. Only the parent event is the citation.
            const other = structuredClone(result.page.rows[0]);
            other.key = "event-corrected-1";
            other.event.scope = scope;
            other.event.consequence.text = "Different timeline, same sequence.";
            if (onlyOtherBranch) result.page.rows = [other];
            else result.page.rows.unshift(other);
            result.page.total = result.page.rows.length;
            if (holdSource) {
                const pause = holdSource;
                holdSource = undefined;
                await pause();
            }
            return result;
        });
        await page.evaluate((ctx) => window.change(ctx), context);
        const click = (name) =>
            page.getByRole("button", { name }).first().click();
        const read = async () => {
            await click("Read packets / refresh");
            await click("Read packet 1 entries");
            await page
                .locator('[aria-label="Extractive packet entries"]')
                .waitFor();
        };
        await read();
        const recap = page.locator("details.actor-recap");
        const range = page.locator("details.memory-range");
        const rangeHeader = range.locator("summary");
        assert.equal(
            await range.count(),
            1,
            "one bounded revision recap on the checked packet",
        );
        await rangeHeader.click();
        assert.match(await rangeHeader.innerText(), /1.*3.*Partial/);
        assert.match(await range.innerText(), /2 of 3/);
        assert.match(await range.innerText(), /Later revisions through 4/);
        assert.equal(await range.locator("img").count(), 0);
        assert.equal(
            await range.locator("section").count(),
            2,
            "same turn ID on different branches stays separate",
        );
        assert.equal(await recap.count(), 1, "rendered the player-only recap");
        await recap.locator("summary").click();
        assert.equal(calls.length, 2, "grouping does not initiate IPC");
        const first = await recap.innerText();
        assert.match(first, /Player-visible/);
        assert.match(first, /2 of 3/);
        assert.match(first, /revision 3 of 4/);
        const actor = (id) =>
            recap.getByRole("region", { name: "Recorded activity for " + id });
        const alex = await actor("alex").innerText(),
            mira = await actor("mira").innerText();
        assert.doesNotMatch(alex, /quay is open/);
        assert.doesNotMatch(mira, /Nobody saw/);
        assert.match(mira, /Statement/);
        assert.match(alex, /Belief/);
        assert.match(first, /original.*event 1/);
        assert.match(first, /Statement.*<img> the quay is open/);
        assert.match(first, /Belief.*uncertain.*Nobody saw the boat/);
        assert.equal(await recap.locator("img").count(), 0);
        assert(
            await recap.evaluate(
                (node) => node.scrollWidth <= node.clientWidth + 1,
            ),
        );
        await click("Next entry page");
        await recap.getByText(/Gave 2/).waitFor();
        const next = await recap.innerText();
        assert.doesNotMatch(next, /quay is open|Nobody saw/);
        assert.match(next, /Received 2/);
        assert.match(await actor("alex").innerText(), /Received 2/);
        assert.match(await actor("mira").innerText(), /Gave 2/);
        assert.match(next, /1 of 3/);
        const complete = await range.innerText();
        assert.match(complete, /All packet entries/);
        assert.match(complete, /3 of 3/);
        assert.match(complete, /mira gave alex/);
        assert.match(complete, /mira said/);
        assert.match(complete, /alex held a belief .*uncertain/);
        assert.equal(await range.locator("section").count(), 2);
        assert.equal(
            await range.locator("section").last().getByRole("button").count(),
            2,
        );
        assert.equal(
            calls.length,
            3,
            "opened recap never follows a cursor by itself",
        );
        // First-page citation while currently reading page two.
        const rangeCitation = range.getByRole("button", { name: /original.*event 1/ });
        await rangeCitation.focus();
        await rangeCitation.press("Enter");
        const evidence = page.locator(
            '[aria-label="Actual shared history source"]',
        );
        await evidence.waitFor();
        const heading = evidence.getByRole("heading", { name: "Original scope and event" });
        assert.ok(
            await heading.evaluate(node => document.activeElement === node),
            "keyboard citation should land on the original source",
        );
        assert.ok(await heading.evaluate(node => {
            const box = node.getBoundingClientRect();
            return box.top >= 0 && box.bottom <= innerHeight;
        }));
        assert.match(
            await evidence.innerText(),
            /Recorded statement by mira:.*the quay is open/,
        );
        assert.doesNotMatch(await evidence.innerText(), /Different timeline/);
        const extra = evidence.locator("details");
        await page.keyboard.press("Tab");
        assert.equal(await evidence.locator("pre").first().evaluate(node => document.activeElement === node), true);
        await extra.locator("summary").click();
        assert.match(
            await extra.innerText(),
            /Different timeline, same sequence/,
        );
        assert.doesNotMatch(await extra.innerText(), /the quay is open/);
        assert.equal(await evidence.locator("img").count(), 0);
        assert.deepEqual(calls.at(-1).source, source);
        assert.equal(calls.at(-1).binding, binding);
        assert.match(await recap.innerText(), /quay is open/);
        await click("Next entry page");
        await recap.getByText(/Gave 2/).waitFor();
        assert.equal(
            calls.length,
            4,
            "returning to an already-opened page stays local",
        );
        await read();
        await recap.locator("summary").click();
        await recap.getByRole("button", { name: /original.*event 1/ }).click();
        assert.deepEqual(calls.at(-1).source, source);
        assert.equal(calls.at(-1).binding, binding);
        assert.deepEqual(calls.at(-1).observer, { kind: "player" });
        await evidence.waitFor();
        assert.equal(await heading.evaluate(node => document.activeElement === node), true);
        assert.doesNotMatch(await evidence.innerText(), /Different timeline/);
        assert.equal(
            calls.length,
            7,
            "only explicit page reads and two citations were dispatched",
        );
        // A pending read must not pull focus back from an intentional move.
        const waiting = pauseNextSource();
        const entrySource = page.getByRole("button", { name: /^Read source .*event 1/ }).first();
        await entrySource.press("Enter");
        await waiting.pending;
        assert.equal(await evidence.count(), 0);
        await rangeHeader.focus();
        waiting.release();
        await evidence.waitFor();
        assert.equal(await rangeHeader.evaluate(node => document.activeElement === node), true);
        await entrySource.press("Enter");
        await evidence.waitFor();
        assert.equal(await heading.evaluate(node => document.activeElement === node), true);
        corrected = true;
        await read();
        await recap.locator("summary").click();
        const revised = await recap.innerText();
        assert.doesNotMatch(revised, /the quay is open/);
        assert.match(revised, /corrected recorded line/);
        await rangeHeader.click();
        assert.doesNotMatch(await range.innerText(), /quay is open|gave alex/);
        assert.match(await range.innerText(), /corrected recorded line/);
        assert.match(await rangeHeader.innerText(), /Partial/);
        assert.equal(await evidence.count(), 0);
        await range.getByRole("button", { name: /original.*event 1/ }).click();
        await evidence.waitFor();
        assert.equal(await heading.evaluate(node => document.activeElement === node), true);
        assert.equal(calls.at(-1).binding, "d".repeat(64));
        assert.match(await evidence.innerText(), /corrected recorded line/);
        assert.doesNotMatch(
            await evidence.innerText(),
            /quay is open|Different timeline/,
        );
        duplicate = true;
        await click("Next entry page");
        await page.getByRole("alert").waitFor();
        assert.equal(await range.count(), 0);
        assert.equal(await recap.count(), 0);
        duplicate = false;
        incompleteSources = true;
        await read();
        await click("Next entry page");
        await page.getByRole("alert").waitFor();
        assert.equal(
            await range.count(),
            0,
            "complete pages must match the packet's original event count",
        );
        incompleteSources = false;
        clock = true;
        await read();
        await rangeHeader.click();
        assert.match(
            await range.innerText(),
            /Observed time advanced from 8 to 10/,
        );
        assert.equal(
            await range.getByRole("button").count(),
            3,
            "both sources survive time-span compression",
        );
        clock = false;
        wrongObserver = true;
        await click("Read packets / refresh");
        await click("Read packet 1 entries");
        await page.getByRole("alert").waitFor();
        assert.equal(await recap.count(), 0);
        wrongObserver = false;
        corrected = false;
        onlyOtherBranch = true;
        await read();
        await rangeHeader.click();
        await range.getByRole("button", { name: /original.*event 1/ }).click();
        await page.getByRole("alert").waitFor();
        assert.equal(
            await evidence.count(),
            0,
            "another branch cannot supply a citation",
        );
        assert.equal(await range.count(), 0);
        onlyOtherBranch = false;
        await read();
        await recap.locator("summary").click();
        const retiredRead = pauseNextSource();
        await recap.getByRole("button", { name: /original.*event 1/ }).click();
        await retiredRead.pending;
        await page.evaluate(
            (ctx) => window.change({ ...ctx, observer: "mira", lab: false }),
            context,
        );
        await recap.waitFor({ state: "detached" });
        assert.equal(await range.count(), 0);
        retiredRead.release();
        await page.evaluate(async () => {
            await window.settled();
            await new Promise((done) => requestAnimationFrame(done));
        });
        assert.doesNotMatch(
            await page.locator("body").innerText(),
            /the quay is open|Nobody saw the boat|Different timeline/,
        );
        await page.close();
        console.log(
            "PASS: exact citations, keyboard focus, delayed navigation and retired observer at",
            width,
        );
    }
} finally {
    await browser.close();
}
