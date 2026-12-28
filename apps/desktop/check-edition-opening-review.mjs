// Mounted import control with a synthetic picker and two local editions.
import assert from "node:assert/strict";
import { build } from "esbuild";
import { chromium } from "playwright";
import { fileURLToPath } from "node:url";
import { ownedChromiumOptions } from "./owned-chromium.mjs";

const renderer = await build({
    stdin: {
        resolveDir: fileURLToPath(new URL(".", import.meta.url)),
        loader: "tsx",
        contents: `
            import { createRoot } from "react-dom/client";
            import { PortableTitleImport } from "./ui/PortableTitleTransfer";
            import { creatorLibrary } from "./ui/creator-library";
            import { emptyCreatorRules } from "./ui/creator-rules";
            const title = {
                title: "Ledger", characterName: "Ada", kind: "story", place: "Pier",
                persona: "A ferry pilot.", world: "A closed harbor.",
                opening: "The morning ferry leaves.", description: "A ferry crossing.",
                publication: {titleId: "a".repeat(32), edition: 3},
            };
            function rules(opening) {
                return {...emptyCreatorRules, alternate_openings: [
                    {id: "night", title: "Night shift", opening}
                ]};
            }
            for (const edition of [1,2]) {
                creatorLibrary.get().titles.push({
                    ...title, id: "installed-" + edition,
                    publication: {...title.publication, edition},
                    creator_rules: rules("Old scene " + edition),
                });
            }
            window.__TAURI__ = {core: {invoke: async (command) => {
                if (command !== "portable_title_select") throw Error(command);
                const definition = {...title};
                if (window.mode === "changed") definition.creator_rules = rules("New scene");
                if (window.mode === "default") {
                    definition.creator_rules = rules("Old scene 2");
                    definition.opening = "A change of course.";
                }
                if (window.mode === "rules") definition.creator_rules = {
                    ...rules("Old scene 2"), speaker_agendas: {lead:{want:"Leave before noon."}}
                };
                return {definition, key:"b".repeat(32)};
            }}};
            createRoot(document.querySelector("main")).render(<PortableTitleImport />);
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
            viewport: { width, height: 810 },
        });
        page.setDefaultTimeout(3600);
        const errors = [];
        page.on("pageerror", (e) => errors.push(e));
        await page.route("**/*", (route) =>
            route.fulfill({ contentType: "text/html", body: "<main></main>" }),
        );
        await page.goto("https://locallore.test/");
        await page.addScriptTag({ content: renderer.outputFiles[0].text });
        const comparison = page.getByRole("region", {
            name: "Edition comparison",
        });
        const review = page.getByRole("article", {
            name: "Title file preview",
        });
        const installed = comparison.locator("details");
        const night = (container) =>
            container.getByRole("radio", { name: "Night shift" });
        for (const mode of ["removed", "changed", "default", "rules"]) {
            await page.evaluate((mode) => (window.mode = mode), mode);
            await page
                .getByRole("button", { name: "Import title file" })
                .click();
            await comparison.waitFor();
            const summary = await comparison.innerText();
            if (mode === "rules") {
                assert.match(summary, /story rules/);
                assert.equal(await installed.count(), 0);
            } else {
                assert.doesNotMatch(summary, /story rules/);
                if (mode !== "default")
                    assert.match(summary, /alternate openings/);
                await installed.locator("summary").click();
                assert.match(
                    await installed.innerText(),
                    /The morning ferry leaves/,
                );
                if (mode === "changed") {
                    await night(review).check();
                    await review.getByText("New scene").waitFor();
                }
                await night(installed).check();
                await installed.getByText("Old scene 2").waitFor();
                await comparison
                    .getByRole("combobox")
                    .selectOption("installed-1");
                await installed.locator("summary").click();
                assert.ok(
                    await installed
                        .getByRole("radio", { name: "Default opening" })
                        .isChecked(),
                );
                await night(installed).check();
                await installed.getByText("Old scene 1").waitFor();
                if (mode === "changed")
                    assert.ok(await night(review).isChecked());
            }
            await page
                .getByRole("button", { name: "Cancel", exact: true })
                .click();
        }
        assert.deepEqual(errors, []);
        await page.close();
        console.log("Edition review:", width, "passed");
    }
} finally {
    await browser.close();
}
