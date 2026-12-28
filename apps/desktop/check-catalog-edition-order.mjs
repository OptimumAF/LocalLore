// Exercise both production catalogs with the same installed editions.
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
            import { flushSync } from "react-dom";
            import { Discover, PersonalLibrary } from "./ui/ShellCatalog";
            import { defaultFeaturedStory } from "./ui/featured-story";
            import { initializeCreatorLibrary } from "./ui/creator-library";
            import { creatorStorageKey, initializePlayerPreferences } from "./ui/desktop-preferences";
            const root = createRoot(document.querySelector("main"));
            const titles = [2, 10, 1, 10].map((edition, index) => ({
                ...defaultFeaturedStory,
                id: "story-" + String(index + 1).repeat(8),
                scope: { story: "original-story-" + index, branch: "main" },
                title: "Compass",
                publication: {
                    titleId: "a".repeat(32), edition,
                    creator: "Studio Foundry",
                    credits: index === 3 ? "Illustrations by Zoë" : "Map by Nia",
                },
            }));
            window.collide = () => {
                titles[1].id = "1".repeat(24) + "deadbeef";
                titles[3].id = "2".repeat(24) + "deadbeef";
            };
            window.installSources = async () => {
                titles[2].title = "Compass 1984";
                titles[2].description = "Workshop item 81 Local title reference: story-22222222 Package title ID: " + "b".repeat(32);
                const workshopSources = [
                    { localId: titles[0].id, item: "810" },
                    { localId: titles[1].id, item: "81" },
                    { localId: titles[3].id, item: "81" },
                    { localId: titles[3].id, item: "18446744073709551615" },
                    { localId: defaultFeaturedStory.id, item: "671" },
                ];
                await initializePlayerPreferences(async () => ({
                    generation: 0,
                    values: { [creatorStorageKey]: JSON.stringify({ version: 1, titles: [], workshopSources }) },
                }));
                initializeCreatorLibrary();
            };
            window.browse = (library, alphabetical, query = "Compass") => {
                const props = {
                    titles, filter: "stories", query,
                    items: titles.map(title => ({
                        title, branch: "main", recentKey: title.id, revision: 1,
                    })),
                    onDetails: () => {},
                    onTitle: title => window.opened = title.id,
                    options: {
                        genre: "", language: "", playStyle: "", source: "all",
                        alphabetical, titleOrder: alphabetical ? "alphabetical" : "library",
                    },
                };
                flushSync(() => root.render(library ? <PersonalLibrary {...props}/> : <Discover {...props}/>));
            };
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
        const cards = page.locator("button.shell-card");
        async function order(library, alphabetical) {
            await page.evaluate(
                ([library, alphabetical]) =>
                    window.browse(library, alphabetical),
                [library, alphabetical],
            );
            await page
                .getByRole("heading", {
                    name: library ? "Your library" : "Discover",
                    exact: true,
                })
                .waitFor();
            return cards.evaluateAll((nodes) =>
                nodes.map((button) => button.id),
            );
        }
        const original = [1, 2, 3, 4].map(
            (i) => "catalog-title-story-" + String(i).repeat(8),
        );
        const sorted = [original[1], original[3], original[0], original[2]];
        assert.deepEqual(await order(false, false), original);
        assert.deepEqual(await order(true, true), sorted);
        assert.deepEqual(await order(false, true), sorted);
        await cards.first().press("Enter");
        assert.equal(
            await page.evaluate(() => window.opened),
            "story-22222222",
        );
        await page.evaluate(() =>
            window.browse(false, true, "Compass Edition 10 Copy 44444444"),
        );
        await page
            .getByRole("status")
            .filter({ hasText: "1 result" })
            .waitFor({ state: "attached" });
        assert.equal(await cards.count(), 1);
        await cards.first().press("Enter");
        assert.equal(
            await page.evaluate(() => window.opened),
            "story-44444444",
        );
        await page.evaluate(() => window.installSources());
        const sessionLabels = new Map([
            [original[0], "Compass · Edition 2"],
            [original[1], "Compass · Edition 10 · Copy 22222222"],
            [original[2], "Compass 1984 · Edition 1"],
            [original[3], "Compass · Edition 10 · Copy 44444444"],
        ]);
        for (const library of [false, true]) {
            for (const [query, expected] of [
                ["Workshop item 81", [original[1], original[3]]],
                ["Item 81", [original[1], original[3]]],
                ["Package title ID: " + "a".repeat(32), sorted],
                ["Package title ID: " + "b".repeat(32), []],
                ["Local title reference: story-22222222", [original[1]]],
                ["Local title reference: story-2222", []],
                ["Public edition: 10", [original[1], original[3]]],
                ["Item 18446744073709551615", [original[3]]],
                ["810", [original[0]]],
                ["Item 8", []],
                ["Item 671", []],
                ["1984", [original[2]]],
            ]) {
                await page.evaluate(
                    ([library, query]) => window.browse(library, true, query),
                    [library, query],
                );
                assert.deepEqual(
                    await cards.evaluateAll((nodes) => nodes.map((n) => n.id)),
                    expected,
                    query,
                );
                if (library) {
                    assert.deepEqual(
                        await page.locator(".shell-session-title").allTextContents(),
                        // Session recency order is independent of the title shelf sort.
                        original.filter((id) => expected.includes(id)).map((id) => sessionLabels.get(id)),
                        query,
                    );
                }
            }
            await page.evaluate(
                (library) =>
                    window.browse(library, true, "Illustrations by Zoe"),
                library,
            );
            assert.deepEqual(
                await cards.evaluateAll((nodes) => nodes.map((n) => n.id)),
                [original[3]],
            );
            if (library) {
                const sessions = page.locator(".shell-session-title");
                assert.deepEqual(await sessions.allTextContents(), [
                    "Compass · Edition 10 · Copy 44444444",
                ]);
            }
            await page.evaluate(
                (library) =>
                    window.browse(library, true, "Map by Nia Edition 10"),
                library,
            );
            assert.deepEqual(
                await cards.evaluateAll((nodes) => nodes.map((n) => n.id)),
                [original[1]],
            );
            await page.evaluate(
                (library) => window.browse(library, true, "Studio Foundry"),
                library,
            );
            assert.equal(await cards.count(), 4);
        }
        await page.evaluate(() => window.collide());
        for (const library of [false, true]) {
            await page.evaluate(
                (library) => window.browse(library, true, "Compass Edition 10 Copy deadbeef"),
                library,
            );
            assert.equal(await cards.count(), 0);
            if (library) assert.equal(await page.locator(".shell-session-title").count(), 0);
            for (const digit of ["1", "2"]) {
                const label = "Compass · Edition 10 · Copy " + digit.repeat(4) + "deadbeef";
                await page.evaluate(
                    ([library, label]) => window.browse(library, true, label),
                    [library, label],
                );
                assert.deepEqual(
                    await cards.evaluateAll((nodes) => nodes.map((n) => n.id)),
                    ["catalog-title-" + digit.repeat(24) + "deadbeef"],
                );
                if (library) assert.deepEqual(await page.locator(".shell-session-title").allTextContents(), [label]);
            }
        }
        assert.deepEqual(errors, []);
        await page.close();
    }
} finally {
    await browser.close();
}
