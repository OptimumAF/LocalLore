import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { createInterface } from "node:readline";
import { readFile, realpath, stat, mkdir } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { chromium } from "playwright";
import { ownedChromiumOptions } from "./owned-chromium.mjs";
import { DatabaseSync } from "node:sqlite";

const here = fileURLToPath(new URL(".", import.meta.url));
const mime = {
    ".html": "text/html",
    ".js": "text/javascript",
    ".css": "text/css",
    ".webp": "image/webp",
    ".png": "image/png",
    ".svg": "image/svg+xml",
    ".woff2": "font/woff2",
};
const delay = (ms) => new Promise((r) => setTimeout(r, ms));

function host(exe, profile) {
    const child = spawn(exe, ["--player-stdio", profile], {
        cwd: path.dirname(exe),
        windowsHide: true,
        stdio: ["pipe", "pipe", "pipe"],
    });
    let next = 0,
        stderr = "",
        ended = false;
    const pending = new Map();
    child.stderr.on("data", (s) => {
        stderr = (stderr + s).slice(-1400);
    });
    function fail(reason) {
        ended = true;
        for (const p of pending.values()) p.reject(reason);
        pending.clear();
    }
    child.once("error", fail);
    // The host can refuse a profile before the first RPC reaches stdin.
    // Drain stderr and let close report the native reason to pending calls.
    child.stdin.once("error", (error) => {
        ended = true;
        const timeout = setTimeout(() => fail(error), 1500);
        timeout.unref();
        child.once("close", () => clearTimeout(timeout));
    });
    const finished = new Promise((resolve) =>
        child.once("close", (code) => {
            fail(Error("Player host exited " + code + " " + stderr));
            resolve();
        }),
    );
    createInterface({ input: child.stdout }).on("line", (s) => {
        let msg;
        try {
            msg = JSON.parse(s);
        } catch {
            fail(Error("Unexpected stdio host output"));
            return;
        }
        const p = pending.get(String(msg.id));
        if (!p) return;
        pending.delete(String(msg.id));
        if (msg.error)
            p.reject(
                Error(
                    typeof msg.error === "string"
                        ? msg.error
                        : JSON.stringify(msg.error),
                ),
            );
        else p.resolve(msg.value);
    });
    async function call(cmd, args) {
        if (ended) throw Error("Host closed: " + stderr);
        const id = String(++next);
        return new Promise((resolve, reject) => {
            const timer = setTimeout(() => {
                pending.delete(id);
                reject(Error("Host timeout: " + cmd));
            }, 90000);
            timer.unref();
            pending.set(id, {
                resolve: (v) => {
                    clearTimeout(timer);
                    resolve(v);
                },
                reject: (e) => {
                    clearTimeout(timer);
                    reject(e);
                },
            });
            child.stdin.write(JSON.stringify({ id, cmd, args }) + "\n");
        });
    }
    return {
        call,
        pid: child.pid,
        async close() {
            child.stdin.end();
            const timer = setTimeout(() => child.kill(), 10000);
            await finished;
            clearTimeout(timer);
        },
    };
}

function pendingVoiceForDraft(profile, key, nextValue) {
    const prefix = "locallore.reader.draft.v1:";
    if (!key.startsWith(prefix) || !nextValue) return null;
    const next = JSON.parse(nextValue);
    if (next.attempt) return null;
    const prefs = new DatabaseSync(path.join(profile, "player-preferences-v1.sqlite"), { readOnly: true });
    try {
        const row = prefs.prepare("select value from player_preferences where preference_key=?").get(key);
        if (!row?.value) return null;
        const prior = JSON.parse(row.value);
        const turn = prior.text?.["dialogue:first-local-reply"];
        if (!turn || prior.attempt?.basis !== turn) return null;
        const [story, branch] = JSON.parse(key.slice(prefix.length));
        return { story, branch, turn };
    } finally {
        prefs.close();
    }
}

function sameScope(a, b) {
    return a && b && a.story === b.story && a.branch === b.branch;
}

