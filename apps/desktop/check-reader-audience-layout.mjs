import assert from "node:assert/strict";
import { readFile, readdir } from "node:fs/promises";
import { fileURLToPath } from "node:url";
import { build } from "esbuild";
import { chromium } from "playwright";
import { ownedChromiumOptions } from "./owned-chromium.mjs";

// Match build.mjs: base styles first, then the sorted production sheets.
const ui = new URL("./ui/", import.meta.url);
const sheets = (await readdir(ui))
    .filter((file) => file.endsWith(".css") && file !== "style.css")
    .sort();
const css = await Promise.all(
    ["style.css", ...sheets].map((file) => readFile(new URL(file, ui), "utf8")),
);

// Exercise the real reader and composer with a synthetic two-speaker River header.
const bundle = await build({
    stdin: {
        resolveDir: fileURLToPath(ui),
        loader: "tsx",
        contents: `
            import { createRoot } from "react-dom/client";
            import { StoryReader, StoryComposer } from "./StoryReader";
            import { EarlierExchangeContext, HandoffReplies, LatestExchangeLink } from "./AuthoredStoryRecord";
            import { createRef, useState } from "react";
            import { AuthoredResponse, AuthoredTurnControls } from "./AuthoredResponse";
            import { needsAudienceCheck, useNamedAudience } from "./useNamedAudience";
            const fern = {id: "fern", name: "Fern Vale"};
            const sol = {id: "sol", name: "Sol Fen"};
            window.checkAudience = (draft, alone) => needsAudienceCheck(draft, alone ? [fern] : [fern, sol]);
            const feed = createRef();
            const root = createRoot(document.querySelector("main"));
            const composer = createRef();
            function HandoffFixture({ prompt, title = "Account reported", listeners = [], revision = 9,
                source = 8, detail = prompt, actor = sol, agreement, transcript, present, cast }) {
                const [draft, setDraft] = useState("");
                const latest = { actor: sol, before: 6, after: 9, eventIds: [7, 8, 9], input: "Which handoff?",
                    reply: true, listenerIds: ["sol"], response: prompt,
                    creator: {source: 8, gameplay: [{
                        kind: "lead", title, detail, source, agreement
                    }]} };
                const history = transcript ?? {actor, exchanges: [latest]};
                return <EarlierExchangeContext.Provider value={{ history }}>
                    <StoryReader className="authored-reader" historyRef={feed} composer={
                    <StoryComposer draft={draft} draftRef={composer} onDraftChange={setDraft}
                        onSend={() => {window.sent = draft;}}
                        status={<div className="reader-navigation authored-reader-navigation">
                            <HandoffReplies revision={revision} listeners={listeners} draft={draft} present={present} cast={cast}
                                onChoose={text => {setDraft(text); composer.current?.focus();}} />
                            <button type="button">Compare accounts</button>
                        </div>} />
                    }><p>{prompt}</p></StoryReader>
                </EarlierExchangeContext.Provider>;
            }
            window.showChoices = (props) => root.render(<HandoffFixture {...props}/>);
            window.showAccount = (source, title = "Work account", receipts = [], comparison) => {
                const accounts = Array.isArray(source) ? source : [source];
                const earlier = receipts.map(({ input, response, gameplay, actor = fern, listeners = ["fern", "sol"] }, i) => {
                    const event = 14 + 3 * i;
                    return {actor, listenerIds: listeners, input, response, reply: !!response, eventIds: [event - 1, event, event + 1],
                        after: event + 1, creator: {source: event, gameplay: [gameplay].flat().map(item => ({source:event, ...item}))}};
                });
                const before = 12 + 3 * earlier.length;
                const response = comparison?.response ?? "You told me that.";
                const latest = {
                    id: "turn", before, after: before + 3, actor: sol, listenerIds: ["sol", ...(comparison?.listeners ?? [])],
                    eventIds: [before + 1, before + 2, before + 3],
                    input: comparison?.input ?? "How do you know?", response, reply: true,
                    creator: { source: before + 2, notes: [], stats: [], gameplay: accounts.map((agreement, i) => ({
                        kind: "lead", title: i === accounts.length - 1 ? title : "Related account",
                        detail: response, source: before + 2, agreement,
                    })) },
                };
                const history = {
                    playerId: "you", participants: [fern, sol],
                    citedExchanges: [
                        {actor: sol, eventIds: [2], after: 2, input: 'Open scene: {"internal":"private"}'},
                        {actor: fern, listenerIds: ["fern", "sol"], eventIds: [4, 5, 6], after: 6,
                            input: "Please turn the swatch now.", creator: {gameplay: [{
                                source: 5, division: {step: "perform", speaker: "Fern Vale", answer: "I turned it left."},
                            }]}},
                    ],
                    exchanges: [
                        {actor: sol, listenerIds: comparison?.originalListeners ?? ["sol"], eventIds: [7, 8, 9], after: 9,
                            input: "Open scene: {}", interpretation: { original: "Pip said Fern turned the swatch right." },
                            creator: {gameplay: comparison?.originalEffects ?? []}},
                        {actor: sol, eventIds: [10, 11, 12], after: 12, input: "I believe Pip.",
                            creator: { gameplay: [{kind: "lead", title: "Player judgment", source: 11}] }},
                        ...earlier,
                        latest,
                    ],
                };
                if (comparison) {
                    window.showChoices({prompt: response, transcript: {...history, actor: sol}, revision: latest.after,
                        present: comparison.present, cast: comparison.cast, listeners: comparison.listeners});
                    return;
                }
                root.render(<EarlierExchangeContext.Provider value={{ history, open: boundary => window.opened = boundary }}>
                <StoryReader className="authored-reader" historyRef={feed} header={
                    <div className="reader-location authored-location">
                        <button className="reader-speaker-link reader-speaker-portrait">
                            <span className="reader-portrait">F</span>
                        </button>
                        <div>
                            <h1>When the River Runs Backwards</h1>
                            <p>Ribbon room · Original playthrough</p>
                            <div className="authored-cast-links">
                                <span>With Fern Vale</span>
                                <button>Who is here?</button>
                                <details className="creator-conversation-audience">
                                    <summary>Speak with Fern Vale privately</summary>
                                    <label>Reply from someone here <select><option>Fern Vale</option></select></label>
                                    <fieldset><legend>Also hear this turn</legend>
                                        <label><input type="checkbox"/>River witness</label>
                                    </fieldset>
                                </details>
                            </div>
                        </div>
                    </div>
                } composer={
                    <StoryComposer draft="Could we try another way?" onDraftChange={()=>{}} onSend={()=>{}}
                        status={<>
                            <div className="reader-model-line">Local dialogue ready</div>
                            {source !== null && <div className="reader-navigation authored-reader-navigation">
                                <LatestExchangeLink feed={feed} hidden={false} />
                            </div>}
                        </>}
                        suggestions={{choices: [{text: "Wait", disabled: false}], onUse: ()=>{}}}
                        tools={<span>Tools</span>}/>
                }>
                    {source !== null && (
                        <ol className="reader-transcript">
                            <li><div className="reader-turn-response"><button data-reader-source="3">Older link</button></div></li>
                            <li><AuthoredResponse
                                exchange={latest}
                                session={null} scope={{story: "river", branch: "main"}}
                                speaker={sol.name} title={{}} playerId="you" onOpenProfile={() => {}}
                            /></li>
                        </ol>
                    )}
                    {Array.from({length: 12}, (_, i) => <p key={i}>Earlier exchange {i}</p>)}
                </StoryReader>
                </EarlierExchangeContext.Provider>);
            };
            function NamedDraft() {
                const [draft, setDraft] = useState("Fern, give me a moment.");
                const audience = useNamedAudience(
                    {session:"river", scope:{}, revision:6}, fern, [fern, sol], [], draft, true, false
                );
                const label = audience.label ?? "To Fern Vale · private";
                return <StoryComposer draft={draft} onDraftChange={setDraft} label={label}
                    context={audience.checked || label !== "To Fern Vale · private" ? label : undefined}
                    status={<div className="reader-model-line">Local dialogue ready</div>}
                    onSend={() => {throw Error("Checking the audience sent the draft");}} />;
            }
            window.showReceipt = (long, earlier = false, named = false) => root.render(
                <StoryReader className="authored-reader" historyRef={feed} header={<h2>River</h2>}
                    composer={named ? <NamedDraft/> :
                        <StoryComposer draft="My draft" onDraftChange={() => {}} onSend={() => {}} />}>
                    <div style={{ height: "120vh" }}>Earlier turns</div>
                    <AuthoredTurnControls receipt={<div className="authored-turn-receipt">
                        <p className="authored-turn-source">Accepted events 4, 5, 6</p>
                        {long && <p style={{ height: "120vh" }}>Earlier dialogue</p>}
                        {earlier && <button>Inspect event</button>}
                    </div>}>
                        {earlier && <div style={{ height: "120vh" }}>Report details</div>}
                        <button>Compare</button>
                    </AuthoredTurnControls>
                    {earlier && <div style={{ height: "120vh" }}>Later turns</div>}
                </StoryReader>
            );
            window.showAccount(null);
        `,
    },
    jsx: "automatic",
    bundle: true,
    write: false,
});

