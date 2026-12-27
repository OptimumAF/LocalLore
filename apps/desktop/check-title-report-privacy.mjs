// Renderer-only. All identifiers and private text are synthetic.
import assert from "node:assert/strict";
import { build } from "esbuild";
import { chromium } from "playwright";
import { fileURLToPath } from "node:url";
import { readFile } from "node:fs/promises";
import { ownedChromiumOptions } from "./owned-chromium.mjs";

const bundle = await build({
    stdin: {
        resolveDir: fileURLToPath(new URL(".", import.meta.url)),
        loader: "tsx",
        contents: `
            import { createRoot } from "react-dom/client";
            import { TitleReport } from "./ui/TitleReport";
            const root = createRoot(document.getElementById("root"));
            window.review = props => root.render(<TitleReport {...props} />);
            window.pair = props => root.render(<>
                <TitleReport key="pair-title" {...props} />
                <TitleReport item="83" problem="Other download" />
            </>);
        `,
    },
    bundle: true,
    jsx: "automatic",
    write: false,
});

const browser = await chromium.launch(await ownedChromiumOptions(chromium));
try {
    for (const width of [390, 1280]) {
        const page = await browser.newPage({ viewport: { width, height: 820 } });
        page.setDefaultTimeout(2500);
        const leaks = [];
        page.on("pageerror", error => leaks.push(error.message));
        await page.route("**/*", route => {
            if (route.request().isNavigationRequest()) {
                return route.fulfill({ contentType: "text/html", body: '<div id="root"></div>' });
            }
            leaks.push("Unexpected request");
            return route.abort();
        });
        await page.goto("https://locallore.test/");
        await page.addStyleTag({ content: await readFile(new URL("./ui/shell.css", import.meta.url), "utf8") });
        await page.addScriptTag({ content: bundle.outputFiles[0].text });
        const review = props => page.evaluate(value => window.review(value), props);
        const first = {
            title: "Unpublished synthetic name",
            localReference: "private-copy-A",
            packageTitleId: "a".repeat(32),
            publicEdition: 4,
        };
        await review(first);
        await page.locator("summary").click();
        const problem = page.getByRole("textbox", { name: "What happened?" });
        const preview = page.getByRole("textbox", { name: "Report preview" });
        const limit = page.getByRole("checkbox", { name: "Use limited preview" });
        const privateNote = "Synthetic private detail";
        await problem.fill(privateNote);
        const full = await preview.inputValue();
        assert.match(full, /private-copy-A/);
        assert.match(full, /Synthetic private detail/);
        await limit.focus();
        await limit.press("Space");
        const minimal = [
            "Package title ID: " + first.packageTitleId,
            "Public edition: 4",
            "Reason: Broken or incompatible title",
        ].join("\n");
        assert.equal(await preview.inputValue(), minimal);
        assert.equal(await problem.count(), 0);
        assert.equal(await page.locator("textarea").count(), 1);
        assert.equal(await limit.evaluate(input => document.activeElement === input), true);
        const hidden = /Synthetic private detail|What happened|private-copy-A|Unpublished synthetic name/;
        const report = page.locator("details");
        assert.doesNotMatch(await report.ariaSnapshot(), hidden);
        assert.doesNotMatch(await report.innerHTML(), hidden);
        await page.getByText(/Your draft notes are hidden. Clear the checkbox/).waitFor();
        await page.getByText(/Included: reason, package title ID, public edition/).waitFor();
        assert.equal(await page.evaluate(() => document.body.scrollWidth <= innerWidth), true);
        await page.keyboard.press("Tab");
        assert.equal(await preview.evaluate(input => document.activeElement === input), true);
        await limit.press("Space");
        assert.equal(await problem.inputValue(), privateNote);
        assert.equal(await preview.inputValue(), full);
        await problem.fill("Another synthetic detail");
        await limit.check();
        const item = { title: "New local label", publicEdition: 5, item: "82", localReference: "private-copy-B" };
        await review(item);
        await page.getByText(/report target changed/i).waitFor();
        assert.equal(await preview.inputValue(), minimal);
        await limit.uncheck();
        assert.match(await preview.inputValue(), /Another synthetic detail/);
        assert.match(await preview.inputValue(), /private-copy-A/);
        await limit.check();
        const restart = page.getByRole("button", { name: "Start a new report" });
        await restart.click();
        assert.equal(await problem.count(), 0);
        assert.equal(await preview.inputValue(), "Public edition: 5\nWorkshop item: 82\nReason: Broken or incompatible title");
        await page.getByRole("combobox").selectOption({ label: "Content or rights concern" });
        assert.match(await preview.inputValue(), /Reason: Content or rights concern$/);
        await review({ problem: "Private validation example" });
        await restart.click();
        assert.equal(await preview.inputValue(), "Reason: Broken or incompatible title");
        assert.equal(await limit.isChecked(), true);
        await limit.uncheck();
        assert.equal(await problem.inputValue(), "");
        await problem.fill("Draft for support");
        await limit.check();
        assert.equal(await problem.count(), 0);
        assert.equal(await preview.inputValue(), "Reason: Broken or incompatible title");
        assert.doesNotMatch(await report.innerHTML(), /Draft for support|Private validation example/);
        await page.evaluate(value => window.pair(value), first);
        const rows = page.locator("details");
        await rows.nth(1).waitFor({ state: "attached" });
        for (const row of await rows.all()) await row.locator("summary").click();
        const notes = page.getByRole("textbox", { name: "What happened?" });
        await notes.nth(0).fill("Private draft one");
        await notes.nth(1).fill("Private draft two");
        await rows.first().getByRole("checkbox").check();
        assert.equal(await notes.count(), 1);
        assert.equal(await notes.first().inputValue(), "Private draft two");
        assert.doesNotMatch(await rows.first().innerHTML(), /Private draft/);
        await rows.first().getByRole("checkbox").uncheck();
        assert.equal(await notes.first().inputValue(), "Private draft one");
        assert.deepEqual(leaks, []);
        console.log("PASS", width, browser.version(), "private draft visibility, keyboard, rescanned item, rights, import and independent reports");
        await page.close();
    }
} finally {
    await browser.close();
}
