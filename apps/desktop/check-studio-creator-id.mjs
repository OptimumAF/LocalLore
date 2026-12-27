// Mount Studio with the real draft and preference queues. Hold only the first
// identity write in a synthetic preference store so edits can race its reply.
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
            import { CreatorStudio } from "./ui/CreatorStudio";
            import { initializePlayerPreferences, creatorStorageKey } from "./ui/desktop-preferences";
            import { initializeCreatorLibrary, newCreatorDraft, saveCreatorDraft } from "./ui/creator-library";
            const root = createRoot(document.querySelector("main"));
            window.mount = () => root.render(<CreatorStudio />);
            window.leave = () => root.render(null);
            window.prepare = async () => {
                await initializePlayerPreferences(async (command, {changes}) => {
                    if (command !== "player_preferences") throw Error(command);
                    if (!changes) return {generation: 1, values: {}};
                    const next = JSON.parse(changes[creatorStorageKey]);
                    if (next.localPublicCreatorId && !window.release) {
                        await new Promise((resolve, reject) => {
                            window.release = fail => fail ? reject(Error("Write failed")) : resolve();
                        });
                    }
                    window.persisted = next;
                    return changes;
                });
                initializeCreatorLibrary();
                const draft = newCreatorDraft();
                draft.title = "The ferry";
                draft.publication.edition = 7;
                draft.publication.credits = "First credit";
                await saveCreatorDraft(draft);
                window.mount();
                return draft.publication;
            };
        `,
    },
    bundle: true,
    jsx: "automatic",
    write: false,
});

const browser = await chromium.launch(await ownedChromiumOptions(chromium));
try {
    for (const scenario of ["edit", "manual", "leave", "retry"]) {
        const page = await browser.newPage();
        page.setDefaultTimeout(4500);
        const errors = [];
        page.on("pageerror", (e) => errors.push(e));
        await page.route("**/*", (route) =>
            route.fulfill({ contentType: "text/html", body: "<main></main>" }),
        );
        await page.goto("https://locallore.test/");
        await page.addScriptTag({ content: renderer.outputFiles[0].text });
        const initial = await page.evaluate(() => window.prepare());
        const listing = page.getByText("Public listing and credits", {
            exact: true,
        });
        const id = page.getByLabel("Public creator ID", { exact: true });
        const credits = page.getByLabel("Asset and contributor credits");
        const useId = page.getByRole("button", {
            name: "Use my Studio creator ID",
        });
        await listing.click();
        await useId.click();
        await page.waitForFunction(() => !!window.release);
        if (scenario === "leave") {
            await page.evaluate(() => window.leave());
            await listing.waitFor({ state: "detached" });
            await page.evaluate(() => window.mount());
            await listing.click();
        }
        await credits.fill("Updated credit");
        await page.getByLabel("Content advisories").fill("Strong language");
        if (scenario === "manual") await id.fill("b".repeat(32));
        await page.evaluate(
            (fail) => window.release(fail),
            scenario === "retry",
        );
        if (scenario === "retry") {
            await page
                .getByRole("alert")
                .filter({ hasText: "could not be saved" })
                .waitFor();
            await useId.click();
        }
        await page.waitForFunction(() => window.persisted.localPublicCreatorId);
        const studioId = await page.evaluate(
            () => window.persisted.localPublicCreatorId,
        );
        assert.match(studioId, /^[0-9a-f]{32}$/);
        const expected = {
            ...initial,
            credits: "Updated credit",
            advisories: "Strong language",
        };
        if (scenario !== "leave")
            expected.creatorId =
                scenario === "manual" ? "b".repeat(32) : studioId;
        assert.equal(await id.inputValue(), expected.creatorId ?? "", scenario);
        assert.equal(await credits.inputValue(), expected.credits, scenario);
        assert.deepEqual(
            await page.evaluate(() => window.persisted.draft.publication),
            expected,
            scenario,
        );
        assert.equal(await page.getByRole("alert").count(), 0);
        assert.deepEqual(errors, []);
        await page.close();
        console.log("Studio creator ID:", scenario, "passed");
    }
} finally {
    await browser.close();
}
