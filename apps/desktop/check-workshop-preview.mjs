// Exercise the production import panel against a controlled, changing local cache.
import assert from "node:assert/strict";
import { build } from "esbuild";
import { chromium } from "playwright";
import { fileURLToPath } from "node:url";
import { ownedChromiumOptions } from "./owned-chromium.mjs";

const bundle = await build({
    stdin: {
        resolveDir: fileURLToPath(new URL(".", import.meta.url)),
        loader: "tsx",
        contents: `
            import { createRoot } from "react-dom/client";
            import { PortableTitleImport } from "./ui/PortableTitleTransfer";

            let scan = 0;
            window.__TAURI__ = { core: { async invoke(command, args) {
                if (command === "portable_workshop_list") {
                    scan++;
                    return { more: false, items: [
                        { id: "81", title: "Willow", edition: scan.toString(16).repeat(32), editionNumber: scan },
                        { id: "82", title: "Pear", edition: "a".repeat(32), editionNumber: 1 },
                    ] };
                }
                if (command !== "portable_title_select") throw Error(command);
                window.lastSelection = args;
                throw window.reply;
            } } };
            createRoot(document.getElementById("root")).render(<PortableTitleImport onOpenTitle={() => {}} />);
        `,
    },
    bundle: true,
    jsx: "automatic",
    write: false,
});

const browser = await chromium.launch(await ownedChromiumOptions(chromium));
try {
    for (const width of [390, 1280]) {
        const page = await browser.newPage({
            viewport: { width, height: 820 },
        });
        const errors = [];
        page.on("pageerror", (error) => errors.push(error));
        page.setDefaultTimeout(4000);
        await page.route("**/*", (route) =>
            route.fulfill({
                contentType: "text/html",
                body: '<div id="root"></div>',
            }),
        );
        await page.goto("https://locallore.test/");
        await page.addScriptTag({ content: bundle.outputFiles[0].text });
        await page
            .getByText("Downloaded Workshop titles", { exact: true })
            .click();
        const scan = page.getByRole("button", { name: "Check downloads" });
        const preview = page.getByRole("button", { name: /Preview Willow/ });
        const other = page.getByRole("button", { name: /Preview Pear/ });
        await scan.click();
        await page.getByText("Prepare a report for item 81").click();
        const draft = page.getByRole("textbox", { name: "What happened?" });
        await draft.fill("First edition");
        const failures = [
            "PickerUnavailable",
            "InvalidTitleFile",
            "TitleField: Unsupported field extra",
            "TitleFileTooLarge",
            "UnsupportedTitleVersion",
            "InvalidTitleDefinition",
            "InvalidTitlePortrait",
            "InvalidTitleSceneImage",
            "InvalidTitleRules",
            "WorkshopEditionChanged",
            "WorkshopDownloadUnavailable",
        ];
        let edition = 1;
        for (const error of failures) {
            await page.evaluate((code) => {
                window.reply = code;
            }, error);
            await preview.click();
            await page.getByRole("alert").waitFor();
            assert.deepEqual(await page.evaluate(() => window.lastSelection), {
                workshopItemId: "81",
                workshopEditionKey: edition.toString(16).repeat(32),
            });
            assert.ok(await other.isEnabled());
            assert.equal(await draft.inputValue(), "First edition");
            assert.match(
                await page
                    .getByRole("textbox", { name: "Report preview" })
                    .inputValue(),
                /Public edition: 1\n/,
            );
            if (error === "PickerUnavailable") {
                assert.ok(await preview.isEnabled());
                continue;
            }
            assert.equal(await preview.count(), 0, width + " " + error);
            assert.ok(
                await scan.evaluate((button) => button.matches(":focus")),
            );
            await scan.press("Enter");
            await page.getByRole("alert").waitFor({ state: "hidden" });
            edition++;
        }
        assert.ok((await preview.innerText()).includes("Edition " + edition));
        assert.deepEqual(errors, []);
        await page.close();
    }
} finally {
    await browser.close();
}
