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
        await problem.fill("Synthetic private detail");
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
        await page.getByText(/Included: reason, package title ID, public edition/).waitFor();
        assert.equal(await page.evaluate(() => document.body.scrollWidth <= innerWidth), true);
        await problem.fill("Another synthetic detail");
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
        assert.equal(await problem.inputValue(), "");
        assert.equal(await preview.inputValue(), "Public edition: 5\nWorkshop item: 82\nReason: Broken or incompatible title");
        await page.getByRole("combobox").selectOption({ label: "Content or rights concern" });
        assert.match(await preview.inputValue(), /Reason: Content or rights concern$/);
        await review({ problem: "Private validation example" });
        await restart.click();
        await problem.fill("Draft for support");
        assert.equal(await preview.inputValue(), "Reason: Broken or incompatible title");
        assert.equal(await limit.isChecked(), true);
        assert.deepEqual(leaks, []);
        console.log("PASS", width, "private title, rescanned Workshop item, rights and import");
        await page.close();
    }
} finally {
    await browser.close();
}