function saved(profile, presentation, turn, scope, allowPending = false) {
    const shown = [...presentation.turns, ...(presentation.cited_turns ?? [])]
        .find((entry) => entry.turn === turn &&
            (!scope || sameScope(entry.original_scope, scope)));
    if (!shown) {
        if (allowPending) return null;
        throw Error("This turn is outside the open reader’s visible history.");
    }
    const origin = shown.original_scope;
    const db = new DatabaseSync(path.join(profile, "stories-v1.sqlite"), {
        readOnly: true,
    });
    let row, receipt, events, witnesses;
    try {
        row = db.prepare(
            "select story_id,branch_id,turn_id,status,response_json,canonical_kind from turns where turn_id=? and story_id=? and branch_id=?",
        ).get(turn, origin.story, origin.branch);
        if (row?.status !== "committed") {
            if (allowPending) return null;
            throw Error("Turn has no committed receipt.");
        }
        receipt = JSON.parse(row.response_json);
        const visible = new Set(shown.event_ids);
        events = receipt.events.filter(({ sequence }) => visible.has(sequence));
        if (!events.length || events.length !== visible.size ||
            events.some(({ sequence }, index) => sequence !== shown.event_ids[index])) {
            throw Error("The saved turn differs from the reader’s visible history.");
        }
        // Core also removes private checkpoint references inside a later public report.
        events = events.map((event) => event.outcome?.effect === "creator_dialogue"
            ? {
                ...event,
                outcome: shown.creator?.source === event.sequence
                    ? { ...shown.creator, effect: "creator_dialogue" }
                    : { effect: "creator_dialogue" },
            }
            : event);
        witnesses = events.map((e) => ({
            sequence: e.sequence,
            observers: db
                .prepare(
                    "select observer_id from event_witnesses where story_id=? and branch_id=? and sequence=? order by observer_id",
                )
                .all(row.story_id, row.branch_id, e.sequence)
                .map((w) => w.observer_id),
        }));
    } finally {
        db.close();
    }
    const end = receipt.events.at(-1)?.sequence;
    const visibleEnd = events.at(-1).sequence;
    const canForkAfter = shown.can_fork_after !== false && end === visibleEnd;
    const voice = canForkAfter
        ? savedVoice(profile, row, receipt.play, end, presentation, shown)
        : { provenance: "engine_authored", text: shown.narration };
    return {
        story: row.story_id,
        branch: row.branch_id,
        turnId: row.turn_id,
        end,
        visibleEnd,
        canForkAfter,
        addressed: events
            .filter((event) => event.outcome?.effect === "said")
            .map((event) => ({
                speaker: event.outcome.speaker,
                listeners: event.outcome.audience,
                sequence: event.sequence,
            })),
        changes: events.flatMap(({ outcome }) => {
            if (row.canonical_kind === "legacy_play" && outcome?.effect !== "said")
                return outcome ? [outcome] : [];
            return outcome?.gameplay || [];
        }),
        voice,
        witnesses,
        events,
    };
}

function savedVoice(profile, row, play, end, presentation, shown) {
    const prefs = new DatabaseSync(
        path.join(profile, "player-preferences-v1.sqlite"),
        { readOnly: true },
    );
    let voice = null;
    try {
        // Match the same turn as AuthoredResponse. Interpretation and
        // response history keys also end in the same revision number.
        const lookup = (kind, scope) => {
            const key = "locallore.reader.response.v1." + JSON.stringify([
                kind, scope.story, scope.branch, presentation.player.observer,
                row.turn_id, shown.event_ids[0] - 1, end,
            ]);
            const value = prefs.prepare("select value from player_preferences where preference_key=?").get(key)?.value;
            return value ? JSON.parse(value) : null;
        };
        const history = lookup("authored", presentation.scope);
        voice = history?.variants?.[history.selected]?.voice ??
            lookup("authored-model-v2", shown.original_scope) ?? null;
    } finally {
        prefs.close();
    }
    if (voice === null && play) {
        voice = {
            provenance: play.interpretation ?? "native_narration",
            text: play.narration?.text,
            model_profile: play.profile?.id,
            policy: play.policy,
            fallback: play.fallback,
            speaker: play.narration?.speaker,
        };
    } else if (voice === null && row.canonical_kind === "legacy_play") {
        voice = { provenance: "engine_authored" };
    }
    return voice;
}

