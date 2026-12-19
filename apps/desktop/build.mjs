import { build } from "esbuild";
import { compile } from "json-schema-to-typescript";
import {
    readFile,
    writeFile,
    mkdir,
    copyFile,
    readdir,
} from "node:fs/promises";
import { fileURLToPath } from "node:url";
const at = (path) => new URL(path, import.meta.url);
await writeFile(
    at("ui/host.generated.ts"),
    await compile(
        JSON.parse(await readFile(at("host-v1.schema.json"), "utf8")),
        "HostEnvelope",
        {
            bannerComment:
                "/* Generated from Rust host-v1.schema.json. Do not edit. */",
            unknownAny: false,
            style: JSON.parse(await readFile(at(".prettierrc.json"), "utf8")),
        },
    ),
);
// A private edition can feature any Studio-exported title without putting its
// art, cast, or gameplay inputs in the source repository.
const featuredPath = process.env.LOCALLORE_FEATURED_TITLE;
const shelfPaths = JSON.parse(process.env.LOCALLORE_SHELF_TITLES || "[]");
if (
    !Array.isArray(shelfPaths) ||
    shelfPaths.length > 8 ||
    !shelfPaths.every((p) => typeof p === "string" && p)
)
    throw Error("Choose up to eight portable titles for the bundled shelf.");
let edition = null;
let shelf = [];
const officialListings = {};
if (featuredPath || shelfPaths.length) {
    // Bind editorial metadata to the full validated definition digest. A
    // custom shelf item, file name or creator credit is not an endorsement.
    const listings = JSON.parse(await readFile(at("../../content/stories/windows-listings.json"), "utf8"));
    const validation = await build({
        entryPoints: [fileURLToPath(at("ui/creator-library.ts"))],
        bundle: true,
        write: false,
        platform: "node",
        format: "esm",
        define: {
            __LOCAL_FEATURED_STORY__: "null",
            __LOCAL_SHELF_TITLES__: "[]",
        },
    });
    const moduleUrl =
        "data:text/javascript;base64," +
        Buffer.from(validation.outputFiles[0].contents).toString("base64");
    const { normalizedDraft } = await import(moduleUrl);
    const { createHash } = await import("node:crypto");
    async function loadTitle(path) {
        const source = await readFile(path);
        if (source.length > 512 * 1024)
            throw Error("Portable title exceeds 512 KiB.");
        const file = JSON.parse(source.toString("utf8").replace(/^\uFEFF/, ""));
        const hasEndingLinks = Array.isArray(file.definition?.endingLinks) && file.definition.endingLinks.length > 0;
        const expectedVersion = hasEndingLinks ? 4
            : file.definition?.publication?.creatorId !== undefined ? 3
            : file.definition?.publication ? 2 : 1;
        if (
            file.format !== "locallore-creator-title" ||
            file.version !== expectedVersion ||
            (hasEndingLinks && (file.definition.kind !== "story" || !file.definition.publication)) ||
            !["story", "character"].includes(file.definition?.kind) ||
            !file.definition.title
        )
            throw Error("Choose a Studio-exported .locallore-title file.");
        const identity = createHash("sha256");
        if (file.version >= 2) identity.update(`locallore/import-creator-title/v${file.version}\0`);
        const content = file.version === 1 ? JSON.stringify(file.definition)
            : JSON.stringify(file.definition, (_key, value) =>
                value && typeof value === "object" && !Array.isArray(value)
                    ? Object.fromEntries(Object.keys(value).sort().map((key) => [key, value[key]]))
                    : value);
        const digest = identity.update(content).digest("hex");
        const id = digest.slice(0, 32);
        if (listings[digest]) officialListings[id] = listings[digest];
        try {
            return normalizedDraft({ ...file.definition, id });
        } catch (error) {
            throw new Error(
                `Cannot include ${file.definition.title}: ${error.message}`,
            );
        }
    }
    edition = featuredPath ? await loadTitle(featuredPath) : null;
    if (edition && edition.kind !== "story")
        throw Error("Choose a story for the featured title.");
    shelf = await Promise.all(shelfPaths.map(loadTitle));
    const ids = [...shelf, ...(edition ? [edition] : [])].map((t) => t.id);
    if (new Set(ids).size !== ids.length)
        throw Error("This edition includes a title twice.");
}
const harness = process.argv.includes("--harness");
await mkdir(at("dist"), { recursive: true });
await build({
    entryPoints: [fileURLToPath(at("ui/main.tsx"))],
    bundle: true,
    outfile: fileURLToPath(at("dist/app.js")),
    platform: "browser",
    format: "esm",
    target: "es2022",
    minify: !harness,
    legalComments: "linked",
    define: {
        __LOCAL_FEATURED_STORY__: JSON.stringify(edition),
        __LOCAL_SHELF_TITLES__: JSON.stringify(shelf),
        __LOCAL_OFFICIAL_LISTINGS__: JSON.stringify(officialListings),
        __DEV_HARNESS__: String(harness),
        "process.env.NODE_ENV": '"production"',
    },
});
await copyFile(at("ui/index.html"), at("dist/index.html"));
const styles = (await readdir(at("ui/")))
    .filter((name) => name.endsWith(".css") && name !== "style.css")
    .sort();
const sheets = await Promise.all(
    ["style.css", ...styles].map((name) => readFile(at("ui/" + name), "utf8")),
);
await writeFile(at("dist/style.css"), sheets.join("\n"));
await mkdir(at("dist/media"), { recursive: true });
for (const name of await readdir(at("ui/media/"))) {
    if (name.endsWith(".webp"))
        await copyFile(at("ui/media/" + name), at("dist/media/" + name));
}
console.log(
    `Built local ${harness ? "DEVELOPMENT HARNESS" : "normal"} frontend; no dev server.`,
);
