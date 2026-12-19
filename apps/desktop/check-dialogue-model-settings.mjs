// Real Chromium settings controls/controller with synthetic native replies.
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
            import { useLayoutEffect, useRef, useSyncExternalStore } from "react";
            import { createRoot } from "react-dom/client";
            import { Controller } from "./ui/controller";
            import { PlayerModelSettings } from "./ui/PlayerModelSettings";

            const commands = [];
            let report = {
                phase: "loaded", loaded: true, resident: true, imported: true,
                bundled: true, bundled_available: true, percent: 100,
                operation_id: 5, error: null
            };
            let catalog = null;
            let settle;
            let polls = 0;
            const controller = new Controller({
                async native(command, args) {
                    if (command === "model_status") {
                        polls++;
                        return report;
                    }
                    if (command === "dialogue_model_catalog") {
                        if (!catalog) throw Error("Unsupported");
                        return catalog;
                    }
                    commands.push([command, args]);
                    if (command === "model_cancel") {
                        report = { ...report, phase: "loaded", operation_detail: undefined };
                        settle.reject(Error("Cancelled"));
                        return report;
                    }
                    await new Promise((resolve, reject) => { settle = { resolve, reject }; });
                    return report;
                },
                async call(command) { throw Error("Unexpected host call: " + command.op); },
            });
            controller.setDraft("Keep this private line.");
            function Settings() {
                const dialog = useRef(null);
                useLayoutEffect(() => { dialog.current.showModal(); }, []);
                const state = useSyncExternalStore(controller.subscribe, controller.get);
                return <dialog ref={dialog} aria-label="Settings">
                    <PlayerModelSettings controller={controller} state={state} />
                </dialog>;
            }
            createRoot(document.getElementById("root")).render(<Settings />);
            window.fixture = {
                publish(delta) { report = { ...report, ...delta }; },
                catalog(value) { catalog = value; },
                complete(delta) {
                    report = { ...report, ...delta };
                    settle.resolve();
                },
                commands,
                polls: () => polls,
                draft: () => controller.get().draft,
                visibleError: () => controller.get().visibleError,
            };
        `,
    },
    bundle: true,
    jsx: "automatic",
    write: false,
});

const browser = await chromium.launch(await ownedChromiumOptions(chromium));
try {
    const page = await browser.newPage({ locale: "en-US" });
    page.setDefaultTimeout(5000);
    const errors = [];
    page.on("pageerror", (error) => errors.push(error));
    const origin = "https://locallore.test";
    await page
        .context()
        .grantPermissions(["clipboard-read", "clipboard-write"], { origin });
    await page.route("**/*", (route) =>
        route.request().url() === `${origin}/`
            ? route.fulfill({
                  contentType: "text/html",
                  body: '<div id="root"></div>',
              })
            : route.abort(),
    );
    await page.goto(origin);
    await page.addScriptTag({ content: bundle.outputFiles[0].text });
    const commands = () => page.evaluate(() => window.fixture.commands);
    const publish = (value) =>
        page.evaluate((delta) => window.fixture.publish(delta), value);
    const complete = (value) =>
        page.evaluate((delta) => window.fixture.complete(delta), value);
    const catalog = (value) =>
        page.evaluate((value) => window.fixture.catalog(value), value);
    const refresh = page.getByRole("button", { name: "Refresh status" });
    const bundled = {
        id: "bundled",
        name: "Fixture included Qwen",
        bytes: 640000000,
        installed: true,
        selected: true,
        preview: false,
        source: "Included in the installation",
        notice: "",
    };
    const gemma = {
        id: "gemma3-4b",
        name: "Fixture Gemma 3",
        bytes: 2489757856,
        installed: false,
        selected: false,
        preview: true,
        source: "Fixture publisher revision",
        notice: "https://publisher.test/terms",
    };
    const auto = {
        mode: "auto",
        requested_tokens: 4096,
        effective_tokens: 4096,
        max_tokens: 12288,
        supported_tokens: 8192,
    };
    const current = (free_bytes, models = [bundled, gemma]) =>
        catalog({ models, free_bytes });
    const gemmaCard = page.getByRole("article", { name: gemma.name });
    const bundledCard = page.getByRole("article", { name: bundled.name });
    const acquire = gemmaCard.getByRole("button", { name: "Get free model" });
    const importFile = gemmaCard.getByRole("button", {
        name: "Import downloaded GGUF…",
    });
    const cancel = page.getByRole("button", { name: "Cancel model operation" });
    const contextMode = page.getByRole("switch", { name: "Manual context" });
    const slider = page.getByRole("slider");
    const apply = page.getByRole("button", { name: "Apply and test" });

    await page.getByText("Active on this device", { exact: true }).waitFor();
    assert.equal(await gemmaCard.count(), 0);
    assert.equal(await contextMode.count(), 0);
    assert.equal(
        await page.evaluate(() => window.fixture.visibleError()),
        null,
    );

    await current(100);
    await publish({ context_window: auto });
    await refresh.click();
    await gemmaCard.getByText("Preview", { exact: true }).waitFor();
    await gemmaCard.getByText("Not installed · 2,489,757,856 bytes").waitFor();
    await page.getByText("Free space: 100 bytes").waitFor();
    assert.equal(await acquire.isDisabled(), true);
    await catalog({
        free_bytes: 80_000_000,
        models: [
            bundled,
            {
                ...gemma,
                download_bytes: 4096,
                download_space: 67_112_960,
                import_space: 2_556_866_720,
            },
        ],
    });
    await refresh.click();
    await page.getByText("Free space: 80,000,000 bytes").waitFor();
    assert.equal(await acquire.isEnabled(), true);
    assert.equal(await importFile.isDisabled(), true);
    await current(5000000000);
    await refresh.click();
    await acquire.click();
    const consent = page.getByRole("dialog", { name: "Get Fixture Gemma 3?" });
    await consent.getByText("Source: Fixture publisher revision").waitFor();
    assert.equal(
        await consent
            .getByRole("link", { name: gemma.notice })
            .getAttribute("href"),
        gemma.notice,
    );
    await consent.getByRole("button", { name: "Copy notice link" }).click();
    await consent.getByText("Notice link copied.").waitFor();
    assert.equal(
        await page.evaluate(() => navigator.clipboard.readText()),
        gemma.notice,
    );
    await page.keyboard.press("Escape");
    await consent.waitFor({ state: "detached" });
    assert.equal(
        await acquire.evaluate((element) => document.activeElement === element),
        true,
    );
    assert.deepEqual(await commands(), []);

    await acquire.click();
    await consent.getByRole("button", { name: "Agree and download" }).click();
    await cancel.waitFor();
    assert.equal(
        await cancel.isDisabled(),
        true,
        "cancel waits for the native operation ID",
    );
    const beforePoll = await page.evaluate(() => window.fixture.polls());
    await publish({
        phase: "copying",
        percent: 37,
        operation_id: 6,
        operation_detail: "Downloading preview model.",
    });
    await page.getByText("Downloading preview model.").waitFor();
    assert.equal(
        await page.getByRole("progressbar").getAttribute("value"),
        "37",
    );
    assert.ok((await page.evaluate(() => window.fixture.polls())) > beforePoll);
    await cancel.click();
    await page
        .getByText("Model operation cancelled.", { exact: true })
        .waitFor();
    assert.deepEqual(await commands(), [
        ["install_dialogue_model", { modelId: gemma.id, consent: true }],
        ["model_cancel", { operationId: 6 }],
    ]);
    await bundledCard.getByText("Selected · 640,000,000 bytes").waitFor();

    await importFile.click();
    const importConsent = page.getByRole("dialog", {
        name: "Import Fixture Gemma 3?",
    });
    await importConsent
        .getByText("Choose a previously downloaded GGUF", { exact: false })
        .waitFor();
    assert.equal(
        await importConsent.getByRole("link").getAttribute("href"),
        gemma.notice,
    );
    await importConsent
        .getByRole("button", { name: "Back", exact: true })
        .click();
    assert.equal(
        (await commands()).length,
        2,
        "declining import never opens a picker",
    );
    await importFile.click();
    await importConsent
        .getByRole("button", { name: "Agree and choose file" })
        .click();
    await publish({
        phase: "choosing",
        operation_id: 7,
        operation_detail: undefined,
    });
    await page.getByText("Waiting for you to choose a file").waitFor();
    assert.equal(
        await cancel.isDisabled(),
        true,
        "the native picker owns cancellation",
    );
    await complete({
        phase: "loaded",
        operation_detail: "The selected GGUF did not match the pinned file.",
        error: "ModelInvalid",
    });
    await page
        .getByRole("alert")
        .filter({ hasText: "did not match the pinned file" })
        .waitFor();
    await bundledCard.getByText("Selected · 640,000,000 bytes").waitFor();

    await acquire.click();
    await consent.getByRole("button", { name: "Agree and download" }).click();
    await publish({
        phase: "checking",
        operation_id: 8,
        error: null,
        operation_detail: "Verifying the downloaded file.",
    });
    await page.getByText("Verifying the downloaded file.").waitFor();
    await publish({
        phase: "loading",
        operation_detail: "Checking and switching model.",
    });
    await page.getByText("Checking and switching model.").waitFor();
    const installed = { ...gemma, installed: true };
    await current(null, [
        { ...bundled, selected: false },
        { ...installed, selected: true },
    ]);
    await complete({
        phase: "loaded",
        bundled: false,
        operation_detail: "Preview ready.",
    });
    await gemmaCard.getByText("Selected · 2,489,757,856 bytes").waitFor();
    assert.equal(
        await gemmaCard.getByRole("button", { name: "Remove model" }).count(),
        0,
    );
    await bundledCard
        .getByRole("button", { name: "Use included model" })
        .click();
    await current(null, [bundled, installed]);
    await complete({
        phase: "loaded",
        bundled: true,
        operation_id: 9,
        operation_detail: undefined,
    });
    await gemmaCard.getByRole("button", { name: "Use this model" }).waitFor();
    await gemmaCard.getByRole("button", { name: "Remove model" }).click();
    await current(null);
    await complete({ phase: "loaded", operation_id: 10 });
    await acquire.waitFor();
    assert.deepEqual((await commands()).slice(2), [
        ["import_dialogue_model", { modelId: gemma.id, consent: true }],
        ["install_dialogue_model", { modelId: gemma.id, consent: true }],
        ["select_dialogue_model", { modelId: bundled.id }],
        ["remove_dialogue_model", { modelId: gemma.id }],
    ]);

    await page
        .getByText("Last verified on this setup: 8,192 tokens.")
        .waitFor();
    await contextMode.check();
    assert.equal(await slider.inputValue(), "8192");
    assert.equal(await slider.getAttribute("min"), "4096");
    assert.equal(await slider.getAttribute("max"), "12288");
    assert.equal(await slider.getAttribute("step"), "1024");
    await slider.press("ArrowRight");
    await slider.press("ArrowRight");
    assert.equal(await slider.getAttribute("aria-valuetext"), "10,240 tokens");
    assert.equal(
        (await commands()).length,
        6,
        "drag/keyboard edits do not call native",
    );
    await apply.click();
    await publish({
        phase: "checking",
        operation_id: 11,
        operation_detail: "Testing context.",
    });
    await page.getByText("Testing context.").waitFor();
    assert.equal(await slider.isDisabled(), true);
    await complete({
        phase: "loaded",
        operation_detail: "Not enough free memory. Try 8,192 tokens or Auto.",
    });
    await page
        .getByRole("alert")
        .filter({ hasText: "Not enough free memory." })
        .waitFor();
    assert.equal(await slider.inputValue(), "10240", "refusal keeps the draft");
    await page
        .getByText("Requested: 4,096 tokens (Auto). In use: 4,096 tokens.")
        .waitFor();
    await slider.press("ArrowLeft");
    await slider.press("ArrowLeft");
    await apply.click();
    const manual = {
        ...auto,
        mode: "manual",
        requested_tokens: 8192,
        effective_tokens: 8192,
    };
    await complete({
        context_window: manual,
        operation_id: 12,
        operation_detail: undefined,
    });
    await page
        .getByText("Requested: 8,192 tokens (Manual). In use: 8,192 tokens.")
        .waitFor();
    await contextMode.uncheck();
    assert.equal(await slider.count(), 0);
    await apply.click();
    await complete({ context_window: auto, operation_id: 13 });
    await page
        .getByText("Requested: 4,096 tokens (Auto). In use: 4,096 tokens.")
        .waitFor();
    assert.deepEqual((await commands()).slice(6), [
        ["set_context_window", { mode: "manual", tokens: 10240 }],
        ["set_context_window", { mode: "manual", tokens: 8192 }],
        ["set_context_window", { mode: "auto" }],
    ]);
    const wider = { ...auto, max_tokens: 32768 };
    await publish({ context_window: wider });
    await refresh.click();
    await contextMode.check();
    await page.getByText("32K", { exact: true }).waitFor();
    assert.equal(await slider.getAttribute("max"), "32768");
    await slider.press("End");
    assert.equal(await slider.inputValue(), "32768");
    await apply.click();
    await complete({
        context_window: {
            ...wider,
            mode: "manual",
            requested_tokens: 32768,
            effective_tokens: 32768,
        },
        operation_id: 14,
    });
    await page
        .getByText("Requested: 32,768 tokens (Manual). In use: 32,768 tokens.")
        .waitFor();
    assert.deepEqual((await commands()).at(-1), [
        "set_context_window",
        { mode: "manual", tokens: 32768 },
    ]);
    await page.evaluate(() => {
        window.__TAURI_INTERNALS__ = {};
    });
    await publish({
        context_window: {
            ...auto,
            max_tokens: 4096,
            supported_tokens: undefined,
        },
    });
    await refresh.click();
    await gemmaCard
        .getByText("Copy the link to open it in your browser.")
        .waitFor();
    assert.equal(
        await gemmaCard.getByRole("link").count(),
        0,
        "native window blocks external navigation",
    );
    assert.equal(
        await gemmaCard.getByText(gemma.notice, { exact: false }).count(),
        1,
    );
    assert.equal(await contextMode.isDisabled(), true);
    assert.equal(await slider.count(), 0);

    const capped = { ...auto, max_tokens: 4096, supported_tokens: undefined };
    await publish({
        context_window: { ...capped, mode: "manual", requested_tokens: 8192 },
    });
    await refresh.click();
    await page
        .getByText("Requested: 8,192 tokens (Manual). In use: 4,096 tokens.")
        .waitFor();
    await page.getByText("The larger context window is still saved.").waitFor();
    await page.getByText(/To save 4,096 tokens instead, choose Auto/).waitFor();
    assert.equal(await contextMode.isEnabled(), true);
    assert.equal(await slider.count(), 0);
    assert.equal(await apply.isDisabled(), true);
    await contextMode.uncheck();
    assert.equal(await apply.isEnabled(), true);
    await contextMode.check();
    assert.equal(await apply.isDisabled(), true);
    await contextMode.uncheck();
    await apply.click();
    await complete({ context_window: capped, operation_id: 15 });
    await page
        .getByText("Requested: 4,096 tokens (Auto). In use: 4,096 tokens.")
        .waitFor();
    assert.deepEqual((await commands()).at(-1), [
        "set_context_window",
        { mode: "auto" },
    ]);
    assert.equal(await contextMode.isDisabled(), true);
    assert.equal(await page.getByText("The larger context window is still saved.").count(), 0);

    await catalog({ models: [bundled, gemma], free_bytes: null, manage_files: false });
    await refresh.click();
    await page.getByText(/This background session can switch between models/).waitFor();
    await gemmaCard.getByText("Not installed · 2,489,757,856 bytes").waitFor();
    assert.equal(await acquire.count(), 0);
    assert.equal(await importFile.count(), 0);
    await catalog({ models: [bundled, installed], free_bytes: null, manage_files: false });
    await refresh.click();
    await gemmaCard.getByText("Installed · 2,489,757,856 bytes").waitFor();
    assert.equal(await gemmaCard.getByRole("button", { name: "Remove model" }).count(), 0);
    await gemmaCard.getByRole("button", { name: "Use this model" }).click();
    await catalog({
        models: [{ ...bundled, selected: false }, { ...installed, selected: true }],
        free_bytes: null,
        manage_files: false,
    });
    await complete({ phase: "loaded", bundled: false, operation_id: 16 });
    await gemmaCard.getByText("Selected · 2,489,757,856 bytes").waitFor();
    assert.deepEqual((await commands()).at(-1), [
        "select_dialogue_model", { modelId: gemma.id },
    ]);
    assert.equal(await bundledCard.getByRole("button", { name: "Use included model" }).isEnabled(), true);

    // The generic file picker capability is independent of the optional catalog.
    await catalog(null);
    await publish({
        file_picker_available: false,
        bundled: true,
        imported: false,
        resident: false,
        loaded: false,
        phase: "failed",
        error: "ModelInvalid",
        operation_id: 17,
    });
    await refresh.click();
    const recovery = "Keep your existing saves and player data.";
    await page.getByRole("alert").filter({ hasText: recovery }).waitFor();
    const chooseFile = page.getByRole("button", { name: "Choose model file…" });
    const loadModel = page.getByRole("button", { name: "Load model", exact: true });
    assert.equal(await chooseFile.count(), 0);
    assert.equal(await loadModel.count(), 0);
    await gemmaCard.waitFor({ state: "detached" });

    await publish({ imported: true, phase: "unloaded", error: null });
    await refresh.click();
    await loadModel.waitFor();
    assert.equal(await chooseFile.count(), 0);
    await loadModel.click();
    await complete({ phase: "loaded", loaded: true, resident: true, operation_id: 18 });
    await page.getByRole("button", { name: "Unload model", exact: true }).waitFor();
    assert.deepEqual((await commands()).at(-1), ["model_load", {}]);

    await publish({
        file_picker_available: true,
        imported: false,
        resident: false,
        loaded: false,
        phase: "failed",
        error: "ModelInvalid",
    });
    await refresh.click();
    await chooseFile.waitFor();
    assert.equal(await chooseFile.isEnabled(), true);
    assert.equal(
        await page.evaluate(() => window.fixture.draft()),
        "Keep this private line.",
    );
    assert.deepEqual(errors, []);
    console.log(
        `PASS: dialogue model Settings and context-window lifecycle in Chromium ${browser.version()}.`,
    );
} finally {
    await browser.close();
}