export async function createPlayer(paths, options) {
    const exe = path.resolve(
        options.exe ||
            process.env.LOCALLORE_AGENT_EXE ||
            "LocalLore Desktop.exe",
    );
    const dist = await realpath(
        options.dist ||
            process.env.LOCALLORE_AGENT_DIST ||
            path.join(here, "dist"),
    );
    // A legacy GUI silently ignores unknown flags and opens a real window.
    // Check for the compiled entry point before starting any game process.
    const bytes = await readFile(exe);
    if (!bytes.includes(Buffer.from("--player-stdio")))
        throw Error(
            "This executable predates background play. Select a package with --player-stdio support.",
        );
    await stat(path.join(dist, "index.html"));
    const fingerprint = {
        exe,
        dist,
        executableSha256: createHash("sha256").update(bytes).digest("hex"),
        rendererSha256: createHash("sha256")
            .update(await readFile(path.join(dist, "app.js")))
            .digest("hex"),
    };
    const native = host(exe, paths.profile);
    let saveDir = paths.profile;
    let browser;
    try {
        if (
            bytes.includes(Buffer.from("player_assets")) ||
            options.verifyAssets
        ) {
            const embedded = await native.call("player_assets", {});
            // A previous player still reads the root even after a newer player
            // has created its own Library in this same profile.
            if (embedded.saveDirectory !== undefined) {
                if (embedded.saveDirectory !== "Library-v2")
                    throw Error("Unknown player save directory");
                saveDir = path.join(paths.profile, embedded.saveDirectory);
            }
            for (const name of ["app.js", "style.css"]) {
                const contents = await readFile(path.join(dist, name));
                const hash = createHash("sha256")
                    .update(contents)
                    .digest("hex");
                if (
                    hash !== embedded[name]?.sha256 ||
                    contents.length !== embedded[name]?.bytes
                )
                    throw Error(
                        "The selected renderer differs from the executable's embedded " +
                            name,
                    );
            }
            fingerprint.embeddedRendererVerified = true;
        }
        // Never connect to an existing browser, persistent user profile, or Steam.
        browser = await chromium.launch(await ownedChromiumOptions(chromium));
        const viewport = options.viewport || { width: 1100, height: 850 };
        if (
            ![viewport.width, viewport.height].every(
                (n) => Number.isInteger(n) && n >= 320 && n <= 3840,
            )
        )
            throw Error(
                "Choose a viewport between 320 and 3840 pixels per dimension.",
            );
        const captureOptions = options.video
            ? {
                  recordVideo: {
                      dir: path.join(paths.profile, "captures"),
                      size: viewport,
                  },
              }
            : {};
        const page = await browser.newPage({
            viewport,
            reducedMotion: "reduce",
            serviceWorkers: "block",
            ...captureOptions,
        });
        page.setDefaultTimeout(7500);
        const errors = [],
            submissions = [];
        let active = 0,
            lastCheckedTurn;
        let recoveringVoice = false, recoveredDraft;
        let readerBasis, readerPresentation;
        await page.route("**/*", async (route) => {
            const u = new URL(route.request().url());
            const name =
                decodeURIComponent(u.pathname).slice(1) || "index.html";
            if (
                u.origin !== "https://player.locallore.test" ||
                !/^[a-zA-Z0-9_/. -]+$/.test(name) ||
                name.split("/").includes("..")
            )
                return route.abort();
            const type = mime[path.extname(name)];
            if (!type) return route.abort();
            try {
                await route.fulfill({
                    contentType: type,
                    body: await readFile(path.join(dist, name)),
                });
            } catch {
                await route.abort();
            }
        });
        await page.exposeBinding(
            "__agentInvoke",
            async ({ frame }, cmd, args = {}) => {
                if (
                    frame !== page.mainFrame() ||
                    new URL(frame.url()).origin !==
                        "https://player.locallore.test"
                )
                    throw Error("Unexpected caller");
                active++;
                try {
                    let command;
                    if (cmd === "host_call") {
                        const wire =
                            typeof args.input === "string"
                                ? JSON.parse(args.input)
                                : args.input;
                        const body = wire?.command;
                        command = body;
                        if (
                            (body?.op === "submit" || body?.op === "free_text") &&
                            body.request?.turn
                        )
                            submissions.push({
                                turn: body.request.turn,
                                scope: body.request.scope,
                            });
                        if (body?.op === "turn_status" && body.turn)
                            lastCheckedTurn = body.turn;
                        if (submissions.length > 16) submissions.shift();
                    }
                    if (cmd === "creator_turn_voice" && args.turn)
                        lastCheckedTurn = args.turn;
                    let clearing;
                    if (recoveringVoice && cmd === "player_preferences" && args.changes) {
                        for (const [key, value] of Object.entries(args.changes)) {
                            clearing ||= pendingVoiceForDraft(saveDir, key, value);
                        }
                    }
                    const result = await native.call(cmd, args);
                    if (result?.status === "ok" && (
                        command?.op === "play_presentation_v2" ||
                        command?.op === "play_snapshot_v2"
                    )) {
                        const { session, scope, expected_revision } = command;
                        readerBasis = { session, scope, expected_revision };
                        readerPresentation = command.op === "play_presentation_v2" ? result.data : null;
                    }
                    if (clearing) recoveredDraft = clearing;
                    return result;
                } catch (error) {
                    errors.push(cmd + ": " + error.message);
                    if (errors.length > 12) errors.shift();
                    throw error;
                } finally {
                    active--;
                }
            },
        );
        await page.addInitScript(() => {
            window.__TAURI__ = {
                core: {
                    invoke: (cmd, args) => window.__agentInvoke(cmd, args),
                },
            };
        });
        await page.goto("https://player.locallore.test/");
        await page
            .getByRole("button", { name: "Discover", exact: true })
            .waitFor({ timeout: 30000 });
        const field = page.locator(".reader-compose-form textarea:visible");
        const button = (name) =>
            page.getByRole("button", { name, exact: true });
        async function settled() {
            for (let i = 0; i < 35; i++) {
                await delay(90);
                if (!active) {
                    await delay(100);
                    if (!active) break;
                }
            }
        }
        async function presentation() {
            if (!readerBasis || !(await field.isVisible()))
                throw Error("Open the episode in the reader to inspect a saved turn.");
            if (!readerPresentation) {
                const result = await native.call("host_call", {
                    input: JSON.stringify({
                        version: 1,
                        command: { op: "play_presentation_v2", ...readerBasis },
                    }),
                });
                if (result?.status !== "ok")
                    throw Error("The native player view is unavailable. Reopen the episode.");
                readerPresentation = result.data;
            }
            return readerPresentation;
        }
        async function view() {
            await settled();
            return {
                text: ((await page.locator("main").count())
                    ? await page.locator("main").last().innerText()
                    : await page.locator("body").innerText()
                ).slice(-16000),
                controls: await page.getByRole("button").evaluateAll((es) =>
                    es
                        .filter((e) => e.getClientRects().length)
                        .map((e) => e.getAttribute("aria-label") || e.innerText)
                        .filter(Boolean)
                        .slice(-120),
                ),
                draft: (await field.count())
                    ? await field.evaluate((e) => ({
                          text: e.value,
                          audience:
                              e.getAttribute("aria-label") ||
                              e.closest(".reader-compose")
                                  ?.querySelector(".reader-compose-context")
                                  ?.textContent?.trim() ||
                              e.labels?.[0]?.textContent?.trim(),
                          start: e.selectionStart,
                          end: e.selectionEnd,
                      }))
                    : null,
            };
        }
        async function navigate(name) {
            // Reading mode hides the navigation rail. Follow the same Back
            // action a player uses so the draft and bookmark are persisted.
            const destination = button(name);
            const back = page.locator(".shell-reader-header .shell-back");
            if (!(await destination.isVisible()) && (await back.isVisible()))
                await back.click();
            await destination.click();
        }

        async function run(command, a) {
            switch (command) {
                case "view":
                    return view();
                case "errors":
                    return [...errors];
                case "discover":
                case "library":
                case "studio":
                    await navigate(
                        {
                            discover: "Discover",
                            library: "Library",
                            studio: "Create",
                        }[command],
                    );
                    return view();
                case "title": {
                    if (typeof a.title !== "string" || !a.title.trim()) {
                        throw Error("Set title to a name listed in Discover.");
                    }
                    const card = page
                        .locator("button.shell-card")
                        .filter({ hasText: a.title });
                    if (await card.count()) await card.first().click();
                    else if (
                        (await page
                            .locator("#shell-feature-title")
                            .textContent()
                            .catch(() => "")) === a.title
                    )
                        await button("Story details").click();
                    else throw Error("Choose a title listed in Discover.");
                    return view();
                }
                case "begin":
                    await button(a.label || "Start story").click();
                    await field.waitFor({ timeout: 30000 });
                    return view();
                case "resume":
                    await navigate("Library");
                    // Imported episodes wait for their catalog to confirm the
                    // preferred branch. Read the settled accessible names, as
                    // the Library command does, before checking uniqueness.
                    await settled();
                    {
                        const target = page.getByRole("button", {
                            name: a.label || /^Continue .+ from /,
                            exact: Boolean(a.label),
                        });
                        if ((await target.count()) !== 1)
                            throw Error(
                                "Choose the exact Continue or Resume label from Library.",
                            );
                        await target.click();
                        await field.waitFor({ timeout: 30000 });
                        return view();
                    }
                case "click":
                    await button(a.name)
                        .nth(a.index || 0)
                        .click();
                    return view();
                case "details":
                    await page
                        .locator("summary")
                        .filter({ hasText: a.name })
                        .nth(a.index || 0)
                        .click();
                    return view();
                case "toggle":
                    await page
                        .getByRole("checkbox", { name: a.name, exact: true })
                        .setChecked(Boolean(a.checked));
                    return view();
                case "audience": {
                    const pane = page.locator(
                        "details.creator-conversation-audience",
                    );
                    if (!(await pane.count()))
                        throw Error(
                            "This scene has one available speaker. Use Who is here? or visit another location.",
                        );
                    if (!(await pane.evaluate((e) => e.open)))
                        await pane.locator("summary").click();
                    if (a.speaker)
                        await pane
                            .locator("select")
                            .selectOption({ label: a.speaker });
                    if (a.listeners !== undefined) {
                        if (!Array.isArray(a.listeners))
                            throw Error("listeners must be an array of names.");
                        const names = await pane
                            .locator("fieldset label")
                            .allTextContents();
                        const normalized = names.map((n) => n.trim());
                        if (a.listeners.some((n) => !normalized.includes(n)))
                            throw Error(
                                "A listener is absent. Available: " +
                                    normalized.join(", "),
                            );
                        for (const [i, n] of normalized.entries())
                            await pane
                                .getByRole("checkbox")
                                .nth(i)
                                .setChecked(a.listeners.includes(n));
                    }
                    return view();
                }
                case "fill": {
                    const box = page.getByRole("textbox", {
                        name: a.label,
                        exact: true,
                    });
                    const control = (await box.count())
                        ? box
                        : page.getByLabel(a.label, { exact: true });
                    await control.nth(a.index || 0).fill(a.text);
                    return view();
                }
                case "select":
                    await page
                        .getByRole("combobox", { name: a.label, exact: true })
                        .nth(a.index || 0)
                        .selectOption(a.value);
                    return view();
                case "draft":
                    await field.fill(a.text);
                    if (Number.isInteger(a.start) && Number.isInteger(a.end)) {
                        await field.evaluate((el, range) => {
                            el.setSelectionRange(range.start, range.end);
                            el.dispatchEvent(
                                new Event("select", { bubbles: true }),
                            );
                        }, a);
                    }
                    await settled();
                    return view();
                case "send": {
                    if (!(await field.isVisible()))
                        throw Error("Open a story in the reader before sending.");
                    if (a.after !== undefined) {
                        const current = (await presentation()).revision;
                        if (current !== a.after)
                            throw Error(
                                "The saved conversation has advanced. Inspect it before sending.",
                            );
                    }
                    if (a.text !== undefined) await field.fill(a.text);
                    const send = button(a.choice || "Send");
                    await send.waitFor({ timeout: 30000 });
                    if (!a.choice && await send.isDisabled()) {
                        // Loading can finish with a working model or an action
                        // the reader must take. Never click a recovery option
                        // or switch to story rules on the player's behalf.
                        const setup = page.locator(".reader-model-line").getByRole("button", {
                            name: /^(?:Recover|Set up|Start|Retry|Restart) local dialogue$/,
                        });
                        await send.and(page.locator(":enabled")).or(setup)
                            .first().waitFor({ timeout: 90000 });
                        if (await setup.isVisible() && await send.isDisabled())
                            return { ...(await view()), pending: true, committed: false };
                    }
                    const recovery = page
                        .locator(".reader-status")
                        .getByRole("button", {
                            name: /^(Retry local reply|Use the story’s response|Check last turn|Reload conversation)$/,
                        });
                    const retrying = a.choice && (await recovery.count()) > 0;
                    const before = await page
                        .locator('li[id^="reader-turn-"]')
                        .evaluateAll((rows) => rows.at(-1)?.id ?? null);
                    const initial = submissions.at(-1);
                    recoveringVoice = Boolean(retrying);
                    recoveredDraft = null;
                    await send.click({ timeout: 90000 });
                    await page.waitForFunction(
                        ({ before, retrying }) => {
                            const list = document.querySelectorAll(
                                'li[id^="reader-turn-"]',
                            );
                            const composer = document.querySelector("#creator-message");
                            // A recovered voice is attached to the existing exchange. The
                            // reader clears its durable pending draft only after saving it.
                            if (retrying && before && list[list.length - 1]?.id === before &&
                                composer && !composer.disabled && composer.value === "" &&
                                !document.querySelector(".authored-turn-recovery button")) return true;
                            return (
                                (list.length &&
                                    list[list.length - 1].id !== before) ||
                                Boolean(
                                    document.querySelector(
                                        ".authored-interpretation, .reader-clarification",
                                    ),
                                ) ||
                                [
                                    ...document.querySelectorAll(
                                        ".reader-status button",
                                    ),
                                ].some((e) =>
                                    /^(Retry local reply|Check last turn|Reload conversation|Retry turn)$/.test(
                                        e.innerText.trim(),
                                    ),
                                ) ||
                                [
                                    ...document.querySelectorAll(
                                        '[role="alert"]',
                                    ),
                                ].some((e) => e.innerText.trim())
                            );
                        },
                        { before, retrying: Boolean(retrying) },
                        { timeout: 125000 },
                    );
                    await settled();
                    recoveringVoice = false;
                    const submission = submissions.at(-1);
                    const id = retrying
                        ? recoveredDraft?.turn || lastCheckedTurn || submission?.turn
                        : submission?.turn;
                    if (await recovery.count()) {
                        const state = await view();
                        if (
                            id &&
                            (id !== initial?.turn || retrying) &&
                            state.controls.includes("Retry local reply")
                        )
                            return {
                                pending: true,
                                committed: true,
                                turnId: id,
                                ...state,
                            };
                        return { pending: true, ...state };
                    }
                    if (!id || (id === initial?.turn && !retrying))
                        return { pending: true, ...(await view()) };
                    const scope = recoveredDraft ?? (submission?.turn === id ? submission.scope : undefined);
                    const rec = saved(saveDir, await presentation(), id, scope, true);
                    if (!rec) return { ...(await view()), pending: true, committed: false };
                    const visible = await page
                        .locator(
                            "#reader-turn-" +
                                rec.visibleEnd +
                                " .reader-turn-response",
                        )
                        .innerText();
                    const reply = await page
                        .locator(
                            "#reader-turn-" +
                                rec.visibleEnd +
                                " .reader-turn-response .reader-voice-body",
                        )
                        .evaluateAll((es) =>
                            es.map((e) => ({
                                speaker: e.querySelector(
                                    ".reader-voice-name strong",
                                )?.textContent,
                                text: [
                                    ...e.querySelectorAll(".reader-voice-copy"),
                                ]
                                    .map((t) => t.innerText)
                                    .join("\n"),
                            })),
                        );
                    return { ...rec, visible, reply };
                }
                case "record":
                    return saved(saveDir, await presentation(), a.turn);
                case "source":
                    await page
                        .locator("#reader-turn-" + Number(a.end))
                        .getByRole("button", { name: /^Read / })
                        .first()
                        .click();
                    return view();
                case "viewport":
                    await page.setViewportSize({
                        width: a.width,
                        height: a.height,
                    });
                    return view();
                case "layout":
                    return page.evaluate(() => {
                        const focus = document.activeElement;
                        const composer = document.querySelector(
                            ".reader-compose-form textarea",
                        );
                        const bounds = composer?.getBoundingClientRect();
                        const history =
                            document.querySelector(".reader-history");
                        const frame = history?.getBoundingClientRect();
                        return {
                            width: innerWidth,
                            height: innerHeight,
                            documentWidth: document.documentElement.scrollWidth,
                            historyHeight: history?.clientHeight,
                            historyScroll: history?.scrollTop,
                            composer: bounds?.toJSON(),
                            composerVisible: bounds
                                ? bounds.bottom <= innerHeight + 1 &&
                                  bounds.left >= 0 &&
                                  bounds.right <= innerWidth + 1
                                : null,
                            focus:
                                focus?.getAttribute("aria-label") ||
                                focus?.textContent?.slice(0, 80),
                            focusId: focus?.id,
                            historyTabStops: [
                                ...document.querySelectorAll(
                                    ".reader-history :is(button:enabled,a[href],summary,[tabindex])",
                                ),
                            ].filter(
                                (element) =>
                                    element.tabIndex >= 0 &&
                                    element.getClientRects().length,
                            ).length,
                            anchor: [
                                ...document.querySelectorAll(
                                    'li[id^="reader-turn-"]',
                                ),
                            ]
                                .filter((e) => {
                                    const r = e.getBoundingClientRect();
                                    return (
                                        frame &&
                                        r.bottom > frame.top &&
                                        r.top < frame.bottom
                                    );
                                })
                                .map((e) => e.id)
                                .at(-1),
                        };
                    });
                case "key":
                    if (
                        ![
                            "Tab",
                            "Shift+Tab",
                            "Escape",
                            "Enter",
                            "Space",
                            "ArrowDown",
                            "ArrowUp",
                            "Home",
                            "End",
                            "PageDown",
                            "PageUp",
                        ].includes(a.key)
                    )
                        throw Error("Unknown reader key.");
                    await page.keyboard.press(a.key);
                    return view();
                case "capture": {
                    if (!/^[a-z0-9_-]{1,70}$/.test(a.name))
                        throw Error("Use a simple capture name.");
                    const directory = path.join(paths.profile, "captures");
                    await mkdir(directory, { recursive: true });
                    const file = path.join(directory, a.name + ".png");
                    await page.screenshot({ path: file });
                    return { file };
                }
                case "inspect":
                    return {
                        tree: await page.locator("body").ariaSnapshot(),
                        focus: await page.evaluate(() =>
                            document.activeElement?.outerHTML.slice(0, 400),
                        ),
                    };
                default:
                    throw Error("Unknown player command " + command);
            }
        }
        return {
            run,
            identity: { ...fingerprint, hostPid: native.pid },
            async close() {
                await settled();
                await page.context().close();
                await browser.close();
                await native.close();
            },
        };
    } catch (error) {
        await browser?.close();
        await native.close();
        throw error;
    }
}
