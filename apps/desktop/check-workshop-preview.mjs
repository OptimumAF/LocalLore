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
            import { initializeCreatorLibrary } from "./ui/creator-library";
            import { creatorStorageKey, initializePlayerPreferences } from "./ui/desktop-preferences";

            let scan = 0;
            const legacy = {
                kind: "story", title: "Reed", description: "The creek is rising.",
                characterName: "Ara", persona: "A ferryman.", opening: "Can you cross?",
                place: "Creek", world: "The bridge is gone.",
            };
            let legacyCache = false;
            window.installLegacyTitle = async () => {
                const id = "b".repeat(32);
                const catalog = {
                    version: 1,
                    titles: [{
                        ...legacy, id, speaker: "a-" + id.slice(0, 20) + "-1", revision: 1,
                        scope: { story: "original-" + id, branch: "main" },
                    }],
                    workshopSources: [{ localId: id, item: "81" }],
                };
                await initializePlayerPreferences(async () => ({
                    generation: 0,
                    values: { [creatorStorageKey]: JSON.stringify(catalog) },
                }));
                initializeCreatorLibrary();
                legacyCache = true;
            };
            window.__TAURI__ = { core: { async invoke(command, args) {
                if (command === "portable_workshop_list") {
                    scan++;
                    if (legacyCache) return { more: false, items: [
                        { id: "81", title: "Willow", edition: "c".repeat(32) },
                        { id: "82", title: "Pear", edition: "d".repeat(32) },
                        { id: "83", title: "Reed", edition: "b".repeat(32) },
                    ] };
                    return { more: false, items: [
                        { id: "81", title: "Willow", edition: scan.toString(16).repeat(32), editionNumber: scan },
                        { id: "82", title: "Pear", edition: "a".repeat(32), editionNumber: 1 },
                    ] };
                }
                if (command !== "portable_title_select") throw Error(command);
                window.lastSelection = args;
                if (legacyCache) return {
                    key: args.workshopEditionKey,
                    definition: {
                        ...legacy,
                        title: { "81": "Willow", "82": "Pear", "83": "Reed" }[args.workshopItemId],
                    },
                };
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
        // A legacy download has a content key but no declared title ID.
        await page.evaluate(() => window.installLegacyTitle());
        await scan.click();
        const review = page.getByRole("button", { name: "Add to My Titles" });
        const cancel = page.getByRole("button", { name: "Cancel", exact: true });
        const warning = /previously supplied “Reed”.*cannot verify whether these files are editions of the same title/;
        const duplicate = page.getByRole("button", { name: "Remember Workshop item" });
        for (const [button, action, expected] of [
            [other, review, /Workshop item 82\./],
            [page.getByRole("button", { name: /Preview Reed/ }), duplicate, /already installed/],
            [preview, review, warning],
        ]) {
            await button.click();
            await action.waitFor();
            const notice = await action.evaluate((button) =>
                document.getElementById(button.getAttribute("aria-describedby")).textContent,
            );
            assert.match(notice, expected);
            if (expected === warning) assert.match(notice, /installed copy and its saves/);
            else assert.doesNotMatch(notice, /cannot verify/);
            await cancel.click();
        }
        assert.deepEqual(errors, []);
        await page.close();
    }
} finally {
    await browser.close();
}
