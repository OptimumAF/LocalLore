// Production reader controls with a synthetic record. No workspace, model or submission.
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
            import { AuthoredResponse } from "./ui/AuthoredResponse";
            createRoot(document.getElementById("root")).render(
                <AuthoredResponse
                    exchange={{
                        id: "synthetic-turn", before: 1, after: 2,
                        actor: { id: "fern", name: "Fern" }, eventIds: ["synthetic-event"],
                        input: "UNSHARED_REQUEST", response: "UNSHARED_REPLY", reply: true,
                    }}
                    session={null}
                    scope={{story: "fixture", branch: "main"}}
                    speaker="Fern"
                    playerId="avatar"
                    title={{title: "Synthetic Garden"}}
                    interpreted={false}
                    termComplete={false}
                    replaceReply={false}
                    disabled={false}
                    onOpenProfile={() => {}}
                />
            );
        `,
    },
    bundle: true,
    jsx: "automatic",
    write: false,
});
const browser = await chromium.launch(await ownedChromiumOptions(chromium));
try {
    const page = await browser.newPage({ viewport: { width: 390, height: 720 } });
    page.setDefaultTimeout(2400);
    const failures = [];
    page.on("pageerror", error => failures.push(error.message));
    await page.route("**/*", route => {
        if (route.request().isNavigationRequest()) {
            return route.fulfill({ contentType: "text/html", body: '<div id="root"></div>' });
        }
        failures.push("Unexpected request");
        return route.abort();
    });
    await page.goto("https://locallore.test/");
    await page.addScriptTag({ content: bundle.outputFiles[0].text });
    await page.locator("#root").locator("button").first().waitFor({ state: "attached" });
    assert.deepEqual(failures, []);
    const options = page.getByRole("button", { name: "Response options", exact: true });
    await options.press("Enter");
    const summary = page.getByText("Report a response", { exact: true });
    await summary.press("Enter");
    await page.keyboard.press("Tab");
    const notes = page.getByRole("textbox", { name: "What went wrong?" });
    const preview = page.getByRole("textbox", { name: "Response report preview" });
    assert(await notes.evaluate(el => el.matches(":focus")));
    await notes.fill("Synthetic private example");
    for (const flags of [{ isComposing: true }, { keyCode: 229 }]) {
        const state = await notes.evaluate((entry, markers) => {
            const event = new KeyboardEvent("keydown", {
                key: "Escape", bubbles: true, cancelable: true, ...markers,
            });
            entry.dispatchEvent(event);
            return { handled: event.defaultPrevented, focused: entry.matches(":focus") };
        }, flags);
        assert.deepEqual(state, { handled: false, focused: true }, JSON.stringify(flags));
        assert.equal(await options.getAttribute("aria-expanded"), "true");
    }
    assert.equal(await notes.inputValue(), "Synthetic private example");
    assert.match(await preview.inputValue(), /Synthetic private example/);
    assert.doesNotMatch(await preview.inputValue(), /UNSHARED_REQUEST|UNSHARED_REPLY/);
    assert.equal(await notes.evaluate(el => el.spellcheck), false);
    assert.equal(await preview.evaluate(el => el.spellcheck), false);
    await page.keyboard.press("Escape");
    assert.equal(await options.getAttribute("aria-expanded"), "false");
    assert(await options.evaluate(el => el.matches(":focus")));
    await options.press("Enter");
    assert.equal(await notes.inputValue(), "Synthetic private example");
    assert.deepEqual(failures, []);
    console.log("PASS: composed Escape, IME 229, ordinary Escape and report privacy");
    await page.close();
} finally {
    await browser.close();
}
