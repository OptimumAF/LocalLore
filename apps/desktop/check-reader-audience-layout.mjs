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
            createRoot(document.querySelector("main")).render(
                <StoryReader className="authored-reader" header={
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
                        status={<div className="reader-model-line">Local dialogue ready</div>}
                        suggestions={{choices: [{text: "Wait", disabled: false}], onUse: ()=>{}}}
                        tools={<span>Tools</span>}/>
                }>
                    {Array.from({length: 12}, (_, i) => <p key={i}>Earlier exchange {i}</p>)}
                </StoryReader>
            );
        `,
    },
    jsx: "automatic",
    bundle: true,
    write: false,
});

const browser = await chromium.launch(await ownedChromiumOptions(chromium));
try {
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
        await page.close();
    }
} finally {
    await browser.close();
}
