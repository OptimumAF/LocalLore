import assert from "node:assert/strict";
import { build } from "esbuild";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { ownedChromiumOptions } from "./owned-chromium.mjs";

import {
    baseRevision, originalTurn, originalAttempt, scope, syntheticHost
} from "./live-narration-diagnostic-review-fixtures.mjs";

// Production reader and renderer with synthetic metadata and a simulated private capture.
const bundle = await build({
    stdin: {
        resolveDir: fileURLToPath(new URL(".", import.meta.url)),
        loader: "tsx",
        contents: `
            import { createRoot } from "react-dom/client";
            import { Controller } from "./ui/controller";
            import { TurnDebugger } from "./ui/TurnDebugger";
            import { CapturePanel } from "./ui/CapturePanel";
            const captureRoot = createRoot(document.getElementById("capture"));
            window.previewSelection = (permitted, diagnostics) => {
                const state = {
                    permitted, reply: {details: {status: "recorded", artifacts: [
                        {kind: "selected_context", ordinal: 0, value: {records: [], diagnostics}},
                    ]}},
                };
                const capture = {get: () => state, subscribe: () => () => {}};
                captureRoot.render(
                    <CapturePanel controller={capture} receipts={[]} session={null} />
                );
            };
            window.openDebugger = async ({ scope, head, baseRevision, originalTurn, originalAttempt }) => {
                const c = new Controller({ call: window.hostCall });
                await c.attach({ id: "synthetic", scope, name: "Synthetic", revision: head });
                c.requestLab();
                c.acknowledgeLab(true);
                await new Promise(resolve => setTimeout(resolve, 0));
                await c.showTrace(true);
                await c.controlTrace("enable");
                await c.traceBasis(baseRevision);
                await c.readTrace();
                c.selectTrace(originalTurn + ":" + originalAttempt);
                const root = createRoot(document.getElementById("root"));
                const render = () => root.render(<TurnDebugger controller={c} state={c.get()} />);
                c.subscribe(render);
                render();
                window.refreshTrace = () => c.readTrace();
            };
        `,
    },
    jsx: "automatic",
    bundle: true,
    write: false,
    define: { __DEV_HARNESS__: "false" },
});
const browser = await chromium.launch(await ownedChromiumOptions(chromium));
try {
    for (const width of [1280, 390]) {
        const page = await browser.newPage({ viewport: { width, height: 850 } });
        page.setDefaultTimeout(4000);
        page.on("pageerror", (error) => { throw error; });
        await page.route("**/*", (route) =>
            route.fulfill({ contentType: "text/html", body: '<div id="root"></div><div id="capture"></div>' }),
        );
        await page.goto("https://locallore.invalid/");
        const host = syntheticHost();
        let rejected = true;
        await page.exposeFunction("hostCall", async (query) => {
            const reply = await host.gateway.call(query);
            if (query.op === "trace_read") {
                for (const attempt of reply.snapshot.attempts) {
                    const stage = attempt.stages[0];
                    stage.stage = "retrieval";
                    stage.outcome = rejected ? "rejected" : "accepted";
                    stage.error = rejected ? "too_large" : null;
                    if (rejected) attempt.outcome = "rejected";
                }
            }
            return reply;
        });
        await page.addScriptTag({ content: bundle.outputFiles[0].text });
        await page.evaluate((options) => window.openDebugger(options), {
            scope, head: host.head, baseRevision, originalTurn, originalAttempt,
        });
        const row = page.locator(".trace-detail tr").filter({ hasText: "retrieval" });
        await row.waitFor();
        const refusal = await row.innerText();
        assert.match(refusal, /too large/);
        assert.doesNotMatch(refusal, /0 eligible/);
        assert.match(refusal, /Eligible count unavailable/);
        rejected = false;
        await page.evaluate(() => window.refreshTrace());
        await row.filter({ hasText: "accepted" }).waitFor();
        const accepted = await row.innerText();
        assert.match(accepted, /0 eligible/);
        assert.doesNotMatch(accepted, /Eligible count unavailable|too large/);
        const diagnostics = {
            omitted_eligible: 5,
            omissions_truncated: true,
            omissions: [
                { id: "synthetic-old-event", reason: "optional_limit" },
                { id: "synthetic-large-event", reason: "budget" },
                { id: "synthetic-unrelated-event", reason: "not_relevant" },
            ],
        };
        await page.evaluate((d) => window.previewSelection(true, d), diagnostics);
        const selection = page.locator(".capture-context");
        await selection.locator("summary").click();
        const explanation = await selection.innerText();
        assert.match(explanation, /synthetic-old-event.*Optional slots filled/);
        assert.match(explanation, /synthetic-large-event.*Context budget/);
        assert.match(explanation, /synthetic-unrelated-event.*No relevance match/);
        assert.match(explanation, /3 of 5/);
        assert.match(explanation, /partial/i);
        await page.evaluate((d) => window.previewSelection(false, d), diagnostics);
        await selection.waitFor({ state: "detached" });
        assert.doesNotMatch(await page.locator("body").innerText(), /synthetic-old-event/);
        await page.close();
        console.log("PASS: retrieval refusal, accepted zero, scoped private omissions at", width);
    }
} finally {
    await browser.close();
}
