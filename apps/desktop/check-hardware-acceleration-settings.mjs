// Run from apps/desktop. Real Settings controls and controller; synthetic native replies.
import assert from "node:assert/strict";
import { build } from "esbuild";
import { chromium } from "playwright";
import { fileURLToPath } from "node:url";
import { ownedChromiumOptions } from "./owned-chromium.mjs";

const bundle = await build({
    stdin: {
        resolveDir: fileURLToPath(new URL(".", import.meta.url)),
        contents: `
            import { useSyncExternalStore } from "react";
            import { createRoot } from "react-dom/client";
            import { Controller } from "./ui/controller";
            import { initializePlayerPreferences } from "./ui/desktop-preferences";
            import { PlayerModelSettings } from "./ui/PlayerModelSettings";

            const commands = [];
            let report = {
                phase: "loaded", loaded: true, resident: true, imported: true,
                bundled: true, error: null,
            };
            let settle;
            const controller = new Controller({
                async native(command, args) {
                    if (command === "model_status") return report;
                    if (command === "dialogue_model_catalog") throw Error("Unsupported");
                    commands.push([command, args]);
                    await new Promise((resolve, reject) => { settle = { resolve, reject }; });
                    return report;
                },
                async call(command) { throw Error("Unexpected host call: " + command.op); },
            });
            controller.setDraft("Preserve this unsent line.");
            function Settings() {
                const state = useSyncExternalStore(controller.subscribe, controller.get);
                return <PlayerModelSettings controller={controller} state={state} />;
            }
            void initializePlayerPreferences(async () => ({})).then(() => {
                createRoot(document.getElementById("root")).render(<Settings />);
            });
            window.fixture = {
                async publish(delta) {
                    report = { ...report, ...delta };
                    await controller.refreshModel();
                },
                complete(delta) {
                    report = { ...report, ...delta };
                    settle.resolve();
                },
                fail() { settle.reject(new Error("WorkerUnavailable")); },
                commands,
                draft: () => controller.get().draft,
            };
        `,
        loader: "tsx",
    },
    bundle: true,
    jsx: "automatic",
    write: false,
});

const browser = await chromium.launch(await ownedChromiumOptions(chromium));
try {
    const page = await browser.newPage();
    page.setDefaultTimeout(5000);
    const pageErrors = [];
    page.on("pageerror", (error) => pageErrors.push(error));
    const origin = "https://locallore.test/";
    await page.route("**/*", (route) =>
        route.request().url() === origin
            ? route.fulfill({
                  contentType: "text/html",
                  body: '<div id="root"></div>',
              })
            : route.abort(),
    );
    await page.goto(origin);
    await page.addScriptTag({ content: bundle.outputFiles[0].text });
    assert.deepEqual(pageErrors, []);

    const mode = page.getByRole("combobox", { name: "Hardware acceleration" });
    const retry = page.getByRole("button", { name: "Retry acceleration" });
    const status = page.locator(".player-model-status");
    const recovery = page.getByText(
        "The included model is still available as a fallback.",
    );
    const publish = (delta) =>
        page.evaluate((value) => window.fixture.publish(value), delta);
    const complete = (delta) =>
        page.evaluate((value) => window.fixture.complete(value), delta);

    await status.filter({ hasText: "Active on this device" }).waitFor();
    assert.equal(await mode.count(), 0, "legacy status has no controls");
    assert.equal(await retry.count(), 0);

    await publish({
        hardware_acceleration: "auto",
        backend: "vulkan",
        device: "Fixture GPU",
    });
    await status
        .filter({ hasText: "Active backend: Vulkan — Fixture GPU" })
        .waitFor();
    assert.equal(await mode.inputValue(), "auto");
    await mode.selectOption("cpu_only");
    assert.equal(await mode.isDisabled(), true);
    assert.equal(await retry.isDisabled(), true);
    await complete({
        hardware_acceleration: "cpu_only",
        backend: "cpu",
        device: null,
    });
    await status.filter({ hasText: "Active backend: CPU" }).waitFor();
    assert.equal(await mode.inputValue(), "cpu_only");
    assert.equal(await retry.isDisabled(), true, "retry respects CPU only");

    await mode.selectOption("auto");
    await complete({
        hardware_acceleration: "auto",
        acceleration_status: "Fixture Vulkan probe failed; using CPU.",
    });
    await page.getByText("Acceleration details").click();
    await page.getByText("Fixture Vulkan probe failed; using CPU.").waitFor();
    assert.match(await status.textContent(), /Active backend: CPU/);
    await retry.click();
    await page.evaluate(() => window.fixture.fail());
    await page
        .getByRole("alert")
        .filter({ hasText: "Could not retry hardware acceleration." })
        .waitFor();

    await retry.click();
    await complete({
        backend: "vulkan",
        device: "Fixture GPU",
        acceleration_status: null,
    });
    await status
        .filter({ hasText: "Active backend: Vulkan — Fixture GPU" })
        .waitFor();
    assert.equal(await page.getByRole("alert").count(), 0);
    assert.deepEqual(await page.evaluate(() => window.fixture.commands), [
        ["set_hardware_acceleration", { mode: "cpu_only" }],
        ["set_hardware_acceleration", { mode: "auto" }],
        ["retry_hardware_acceleration", {}],
        ["retry_hardware_acceleration", {}],
    ]);
    assert.equal(
        await page.evaluate(() => window.fixture.draft()),
        "Preserve this unsent line.",
    );

    await publish({ bundled: false, bundled_available: true });
    assert.equal(
        await recovery.count(),
        0,
        "no recovery offer for an active model",
    );
    await publish({
        phase: "failed",
        loaded: false,
        resident: false,
        error: "ModelInvalid",
    });
    await recovery.waitFor();
    assert.match(await status.textContent(), /Model needs attention/);
    await page.getByRole("button", { name: "Use included model" }).click();
    await complete({
        bundled: true,
        loaded: true,
        resident: true,
        phase: "loaded",
        backend: "cpu",
        error: null,
    });
    await status.filter({ hasText: "Active backend: CPU" }).waitFor();
    assert.deepEqual(await page.evaluate(() => window.fixture.commands.at(-1)), [
        "use_bundled_model",
        {},
    ]);
    await publish({ bundled: true });
    await recovery.waitFor({ state: "detached" });
    await publish({
        bundled: false,
        loaded: false,
        resident: false,
        phase: "failed",
        error: "ModelInvalid",
        import_failure_stage: "verification",
    });
    await page
        .getByText("The selected file did not match", { exact: false })
        .waitFor();
    assert.equal(
        await recovery.count(),
        0,
        "no fallback offer on failed import",
    );
    for (const picker of [true, false]) {
        await publish({
            bundled: true,
            phase: "failed",
            error: "Avx2Unavailable",
            import_failure_stage: undefined,
            file_picker_available: picker,
        });
        const issue = page.getByRole("alert").filter({ hasText: "AVX2" });
        await issue.waitFor();
        assert.match(await issue.innerText(), /Tools and choose Play with story rules only/);
        assert.doesNotMatch(await issue.innerText(), /Steam|ZIP|OpenMP|Redistributable/);
    }
    await publish({ error: "WorkerUnavailable" });
    await page.getByRole("alert").filter({ hasText: "OpenMP" }).waitFor();
    assert.equal(await page.getByText(/AVX2/).count(), 0);
    assert.equal(await page.evaluate(() => window.fixture.draft()), "Preserve this unsent line.");
    assert.deepEqual(pageErrors, []);
    console.log(
        "PASS: hardware settings, active backend, retry, recovery visibility, and retained draft.",
    );
} finally {
    await browser.close();
}
