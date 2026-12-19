// Synthetic title detail and import report presentation. No native IPC or submission.
import assert from "node:assert/strict";
import { build } from "esbuild";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL(".", import.meta.url));
const compiled = await build({
    stdin: {
        contents: `export { AuthoredDetails } from "./ui/ShellCatalog";
                   export { TitleReport } from "./ui/TitleReport";
                   export { createElement } from "react";
                   export { renderToStaticMarkup } from "react-dom/server";`,
        loader: "tsx",
        resolveDir: root,
    },
    bundle: true,
    platform: "node",
    format: "esm",
    write: false,
    banner: {
        js: `import { createRequire } from "node:module"; const require = createRequire(${JSON.stringify(import.meta.url)});`,
    },
});
const { AuthoredDetails, TitleReport, createElement, renderToStaticMarkup } =
    await import(
        `data:text/javascript;base64,${Buffer.from(compiled.outputFiles[0].contents).toString("base64")}`
    );

const title = {
    id: "first-copy",
    scope: { story: "first-copy", branch: "main" },
    kind: "story",
    title: "The Garden",
    description: "Explore a garden.",
    characterName: "Fern",
    persona: "A gardener.",
    place: "Garden",
    world: "A garden.",
    opening: "Welcome to the garden.",
    speaker: "fern",
    revision: 0,
    publication: { titleId: "a".repeat(32), edition: 2 },
};
const duplicate = { ...title, id: "second-copy" };
const other = {
    ...title,
    id: "unrelated-copy",
    publication: { ...title.publication, titleId: "b".repeat(32) },
};
const older = { ...title, id: "legacy-copy", publication: undefined };
const catalog = [title, duplicate, other, older];
function preview(markup) {
    const report = markup.match(
        /<label>Report preview<textarea[^>]*>([\s\S]*?)<\/textarea>/,
    )?.[1];
    assert(report, "report preview rendered");
    return report;
}

for (const entry of catalog) {
    const markup = renderToStaticMarkup(
        createElement(AuthoredDetails, {
            title: entry,
            catalog,
            items: [],
            opening: false,
            onBack() {},
            onResume() {},
            onFirst() {},
            onNew() {},
        }),
    );
    const report = preview(markup);
    assert(report.includes(`Title: ${entry.title}\n`));
    assert(report.includes(`Local title reference: ${entry.id}\n`));
    if (entry.publication) {
        assert(
            report.includes(`Package title ID: ${entry.publication.titleId}\n`),
        );
        assert(report.includes("Public edition: 2\n"));
    } else {
        assert.doesNotMatch(report, /Package title ID|Public edition/);
    }
}
const failedImport = preview(
    renderToStaticMarkup(
        createElement(TitleReport, {
            problem: "Package incompatible",
            item: "12345",
        }),
    ),
);
assert.match(
    failedImport,
    /Workshop item: 12345\nImport message: Package incompatible/,
);
assert.doesNotMatch(
    failedImport,
    /Package title ID|Local title reference|Public edition/,
);
console.log(
    "Title report identity: matching copies, unrelated same-name edition, absent metadata and import report passed (synthetic renderer).",
);