const browser = await chromium.launch(await ownedChromiumOptions(chromium));
try {
    // A fork creates a save before its reader session opens. Exercise the
    // actual turn options and session controller with a synthetic saved turn.
    const options = await build({
        stdin: {
            resolveDir: fileURLToPath(ui),
            loader: "tsx",
            contents: `
                import { createRoot } from "react-dom/client";
                import { Controller } from "./controller";
                import { ForkController } from "./fork-controller";
                import { timelineContext } from "./timeline-controller";
                import { TurnTools } from "./TurnTools";
                const controller = new Controller({});
                const scope = {story: "reader", branch: "main"};
                const receipt = {
                    request: {scope, turn: "t1", expected_revision: 0, intent: {kind: "dialogue", value: {text: "Stay here."}}},
                    events: [{scope, turn: "t1", sequence: 1}],
                };
                const play = {scope, revision: 1, player: {observer: "player"}, receipts: [receipt]};
                const sessions = Array.from({length: 4}, (_, index) => ({
                    id: "session-" + index, revision: 1,
                    scope: index ? {...scope, branch: "other-" + index} : scope,
                }));
                Object.assign(controller.get(), {workspace: {persistent: true}, play, selectedId: sessions[0].id, sessions});
                window.calls = [];
                const fork = new ForkController(async (command, {input}) => {
                    window.calls.push(command);
                    if (command === "fork_boundaries") return {version: 2, scope, head: 1, boundaries: [0, 1]};
                    // Stop at the dispatch boundary without writing any story.
                    window.request = input;
                    throw Error("Busy");
                }, async () => {}, () => {});
                fork.contextChanged(timelineContext(controller));
                const root = createRoot(document.querySelector("main"));
                window.showTurn = (count) => {
                    controller.get().sessions = sessions.slice(0, count);
                    root.render(<TurnTools controller={controller} fork={fork} receipt={receipt}
                        play={play} disabled={false} narration="The boat stays." />);
                };
                window.showTurn(4);
            `,
        },
        jsx: "automatic",
        bundle: true,
        write: false,
    });
    const reader = await browser.newPage();
    await reader.route("**/*", (route) =>
        route.fulfill({ contentType: "text/html", body: "<main></main>" }),
    );
    await reader.goto("https://reader.invalid/");
    await reader.addScriptTag({ content: options.outputFiles[0].text });
    await reader.locator("summary").click();
    const edit = reader.getByRole("button", { name: "Edit turn" });
    const resume = reader.getByRole("button", { name: "Continue from here" });
    await edit.waitFor();
    assert.equal(
        await edit.isDisabled(),
        true,
        "full reader must protect the unsent revision",
    );
    assert.equal(await resume.isDisabled(), true);
    assert.match(
        await reader.locator(".reader-turn-tools").innerText(),
        /Settings.*Close session and keep save/s,
    );
    assert.deepEqual(await reader.evaluate(() => window.calls), []);
    await reader.evaluate(() => window.showTurn(3));
    await edit.click();
    await reader.locator("textarea").fill("Check the rope.");
    assert.equal(
        await reader
            .getByRole("button", { name: "Create timeline for edit" })
            .isEnabled(),
        true,
    );
    await resume.click();
    const create = reader.getByRole("button", {
        name: "Create alternate timeline",
    });
    await create.click();
    await reader.waitForFunction(() => window.request);
    assert.deepEqual(await reader.evaluate(() => window.calls), [
        "fork_boundaries",
        "fork_start",
    ]);
    assert.equal(await reader.evaluate(() => window.request.at_revision), 1);
    await reader.close();
    for (const [width, height] of [
        [1280, 900],
        [390, 844],
    ]) {
        const page = await browser.newPage({ viewport: { width, height } });
        await page.route("**/*", (route) =>
            route.fulfill({
                contentType: "text/html",
                body: `
                <div class="shell app shell-reading">
                    <aside class="shell-rail"></aside>
                    <div class="shell-main">
                        <header class="shell-header shell-reader-header">
                            <button class="shell-back"><span></span>Back to Library</button>
                            <div class="shell-header-tools">
                                <button class="shell-text-button shell-mobile-settings">Settings</button>
                            </div>
                        </header>
                        <main class="shell-content"></main>
                    </div>
                </div>
            `,
            }),
        );
        await page.goto("https://reader.invalid/");
        await page.addStyleTag({ content: css.join("\n") });
        await page.addScriptTag({ content: bundle.outputFiles[0].text });
        // Eli is away. Resolving an attempted relay before sending keeps
        // the private request out of an already-selected group.
        assert.deepEqual(await page.evaluate(() => [
            "Tell Eli what I corrected.",
            "Pass that correction on to Eli.",
            "Let Eli know what I just changed.",
            "Does Sol still believe the old story?",
            "Who heard the correction?",
            "Pass the drawing to me.",
        ].map(line => window.checkAudience(line))), [true, true, true, true, false, false]);
        assert.equal(await page.evaluate(() => window.checkAudience("Bo, tell Eli what I corrected.", true)), true);
        for (const line of [
            "Pass Bo’s correction on to Eli.",
            "Tell Pip what Bo Wren told you.",
            "Let Eli know what you heard from Bo.",
            "Forward the correction to Eli.",
            "Send the corrected account to Pip.",
            "Tell Eli I took it back.",
            "Tell Eli I took that back.",
            "Let Eli know I withdrew it.",
            "Tell Eli I retracted it.",
            "Pass Bo’s withdrawal on to Eli.",
            "Pass Bo’s reinstatement on to Eli.",
            "Tell Eli I took back my withdrawal.",
            "Tell Eli my correction stands again.",
            "Tell Eli which came first.",
            "Pass the timeline on to Eli.",
            "Please tell Eli the right order.",
            "Let Eli know which happened last.",
            "Don’t tell Eli which came first.",
            "“Tell Eli which came first.”",
            "Tell Eli which came first?",
            "If you told Eli what happened first, what would happen?",
        ]) {
            // Even when none of the names is present, never default to the group.
            assert.equal(await page.evaluate((draft) => window.checkAudience(draft), line), true, line);
        }
        assert.equal(await page.evaluate(() => window.checkAudience("Tell them my lunch order is ready.")), false);
        const summary = page.locator(".creator-conversation-audience summary");
        await summary.waitFor();
        for (const scale of [100, 150, 200]) {
            await page.locator(".shell").evaluate((el, scale) => {
                el.classList.remove("text-100", "text-150", "text-200");
                el.classList.add("text-" + scale);
                el.querySelector(".reader-header").scrollTop = 0;
            }, scale);
            const size = await page.evaluate(() => {
                const header = document.querySelector(".reader-header");
                const summary = header.querySelector("summary");
                const history = document.querySelector(".reader-history");
                const box = header.getBoundingClientRect();
                const label = summary.getBoundingClientRect();
                return {
                    top: label.top - box.top,
                    below: box.bottom - label.bottom,
                    font: parseFloat(getComputedStyle(summary).fontSize),
                    history: history.clientHeight,
                    overflow: header.scrollWidth - header.clientWidth,
                };
            });
            console.log(width, scale, size);
            assert.ok(
                size.top >= 0 && size.below >= 0,
                "show the complete audience before scrolling",
            );
            assert.equal(size.overflow, 0);
            assert.ok(
                size.history >= height / 4,
                "leave a quarter viewport for the transcript",
            );
            if (width === 390 && scale === 200) assert.ok(size.font >= 27);
            await summary.focus();
            await summary.press("Enter");
            for (const role of ["combobox", "checkbox"]) {
                await page.keyboard.press("Tab");
                const field = page.getByRole(role);
                assert.ok(
                    await field.evaluate((e) => e === document.activeElement),
                );
                await field.evaluate(
                    () =>
                        new Promise((resolve) =>
                            requestAnimationFrame(() => resolve()),
                        ),
                );
                assert.ok(
                    await field.evaluate((e) => {
                        const box = e.getBoundingClientRect();
                        const clip = e
                            .closest(".reader-header")
                            .getBoundingClientRect();
                        return (
                            box.top >= clip.top &&
                            box.bottom <= clip.bottom &&
                            box.left >= clip.left &&
                            box.right <= clip.right
                        );
                    }),
                    role + " fits in opened header",
                );
            }
            await page.keyboard.press("Shift+Tab");
            await page.keyboard.press("Shift+Tab");
            await page.keyboard.press("Enter");
            assert.equal(await page.locator("details[open]").count(), 0);
            assert.ok(
                await summary.evaluate((e) => e === document.activeElement),
            );
        }
        if (width === 1280) {
            // River can reopen on a committed first turn awaiting its reply.
            await page.setViewportSize({ width: 800, height: 600 });
            await page.locator(".reader-model-line").evaluate((line) => {
                const recovery = document.createElement("div");
                recovery.className = "reader-status authored-turn-recovery";
                recovery.innerHTML = `<span>Your turn is saved. The local reply is pending.</span>
                    <button>Retry local reply</button><button>Use the story response</button>`;
                line.after(recovery);
            });
            await page.keyboard.press("Shift+Tab");
            await page.keyboard.press("Tab");
            const transcript = page.locator(".reader-history");
            assert.ok(
                (await transcript.evaluate((el) => el.clientHeight)) >= 100,
                "keep the conversation readable at 200% during reply recovery",
            );
            assert.ok(
                await summary.evaluate((el) => {
                    const banner = el.closest(".reader-header").getBoundingClientRect();
                    const box = el.getBoundingClientRect();
                    return document.activeElement === el &&
                        box.top >= banner.top && box.bottom <= banner.bottom;
                }),
                "keyboard focus reveals the private audience",
            );
        }
        // The cited event can be the player's report or a response from a
        // group conversation. Both lead to the boundary of the original turn.
        const source = page.locator(".authored-account-source");
        const jump = page.locator(".reader-latest-source");
        await page.evaluate(() => window.showAccount(7));
        await source.waitFor();
        assert.equal(await source.innerText(), "Read your exchange with Sol Fen");
        await source.press("Enter");
        assert.equal(await page.evaluate(() => window.opened), 9);
        await page.evaluate(() => window.showAccount(5));
        await page.getByRole("button", { name: /Read your exchange with Fern Vale.*Also heard by Sol Fen/ }).waitFor();
        assert.ok(await source.evaluate(button => button.scrollWidth <= button.clientWidth + 1));
        await source.click();
        assert.equal(await page.evaluate(() => window.opened), 6);
        assert.ok(await jump.isVisible());
        await page.evaluate(() => window.showAccount(1));
        await source.waitFor({ state: "detached" });
        assert.ok(await jump.isHidden(), "a missing source cannot borrow an older reply’s link");
        await page.evaluate(() => window.showAccount(7));
        await source.waitFor();
        await page.evaluate(() => window.showAccount(undefined));
        await source.waitFor({ state: "detached" });
        assert.ok(await jump.isHidden(), "an older citation cannot explain the latest reply");
        assert.ok(await page.locator('[data-reader-source="3"]').isVisible());
        // Distinct accounts can come from a saved task, a retelling, or a
        // later decision. Keep the player's own words attached to their turn.
        await page.evaluate(() => window.showAccount([7, 8, 5, 10], "Judgment recalled"));
        const links = page.getByRole("group", { name: "Earlier exchanges" }).getByRole("button");
        await links.first().waitFor();
        assert.deepEqual(await links.evaluateAll(items => items.map(el => el.dataset.readerSource)), ["6", "9", "12"]);
        assert.match(await links.nth(0).innerText(), /Fern Vale.*I turned it left./s);
        assert.match(await links.nth(1).innerText(), /Pip said Fern turned the swatch right./);
        assert.match(await links.nth(2).innerText(), /Read your decision.*I believe Pip./s);
        assert.equal(await jump.innerText(), "Compare accounts");
        await jump.press("Enter");
        assert.ok(await links.first().evaluate(el => el === document.activeElement));
        await page.keyboard.press("Tab");
        await page.keyboard.press("Enter");
        assert.equal(await page.evaluate(() => window.opened), 9);
        await links.nth(2).click();
        assert.equal(await page.evaluate(() => window.opened), 12);
        assert.ok(await links.evaluateAll(items => items.every(el => el.scrollWidth <= el.clientWidth + 1)));
        await page.evaluate(() => window.showAccount([7, 8, 15, 99], "Player judgment"));
        await page.getByRole("button", { name: "Read linked exchange" }).waitFor();
        assert.equal(await links.count(), 1);
        await jump.click();
        assert.equal(await page.evaluate(() => window.opened), 9);
        await page.evaluate(() => window.showAccount([5, 7], "Accounts differ"));
        await page.getByRole("button", { name: "Compare accounts" }).waitFor();
        assert.equal(await links.count(), 2);
        await page.evaluate(() => window.showAccount([2], "Account reported"));
        await page.getByRole("button", {name: "Read your account", exact: true}).waitFor();
        assert.equal(await links.count(), 1, "an unrecoverable quotation keeps its link without leaking its wire text");
        // A recorded handoff, a report and a completed return have different
        // sources. Even an older citation cannot reveal a private return.
        const custody = [
            { input: "Please keep this.", gameplay: { kind: "entrusted", title: "Custody entrusted",
                detail: "Fern Vale took custody of the swatch." } },
            { input: "Pip says Fern handed it to him.", gameplay: { kind: "lead", title: "Account reported",
                detail: "A secondhand account." } },
            { input: "Can I have it back?", gameplay: { kind: "returned", title: "Custody returned",
                detail: "Fern Vale returned the reserved swatch." } },
            { input: "Keep it between us.", listeners: ["fern"], gameplay: { kind: "returned",
                title: "Custody returned", detail: "Fern Vale returned the reserved private key." } },
            { input: "Private handoff.", gameplay: { kind: "entrusted", title: "Custody entrusted",
                event_witness_ids: ["fern"], detail: "Fern Vale took custody of the private key." } },
        ];
        const showChain = (ids, receipts) => page.evaluate(
            ([ids, receipts]) => window.showAccount(ids, "Account reported", receipts), [ids, receipts],
        );
        await showChain([20, 17, 23, 26, 14], custody);
        await links.filter({ hasText: "Read the handoff" }).waitFor();
        assert.deepEqual(await links.evaluateAll(nodes => nodes.map(node => node.dataset.readerSource)),
            ["15", "18", "21"]);
        assert.deepEqual(await links.evaluateAll(items => items.map(item =>
            [item.querySelector("span").textContent, item.querySelector("small").textContent])), [
            ["Read the handoff", "Fern Vale took custody of the swatch."],
            ["Read your account", "“Pip says Fern handed it to him.”"],
            ["Read the return", "Fern Vale returned the reserved swatch."],
        ]);
        assert.ok(await links.evaluateAll(nodes => nodes.every(n => n.scrollWidth <= n.clientWidth + 1)));
        await jump.press("Enter");
        for (let i = 0; i < 3; i++) {
            if (i) await page.keyboard.press("Tab");
            assert.ok(await links.nth(i).evaluate(node => node === document.activeElement));
        }
        await page.keyboard.press("Enter");
        assert.equal(await page.evaluate(() => window.opened), 21);
        const forwarded = "The correction I heard was that I handed the swatch to Bo Wren. I heard this from Pip Arden.";
        const response = "Sol, remember the earlier version? " + forwarded;
        const messenger = { input: "Tell Sol what Pip told you.", response, gameplay: {
            title: "Account reported", kind: "lead", detail: response, agreement: 7,
        } };
        await showChain([13, 16, 19, 22], [
            messenger,
            { ...messenger, response: "A different answer." },
            { ...messenger, listeners: ["fern"] },
            { ...messenger, gameplay: { ...messenger.gameplay, title: "Scene conversation" } },
        ]);
        await links.filter({ hasText: "Read Fern Vale’s reply" }).waitFor();
        assert.equal(await links.count(), 3);
        assert.equal(await links.first().locator("small").innerText(), "“" + forwarded + "”");
        assert.equal(await links.filter({ hasText: "Read your account" }).count(), 2);
        assert.ok(await links.evaluateAll(nodes => nodes.every(n => n.scrollWidth <= n.clientWidth + 1)));
        await links.first().press("Enter");
        assert.equal(await page.evaluate(() => window.opened), 15);
        const restored = "I heard the correction was reinstated. The account now is that I handed the swatch to Bo Wren.";
        const updated = "Sol, remember the earlier version? " + restored;
        const relay = { input: "Pass Pip’s reinstatement on to Sol.", response: updated, gameplay: {
            title: "Account reported", kind: "lead", detail: updated, agreement: 7,
        } };
        await showChain([13, 16], [relay, { ...relay, listeners: ["fern"] }]);
        await links.filter({ hasText: restored }).waitFor();
        assert.equal(await links.count(), 1);
        assert.equal(await links.first().locator("small").innerText(), "“" + restored + "”");
        await showChain([23], custody);
        await links.first().waitFor({ state: "detached" });
        assert.ok(await jump.isHidden());
        await showChain([14, 17, 20], [
            { input: "Can I pass the report along?", gameplay: { kind: "entrusted", title: "Permission to report" } },
            { input: "May I offer the swatch?", gameplay: { kind: "lead", title: "Custody entrusted" } },
            { input: "You can take it later.", gameplay: { kind: "entrusted", title: "Custody entrusted",
                source: 21, detail: "Unrelated handoff." } },
        ]);
        await links.nth(2).waitFor();
        assert.ok((await links.allTextContents()).every(line => line.startsWith("Read your account")));
        await showChain([14, 17], [
            { input: "Can you help?", gameplay: { kind: "entrusted", title: "Support lent",
                detail: "You repaired the roof while I was here. Take the pole for the bridge. Bring it back if you don't use it." } },
            { input: "Here you go.", gameplay: { kind: "returned", title: "Loan repaid",
                detail: "Thanks for bringing back the pole. That settles the loan." } },
        ]);
        await links.filter({ hasText: "Read the repayment" }).waitFor();
        assert.match(await links.first().innerText(), /Read the loan.*Take the pole for the bridge/s);
        assert.match(await links.last().innerText(), /Read the repayment.*Thanks for bringing back the pole/s);
        assert.ok(await links.evaluateAll(nodes => nodes.every(n => n.scrollWidth <= n.clientWidth + 1)));
        await showChain([14], [
            { input: "I pick it up.", gameplay: { kind: "performed", title: "Action witnessed",
                detail: "Fern Vale witnessed you pick up the key." } },
        ]);
        await links.filter({ hasText: "Read the action" }).waitFor();
        assert.match(await links.first().innerText(), /Read the action.*witnessed you pick up the key/s);
        await showChain([14, 17], [
            { input: "Can I pass it on?", gameplay: { kind: "entrusted", title: "Agreed handoff",
                trust: { kind: "loan_redirect_agreed", subject: "fern" } } },
            { input: "Take the pole.", gameplay: { kind: "entrusted", title: "Agreed handoff",
                trust: { kind: "loan_kept", subject: "fern" }, detail: "I have the pole. Sol Fen saw it change hands." } },
        ]);
        await links.filter({ hasText: "Read the handoff" }).waitFor();
        assert.match(await links.first().innerText(), /Read your account/);
        assert.match(await links.last().innerText(), /Read the handoff.*I have the pole/s);
        await page.evaluate(() => window.showAccount([3], "Account reported"));
        await links.first().waitFor({ state: "detached" });
        assert.ok(await jump.isHidden());
        const prompt = "Which handoff of the swatch do you mean? The earlier one from Fern to Pip or the later one from Fern to me?";
        const choiceErrors = [];
        page.on("pageerror", error => choiceErrors.push(error.stack ?? error.message));
        const group = page.getByRole("group", {name: "Draft a reply about the handoff"});
        const showChoices = async (props) => {
            await page.evaluate(options => window.showChoices(options), props);
            await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
        };
        const field = page.locator("textarea");
        const compare = page.getByRole("button", {name: "Who said what?"});
        for (const status of ["withdrawn", "reinstated"]) {
            const news = "I heard the correction was " + status + ". The account now is that I handed the swatch to Bo Wren.";
            const delivered = "Sol, remember the story that Pip handed the swatch to me? " + news;
            const receipt = { input: "Tell Sol about the change.", response: delivered, gameplay: {
                title: "Account reported", kind: "lead", detail: delivered, agreement: 7,
            } };
            const contrast = "Fern Vale said the correction was " + status + ". The account now is that Fern Vale handed the swatch to Bo Wren.";
            const showRivals = async (input, message) => {
                await page.evaluate(([input, response, relay]) =>
                    window.showAccount([7, 13], "Accounts differ", [relay], {input, response}),
                    [input, contrast, message]);
                await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
            };
            await showRivals("Who got the swatch first?", receipt);
            await compare.press("Enter");
            assert.equal(await field.inputValue(), "Who said what?");
            assert.equal(await page.evaluate(() => window.sent), undefined);
            await field.fill("");
            await showRivals("Who said what?", receipt);
            assert.equal(await compare.count(), 0);
            await showRivals("Who got the swatch first?", {...receipt, listeners: ["fern"]});
            assert.equal(await compare.count(), 0);
        }
        const timing = page.getByRole("group", {name: "Draft which change came first"});
        const firstChange = page.getByRole("button", {name: "Which came first?"});
        const current = page.getByRole("button", {name: "Which version stands now?"});
        const notice = (status) => {
            const response = "Sol, I heard the correction was " + status + ". The account now is that I handed it to Pip.";
            return { input: "Tell Sol what changed.", response, gameplay: {
                title: "Account reported", kind: "lead", detail: response, agreement: 7,
            } };
        };
        const withdrawn = notice("withdrawn"), reinstated = notice("reinstated");
        const timingReply = async (input, response, receipts, title = "Accounts differ") => {
            await page.evaluate(([input, response, sources, heading]) =>
                window.showAccount([16, 13], heading, sources, {input, response}), [input, response, receipts, title]);
            await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
        };
        const conflict = "Fern said the correction was reinstated. Pip said the correction was withdrawn.";
        await timingReply("Who said what?", conflict, [reinstated, withdrawn]);
        await firstChange.press("Enter");
        assert.equal(await field.inputValue(), "Which came first?");
        assert.equal(await compare.count(), 0);
        await field.fill("");
        for (const [first, later] of [["withdrawal", "reinstatement"], ["reinstatement", "withdrawal"]]) {
            const receipts = first === "withdrawal" ? [withdrawn, reinstated] : [reinstated, withdrawn];
            const prompt = "I heard about the " + first + " first, then the " + later + ". Which happened first?";
            await timingReply("Which came first?", prompt, receipts);
            await timing.waitFor();
            const options = timing.getByRole("button");
            assert.deepEqual(await options.allTextContents(), ["Withdrawal first", "Reinstatement first"]);
            assert.ok(await timing.evaluate(node => node.scrollWidth <= node.clientWidth + 1));
            assert.ok(await options.evaluateAll(nodes => nodes.every(n => n.scrollWidth <= n.clientWidth + 1)));
            const firstOption = first === "withdrawal" ? options.first() : options.last();
            if (first === "withdrawal") await firstOption.press("Space");
            else await firstOption.click();
            assert.equal(await field.inputValue(), "The " + first + " came first.");
            assert.ok(await field.evaluate(el => document.activeElement === el));
            assert.equal(await page.evaluate(() => window.sent), undefined);
            await field.fill("I haven’t decided which to trust.");
            await timingReply("Which came first?", prompt, receipts.toReversed());
            assert.equal(await timing.count(), 0);
            assert.equal(await field.inputValue(), "I haven’t decided which to trust.");
            await field.fill("");
            const clarification = (first === "withdrawal" ? "So" : "You’re saying") +
                " the " + first + " came first. That leaves the correction " + (first === "withdrawal" ? "reinstated." : "withdrawn.");
            await timingReply("The " + first + " came first.", clarification, receipts, "Account reported");
            await current.click();
            assert.equal(await field.inputValue(), "Which version stands now?");
            await field.fill("");
            for (const hidden of [
                {...receipts[0], listeners: ["fern"]},
                {...receipts[0], gameplay: {...receipts[0].gameplay, event_witness_ids: ["fern"]}},
                {...receipts[0], response: "A different account."},
                receipts[1],
            ]) {
                await timingReply("Which came first?", prompt, [hidden, receipts[1]]);
                assert.equal(await timing.count(), 0);
                await timingReply("Who said what?", conflict, [hidden, receipts[1]]);
                assert.equal(await firstChange.count(), 0);
                await timingReply("The " + first + " came first.", clarification, [hidden, receipts[1]], "Account reported");
                assert.equal(await current.count(), 0);
            }
        }
        const directNotice = "I’ll set that correction aside. Before that, you said Fern gave the swatch to Pip.";
        const privateNotice = {input: "Undo that correction.", actor: {id: "sol", name: "Sol Fen"}, listeners: ["sol"], response: directNotice,
            gameplay: {kind: "lead", title: "Account reported", detail: directNotice, agreement: 7}};
        // Timing cites speech 13 and 16. The accepted replies have sources
        // 14 and 17 and cannot substitute for either speaker’s request.
        const directOrder = async (source, local, clarified) => {
            await page.evaluate(([source, local, relay, clarified]) =>
                window.showAccount([source, 16], clarified ? "Account reported" : "Accounts differ", [local, relay],
                    clarified ? {input: "The withdrawal came first.", response: "So the withdrawal came first. That leaves the correction reinstated."}
                        : {input: "Which came first?", response: "I heard about the withdrawal first from you, then the reinstatement from Fern. Which happened first?"}),
                [source, local, reinstated, clarified]);
            await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
        };
        await directOrder(13, privateNotice, false);
        await timing.getByRole("button", {name: "Withdrawal first"}).press("Enter");
        assert.equal(await field.inputValue(), "The withdrawal came first.");
        await field.fill("");
        await directOrder(13, privateNotice, true);
        await current.click();
        assert.equal(await field.inputValue(), "Which version stands now?");
        await field.fill("");
        for (const [event, local] of [
            [14, privateNotice],
            [13, {...privateNotice, listeners: ["fern"]}],
            [13, {...privateNotice, gameplay: {...privateNotice.gameplay, event_witness_ids: ["fern"]}}],
            [13, {...privateNotice, gameplay: {...privateNotice.gameplay, source: 13}}],
        ]) {
            await directOrder(event, local, false);
            assert.equal(await timing.count(), 0);
            await directOrder(event, local, true);
            assert.equal(await current.count(), 0);
        }
        const selector = page.getByRole("combobox", {name: "Draft a message about the order"});
        const askSource = page.getByRole("button", {name: "Who told you which came first?"});
        const pip = {id: "pip", name: "Pip Gray"}, absent = {id:"away", name:"Pip Green"};
        const fern = {id: "fern", name: "Fern Vale"}, sol = {id: "sol", name: "Sol Fen"};
        const withCast = {present: [sol, fern, pip, {id: "bo", name: "Bo Wren"}], originalListeners: ["sol", "pip", "fern", "away"]};
        const share = async (options = {}, relay = reinstated) => {
            const agreed = "So the withdrawal came first. That leaves the correction reinstated.";
            await page.evaluate(([options, notices, agreed]) =>
                window.showAccount([13, 16], "Account reported", notices,
                    {input: "The withdrawal came first.", response: agreed, ...options}), [options, [withdrawn, relay], agreed]);
            await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
        };
        await share(withCast);
        await selector.waitFor();
        assert.deepEqual(await selector.locator("option").allTextContents(), ["Tell someone…", "Fern Vale", "Pip Gray"]);
        assert.ok(await selector.evaluate(node => node.scrollWidth <= node.clientWidth + 1));
        await selector.selectOption("Fern Vale");
        assert.equal(await field.inputValue(), "Tell Fern which came first.");
        assert.ok(await field.evaluate(el => document.activeElement === el));
        assert.equal(await page.evaluate(() => window.sent), undefined);
        await field.fill("I need more time.");
        await share(withCast);
        assert.equal(await selector.count(), 0);
        assert.equal(await field.inputValue(), "I need more time.");
        await field.fill("");
        const recall = "You told me the withdrawal came first. That leaves the correction reinstated. By that account, Fern handed it to Sol.";
        await share({...withCast, input: "Which version stands now?", response: recall, cast: [...withCast.present, absent]});
        await selector.selectOption("Pip Gray");
        assert.equal(await field.inputValue(), "Tell Pip Gray which came first.");
        assert.equal(await page.evaluate(() => window.sent), undefined);
        await field.fill("");
        for (const overrides of [{present:[sol]}, {originalListeners:["sol"]},
            {originalListeners:["fern","pip"]}, {present:[sol,fern], cast:[sol,fern,{id:"other",name:"Fern Vale"}]},
            {listeners:["pip"]}]) {
            await share({...withCast, ...overrides});
            assert.equal(await selector.count(), 0);
        }
        for (const source of [7, 8]) {
            await share({...withCast, originalEffects: [{source, event_witness_ids: ["sol", "fern"]}]});
            assert.deepEqual(await selector.locator("option").allTextContents(), ["Tell someone…", "Fern Vale"]);
            await share({...withCast, originalEffects: [{source, event_witness_ids: ["fern"]}]});
            assert.equal(await selector.count(), 0);
        }
        await share(withCast, {...reinstated, gameplay:{...reinstated.gameplay,event_witness_ids:["fern"]}});
        assert.equal(await selector.count(), 0);
        // Two direct updates cite the edit the player took back. The
        // shared audience comes from the report that edit corrected.
        const directReinstatement = "You’ve reinstated your correction. So your account is that Fern handed the swatch to Pip.";
        const localEdit = {...privateNotice, response: "So you meant Pip instead of me.",
            gameplay: {...privateNotice.gameplay, detail:"So you meant Pip instead of me."}};
        const noticeOne = {...privateNotice, gameplay: {...privateNotice.gameplay, agreement: 13}};
        const noticeTwo = {...privateNotice, response: directReinstatement,
            gameplay: {...privateNotice.gameplay, agreement: 16, detail: directReinstatement}};
        for (const info of ["You told me about the withdrawal first, then the reinstatement.",
            "I heard both from you. The withdrawal came before the reinstatement."]) {
            const directHistory = async (prior) => {
                await page.evaluate(([opts, response, receipts]) =>
                    window.showAccount([16,19], "Account reported", receipts,
                        {...opts, input: "Which version stands now?", response}), [withCast, info, [prior, noticeOne, noticeTwo]]);
                await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
            };
            await directHistory(localEdit);
            await selector.selectOption("Pip Gray");
            assert.equal(await field.inputValue(), "Tell Pip which came first.");
            assert.equal(await page.evaluate(() => window.sent), undefined);
            await field.fill("");
            await directHistory({...localEdit, gameplay:{...localEdit.gameplay, event_witness_ids:["fern"]}});
            assert.equal(await selector.count(), 0);
        }
        const delivery = notice("reinstated");
        const report = delivery.response + " I was told the withdrawal came first.";
        const message = {...delivery, response:report, gameplay:{...delivery.gameplay,detail:report}};
        const account = "Fern Vale told me the withdrawal came first. By that account, the correction was reinstated.";
        const delivered = async (receipt, input = "Which version stands now?") => {
            await page.evaluate(([receipt,input,response]) => window.showAccount(13, "Account reported", [receipt], {input,response}),
                [receipt,input,account]);
            await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
        };
        await delivered(message);
        await askSource.press("Enter");
        assert.equal(await field.inputValue(), "Who told you which came first?");
        assert.equal(await page.evaluate(() => window.sent), undefined);
        await field.fill("");
        await delivered(message, "Who told you which came first?");
        assert.equal(await askSource.count(), 0);
        for (const suppressed of [delivery, {...message, listeners:["fern"]},
            {...message, gameplay:{...message.gameplay,event_witness_ids:["fern"]}},
            {...message, actor:sol}, {...message,response:"A private answer."}]) {
            await delivered(suppressed);
            assert.equal(await askSource.count(), 0);
        }
        await delivered({ ...message, response:report + " I heard this from Pip Gray.",
            gameplay:{...message.gameplay,detail:report + " I heard this from Pip Gray."} });
        await askSource.click();
        assert.equal(await field.inputValue(), "Who told you which came first?");
        await field.fill("");
        const rivalGroup = page.getByRole("group", {name: "Draft a reply about the timelines"});
        const trustFern = page.getByRole("button", {name: "Trust Fern", exact: true});
        const trustPip = page.getByRole("button", {name: "Trust Pip", exact: true});
        const otherPip = page.getByRole("button", {name: "Ask Pip", exact: true});
        const otherFern = page.getByRole("button", {name: "Ask Fern", exact: true});
        const timelineDelivery = (person, words, path) => {
            const response = words.response + (path ? " I heard this from " + path + "." : "");
            return {...words, actor:person, listeners:[person.id,"sol"], response,
                gameplay:{...words.gameplay, detail:response}};
        };
        const direct = timelineDelivery(pip, {...withdrawn, response: withdrawn.response + " I was told the reinstatement came first."});
        const via = timelineDelivery(fern, message, "Pip Gray");
        const fernOrder = "Fern Vale told me the withdrawal came first. They heard it from Pip Gray.";
        const pipOrder = "Pip Gray told me the reinstatement came first.";
        const conflictSummary = fernOrder + " " + pipOrder;
        const disagreement = conflictSummary + " Whose timeline do you trust?";
        const accepted = "You trust Fern Vale’s timeline. " + fernOrder + " By that account, the correction was reinstated.";
        const approved = {input:"I trust Fern’s timeline.", actor:sol, listeners:["sol"], response:accepted,
            gameplay:[{kind:"lead",title:"Related account",agreement:16,detail:"Earlier exchange"},
                {kind:"lead", title:"Account reported", agreement:13, detail:accepted}]};
        const rivals = async (response, entries = [via, direct], opts = {}) => {
            const chosen = response.includes("You trust ");
            const args = {input:"Which version stands now?", response, cast:[fern, sol, pip], ...opts};
            await page.evaluate(([args,title,accounts,entries]) => window.showAccount(accounts, title, entries, args),
                [args, chosen ? "Account reported" : "Accounts differ", opts.sources ?? (entries.length === 3 ? [16,19,13] : [16,13]), entries]);
            await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve))));
        };
        await rivals(disagreement);
        await rivalGroup.waitFor();
        assert.deepEqual(await rivalGroup.getByRole("button").allTextContents(),
            ["Trust Fern", "Trust Pip", "Who told you which came first?"]);
        assert.ok(await rivalGroup.evaluate(el => el.scrollWidth <= el.clientWidth + 1));
        assert.ok(await rivalGroup.getByRole("button").evaluateAll(buttons => buttons.every(b => b.scrollWidth <= b.clientWidth + 1)));
        await trustFern.press("Enter");
        assert.equal(await field.inputValue(), "I trust Fern’s timeline.");
        assert.ok(await field.evaluate(el => document.activeElement === el));
        assert.equal(await page.evaluate(() => window.sent), undefined);
        await field.fill("Let me talk to the person who saw it.");
        await rivals(disagreement);
        assert.equal(await rivalGroup.count(), 0);
        assert.equal(await field.inputValue(), "Let me talk to the person who saw it.");
        await field.fill("");
        await rivals(accepted);
        await otherPip.click();
        assert.equal(await field.inputValue(), "What order did Pip give you?");
        assert.equal(await page.evaluate(() => window.sent), undefined);
        await field.fill("");
        await rivals(conflictSummary + " Those orders disagree. Whose timeline do you trust?", [via, direct],
            {input: "Who told you which came first?"});
        assert.equal(await askSource.count(), 0);
        await trustPip.click();
        assert.equal(await field.inputValue(), "I trust Pip’s timeline.");
        await field.fill("");
        await rivals("You trust Pip Gray’s timeline. " + pipOrder + " I heard the correction was withdrawn.");
        await otherFern.press("Space");
        assert.equal(await field.inputValue(), "What order did Fern give you?");
        await field.fill("");
        await rivals(conflictSummary + " You trust Fern Vale’s timeline.", [via, direct, approved]);
        await otherPip.click();
        assert.equal(await field.inputValue(), "What order did Pip give you?");
        await field.fill("");
        await rivals(conflictSummary + " You trust Fern Vale’s timeline.", [via, direct, {...approved, actor:pip}]);
        assert.equal(await otherPip.count(), 0);
        await rivals(disagreement, [via, direct], {cast: [fern,sol,pip,absent]});
        await page.getByRole("button", {name:"Trust Pip Gray", exact:true}).click();
        assert.equal(await field.inputValue(), "I trust Pip Gray’s timeline.");
        await field.fill("");
        await rivals(disagreement);
        await askSource.click();
        assert.equal(await field.inputValue(), "Who told you which came first?");
        await field.fill("");
        for (const [other, patch] of [
            [{...direct, listeners:["pip"]}, {}],
            [{...direct, gameplay:{...direct.gameplay, event_witness_ids:["pip"]}}, {}],
            [{...direct, gameplay:{...direct.gameplay, agreement:4}}, {}],
            [{...direct, response:"Another account."}, {}],
            [{...direct, actor:fern, listeners:["fern","sol"]}, {}],
            [direct, {cast:[fern,sol,pip,{id:"other",name:"Fern Vale"}]}],
            [direct, {sources:[13,17]}],
            [direct, {sources:[13,16,17]}],
            [direct, {listeners:["pip"]}],
            [notice("withdrawn"), {}],
        ]) {
            await rivals(disagreement, [via, other], patch);
            assert.equal(await rivalGroup.count(), 0);
            assert.equal(await firstChange.count(), 0);
            await rivals(accepted, [via, other], patch);
            assert.equal(await otherPip.count(), 0);
        }
        await rivals("A different problem. Whose timeline do you trust?");
        assert.equal(await rivalGroup.count(), 0);
        await rivals("I heard two versions from the same messenger. Who did they hear it from?", [via, direct]);
        assert.equal(await rivalGroup.count(), 0);
        assert.equal(await page.evaluate(() => window.sent), undefined);
        const withdrawal = "I’ll set that correction aside. Before that, you said Fern handed the swatch to Pip.";
        const ask = page.getByRole("button", {name: "Who heard that withdrawal?"});
        for (const overrides of [{revision: 6}, {listeners: ["fern"]}, {agreement: 8}, {agreement: undefined},
            {title: "Work account"}, {detail: "Another answer."}, {actor: {id: "fern"}}]) {
            await showChoices({prompt: withdrawal, agreement: 4, ...overrides});
            assert.equal(await ask.count(), 0);
        }
        await showChoices({prompt: withdrawal, agreement: 4});
        assert.ok(await ask.evaluate(node => node.scrollWidth <= node.clientWidth + 1));
        await ask.press("Enter");
        assert.equal(await field.inputValue(), "Who heard that withdrawal?");
        assert.ok(await field.evaluate(el => document.activeElement === el));
        assert.equal(await page.evaluate(() => window.sent), undefined);
        await field.fill("I'd like to say something else.");
        assert.equal(await ask.count(), 0);
        await field.fill("");
        const reinstatement = "I’ll remember that you reinstated your correction. You’re saying Pip handed the swatch to Fern.";
        const heard = page.getByRole("button", {name: "Who heard that reinstatement?"});
        for (const overrides of [{revision: 6}, {listeners: ["fern"]}, {agreement: 8}, {agreement: undefined},
            {title: "Work account"}, {detail: "Another answer."}, {actor: {id: "fern"}},
            {prompt: "Which correction do you want to bring back? Tell me what changed."},
            {prompt: "Pip already heard that the correction was reinstated."}]) {
            await showChoices({prompt: reinstatement, agreement: 4, ...overrides});
            assert.equal(await heard.count(), 0);
        }
        await showChoices({prompt: reinstatement, agreement: 4});
        assert.ok(await heard.evaluate(node => node.scrollWidth <= node.clientWidth + 1));
        await heard.press("Enter");
        assert.equal(await field.inputValue(), "Who heard that reinstatement?");
        assert.ok(await field.evaluate(el => document.activeElement === el));
        assert.equal(await page.evaluate(() => window.sent), undefined);
        await field.fill("Did Fern hear that reinstatement?");
        await showChoices({prompt: "You’ve reinstated your correction. So your account is that Pip handed the swatch to Fern.", agreement: 4});
        assert.equal(await heard.count(), 0);
        assert.equal(await field.inputValue(), "Did Fern hear that reinstatement?");
        await field.fill("");
        await heard.click();
        assert.equal(await field.inputValue(), "Who heard that reinstatement?");
        await field.fill("");
        await showChoices({prompt});
        assert.deepEqual(choiceErrors, []);
        await group.waitFor();
        await group.getByRole("button", {name: "Later one"}).press("Enter");
        assert.equal(await field.inputValue(), "The later one.");
        assert.ok(await field.evaluate(el => document.activeElement === el));
        assert.equal(await page.evaluate(() => window.sent), undefined);
        await field.fill("A different idea.");
        assert.equal(await group.count(), 0);
        await field.fill("");
        await group.getByRole("button", {name: "Earlier one"}).click();
        assert.equal(await field.inputValue(), "The earlier one.");
        await field.fill("");
        for (const options of [
            {prompt, revision: 12}, {prompt, listeners: ["fern"]}, {prompt, title: "Work account"},
            {prompt: "Do you remember the earlier one or the later one?"},
        ]) {
            await showChoices(options);
            assert.equal(await group.count(), 0);
        }
        await showChoices({prompt: "I know of more than one handoff of the swatch. Which did you mean? The first one from Fern to me, the second from Sol to Pip, or the third from Pip to Fern?"});
        await group.waitFor();
        assert.equal(await group.getByRole("button").count(), 3);
        assert.ok(await group.evaluate(node => node.scrollWidth <= node.clientWidth + 1));
        await group.getByRole("button", {name: "Third"}).click();
        assert.equal(await field.inputValue(), "The third one.");
        await field.fill("");
        const many = "Which handoff of the swatch do you mean? I know of 4. The first was from Fern to Pip, the last from Fern to me. You can name someone or tell me the order.";
        const order = group.getByRole("combobox", {name: "Choose a handoff by order"});
        for (const options of [
            {prompt: many, revision: 12}, {prompt: many, listeners: ["fern"]},
            {prompt: many, actor: {id: "fern"}}, {prompt: many, title: "Related account"},
            {prompt: many, detail: "I know of 4."}, {prompt: many, source: 7},
            {prompt: many.replace("4.", "1.")}, {prompt: many.replace("tell me the order.", "do what you want.")},
        ]) {
            await showChoices(options);
            assert.equal(await group.count(), 0);
        }
        await showChoices({prompt: many});
        assert.deepEqual(await group.getByRole("button").allTextContents(), ["First", "Second", "Third", "Fourth"]);
        assert.ok(await group.evaluate(node => node.scrollWidth <= node.clientWidth + 1));
        await group.getByRole("button", {name: "Fourth"}).press("Space");
        assert.equal(await field.inputValue(), "The fourth one.");
        assert.ok(await field.evaluate(el => document.activeElement === el));
        await field.fill("The fourth one, except she lent it to me.");
        await showChoices({prompt: many.replace("4.", "6.")});
        assert.equal(await group.count(), 0);
        assert.equal(await field.inputValue(), "The fourth one, except she lent it to me.");
        await field.fill("");
        assert.deepEqual(await group.getByRole("button").allTextContents(), ["First", "Last"]);
        assert.deepEqual(await order.locator("option").allTextContents(), ["By order…", "Second", "Third", "Fourth", "Fifth"]);
        await order.selectOption("4");
        assert.equal(await field.inputValue(), "The fourth one.");
        assert.ok(await field.evaluate(el => document.activeElement === el));
        await field.fill("");
        await showChoices({prompt: many.replace("Which handoff of the swatch do you mean?", "I know of more than one handoff of the swatch. Which did you mean?").replace("4.", "5.")});
        assert.equal(await order.locator("option").count(), 4);
        await group.getByRole("button", {name: "Last"}).click();
        assert.equal(await field.inputValue(), "The last one.");
        await field.fill("");
        await showChoices({prompt: "Which of the 23 handoffs of the swatch do you mean? You can tell me the order."});
        assert.ok(await group.evaluate(node => node.scrollWidth <= node.clientWidth + 1));
        assert.equal(await order.locator("option").count(), 22);
        assert.equal(await order.locator('[value="11"]').textContent(), "11th");
        await order.selectOption("22");
        assert.equal(await field.inputValue(), "The 22nd one.");
        await field.fill("");
        await showChoices({prompt: "I know of 4 handoffs of the swatch like that. Which one did you mean?"});
        await group.getByRole("button", {name: "Second"}).click();
        assert.equal(await field.inputValue(), "The second one.");
        await field.fill("");
        await showChoices({prompt: "I know of 42000 handoffs of the swatch like that. Which one did you mean?"});
        assert.equal(await order.count(), 0);
        assert.deepEqual(await group.getByRole("button").allTextContents(), ["First", "Last"]);
        assert.equal(await page.evaluate(() => window.sent), undefined);
        // The newest Changes control starts just above the fixed composer.
        await page.setViewportSize({ width, height });
        await page.evaluate(() => window.showReceipt(false));
        const changes = page.getByRole("button", { name: "Changes", exact: true });
        await changes.waitFor();
        const pane = page.locator(".reader-history");
        const position = () => pane.evaluate(el => el.scrollTop);
        for (const long of [false, true]) {
            await page.evaluate(long => window.showReceipt(long), long);
            await page.locator(".authored-turn-receipt > p").nth(1)
                .waitFor({ state: long ? "attached" : "detached" });
            await pane.evaluate(el => { el.scrollTop = el.scrollHeight; });
            const before = await position();
            await changes.evaluate(button => button.focus({ preventScroll: true }));
            await page.keyboard.press("Enter");
            await page.locator(".authored-turn-source").waitFor();
            assert.ok(await changes.evaluate((button, long) => {
                const area = button.closest(".reader-history");
                const top = area.getBoundingClientRect().top + area.clientTop;
                const bottom = top + area.clientHeight;
                const panel = document.getElementById(button.getAttribute("aria-controls"));
                const source = panel.querySelector(".authored-turn-source").getBoundingClientRect();
                return button === document.activeElement &&
                    button.getBoundingClientRect().top >= top + 4 &&
                    source.top >= top - 1 && source.bottom <= bottom + 1 &&
                    (long || panel.getBoundingClientRect().bottom <= bottom + 1);
            }, long), "reveal the receipt beside its focused control");
            assert.ok(await position() > before, "an obscured record should become readable");
            if (long) {
                await pane.evaluate(el => { el.scrollTop += 24; });
                const manual = await position();
                await page.evaluate(() => window.showReceipt(true));
                await page.evaluate(() => new Promise(resolve => requestAnimationFrame(() => resolve())));
                assert.equal(await position(), manual, "no tracking after manual scrolling");
            }
            await page.keyboard.press("Escape");
            assert.equal(await changes.getAttribute("aria-expanded"), "false");
            assert.ok(await changes.evaluate(el => el === document.activeElement));
        }
        // Enough newer turns follow this record that closing it cannot
        // bring its trigger back into view by clamping the scroll range.
        await page.evaluate(() => window.showReceipt(true, true));
        await page.getByText("Later turns", { exact: true }).waitFor();
        await changes.focus();
        await page.keyboard.press("Enter");
        await page.keyboard.press("Tab"); // Response options
        await page.keyboard.press("Tab"); // End of the earlier record
        const eventLink = page.getByRole("button", { name: "Inspect event" });
        assert.ok(await eventLink.evaluate(el => el === document.activeElement));
        assert.ok(await changes.evaluate(button =>
            button.getBoundingClientRect().bottom <
                button.closest(".reader-history").getBoundingClientRect().top,
        ), "read beyond the toggle before closing the earlier receipt");
        await page.keyboard.press("Escape");
        await eventLink.waitFor({ state: "hidden" });
        assert.equal(await changes.getAttribute("aria-expanded"), "false");
        const hasVisibleFocus = trigger => trigger.evaluate(button => {
            const pane = button.closest(".reader-history");
            const top = pane.getBoundingClientRect().top + pane.clientTop;
            const box = button.getBoundingClientRect();
            return document.activeElement === button &&
                box.top >= top + 4 && box.bottom <= top + pane.clientHeight - 4;
        });
        assert.ok(await hasVisibleFocus(changes), "Escape restores visible focus on Changes");
        const optionsToggle = page.getByRole("button", { name: "Response options", exact: true });
        await page.keyboard.press("Tab");
        await page.keyboard.press("Enter");
        await page.keyboard.press("Tab");
        const compareButton = page.getByRole("button", { name: "Compare", exact: true });
        assert.ok(await compareButton.evaluate(el => el === document.activeElement));
        assert.ok(await optionsToggle.evaluate(button =>
            button.getBoundingClientRect().bottom <
                button.closest(".reader-history").getBoundingClientRect().top,
        ), "read beyond the options toggle before closing");
        await page.keyboard.press("Escape");
        await compareButton.waitFor({ state: "hidden" });
        assert.equal(await optionsToggle.getAttribute("aria-expanded"), "false");
        assert.ok(await hasVisibleFocus(optionsToggle), "Escape restores visible focus on Response options");
        // Resolve a restored draft while the player is reading Changes.
        for (const scale of [100, 200]) {
            await page.evaluate(scale => {
                const shell = document.querySelector(".shell");
                shell.classList.remove("text-100", "text-150", "text-200");
                shell.classList.add("text-" + scale);
                delete window.resolveAudience;
                window.__TAURI__ = {core: {invoke(name) {
                    if (name !== "creator_named_parties") throw Error(name);
                    return new Promise(resolve => { window.resolveAudience = resolve; });
                }}};
                window.showReceipt(false, false, true);
            }, scale);
            const cue = page.locator(".reader-compose-context");
            await cue.waitFor();
            assert.equal(await cue.textContent(), "Checking names…");
            await page.waitForFunction(() => !!window.resolveAudience);
            await pane.evaluate(el => { el.scrollTop = el.scrollHeight; });
            await changes.focus();
            await page.keyboard.press("Enter");
            const source = page.locator(".authored-turn-source");
            await source.waitFor();
            const top = async () => (await source.boundingBox()).y;
            const y = await top();
            const scroll = await position();
            await page.evaluate(scale => window.resolveAudience(
                scale === 100 ? null : {speaker: "fern", listeners: []}
            ), scale);
            await cue.filter({ hasText: "To Fern Vale · private" }).waitFor();
            await page.evaluate(() => new Promise(done => requestAnimationFrame(() => requestAnimationFrame(done))));
            assert.ok(Math.abs(await top() - y) <= 1, "Changes stays in place after the name check");
            assert.ok(Math.abs(await position() - scroll) <= 1, "No audience-induced scroll");
            assert.ok(await changes.evaluate(el => document.activeElement === el));
            assert.equal(await field.inputValue(), "Fern, give me a moment.");
            await page.keyboard.press("Escape");
            await source.waitFor({ state: "hidden" });
            assert.equal(await changes.getAttribute("aria-expanded"), "false");
            await field.fill("");
            await cue.waitFor({ state: "detached" });
            await page.evaluate(() => window.showReceipt(false));
            await page.waitForFunction(() => document.querySelector("textarea")?.value === "My draft");
        }
        await page.close();
    }
} finally {
    await browser.close();
}
