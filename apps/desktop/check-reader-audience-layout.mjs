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
            import { EarlierExchangeContext, LatestExchangeLink } from "./AuthoredStoryRecord";
            import { createRef } from "react";
            import { AuthoredResponse } from "./AuthoredResponse";
            const fern = {id: "fern", name: "Fern Vale"};
            const sol = {id: "sol", name: "Sol Fen"};
            const feed = createRef();
            const root = createRoot(document.querySelector("main"));
            window.showAccount = (source, title = "Work account") => {
                const accounts = Array.isArray(source) ? source : [source];
                const latest = {
                    id: "turn", before: 12, after: 15, actor: sol, eventIds: [13, 14, 15],
                    input: "How do you know?", response: "You told me that.", reply: true,
                    creator: { notes: [], stats: [], gameplay: accounts.map((agreement, i) => ({
                        kind: "lead", title: i === accounts.length - 1 ? title : "Related account",
                        detail: "You told me that.", source: 14, agreement,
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
                        {actor: sol, listenerIds: ["sol"], eventIds: [7, 8, 9], after: 9,
                            input: "Open scene: {}", interpretation: { original: "Pip said Fern turned the swatch right." }},
                        {actor: sol, eventIds: [10, 11, 12], after: 12, input: "I believe Pip.",
                            creator: { gameplay: [{kind: "lead", title: "Player judgment", source: 11}] }},
                        latest,
                    ],
                };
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
        await page.evaluate(() => window.showAccount([3], "Account reported"));
        await links.first().waitFor({ state: "detached" });
        assert.ok(await jump.isHidden());
        await page.close();
    }
} finally {
    await browser.close();
}
