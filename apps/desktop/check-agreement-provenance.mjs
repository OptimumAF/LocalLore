// Synthetic player-visible record; no native IPC, inference or desktop input.
import assert from "node:assert/strict";
import { build } from "esbuild";
import { fileURLToPath } from "node:url";

const root = fileURLToPath(new URL(".", import.meta.url));
const compiled = await build({
    stdin: {
        contents: `export { AgreementSources, CreatorSource, AuthoredStoryRecord } from "./ui/AuthoredStoryRecord";
                   export { ReaderRelationships, ReaderInventory } from "./ui/ReaderConnections";
                   export { parseCreatorState } from "./ui/creator-play-effects";
                   export { createElement } from "react";
                   export { renderToStaticMarkup } from "react-dom/server";`,
        resolveDir: root,
        loader: "tsx",
    },
    bundle: true,
    platform: "node",
    format: "esm",
    jsx: "automatic",
    write: false,
    banner: { js: `import { createRequire } from "node:module"; const require = createRequire(${JSON.stringify(import.meta.url)});` },
});
const { AgreementSources, CreatorSource, AuthoredStoryRecord, ReaderRelationships, ReaderInventory, parseCreatorState, createElement, renderToStaticMarkup } =
    await import("data:text/javascript;base64," + Buffer.from(compiled.outputFiles[0].contents).toString("base64"));

const scope = { story: "garden", branch: "main" };
const actor = { id: "fern", name: "Fern" };
const agreement = { id: 3, source: 54, partner: actor.name, terms: "Keep the envelope private.", status: "broken" };
const original = { id: "promise", originalScope: scope, eventIds: [2, 3], after: 3 };
const outcome = { id: "disclosure", originalScope: scope, eventIds: [53, 54, 55], after: 55 };
const history = { creator: { agreements: [agreement] }, participants: [actor], exchanges: [], citedExchanges: [original, outcome] };
const opened = [];
const onOpen = (boundary) => opened.push(boundary);
const render = (Component, props) => renderToStaticMarkup(createElement(Component, props));

for (const markup of [
    render(AgreementSources, { agreement, history, onOpen }),
    render(AuthoredStoryRecord, { scope, history, title: {}, onOpenExchange: onOpen }),
    render(ReaderRelationships, { cast: [actor], history, onOpen }),
]) {
    assert.match(markup, /aria-label="Original agreement\. Agreement with Fern \(source event 3\)"/);
    assert.match(markup, /aria-label="Latest change\. Agreement with Fern[^\"]*\(source event 54\)"/);
}

const unavailable = render(AgreementSources, { agreement, history: { ...history, citedExchanges: [outcome] }, onOpen });
assert.match(unavailable, /Original agreement · Source event 3/);
assert.match(unavailable, /Latest change/);
assert.equal((unavailable.match(/<button/g) ?? []).length, 1);

const unchanged = render(AgreementSources, { agreement: { ...agreement, source: agreement.id }, history, onOpen });
assert.equal((unchanged.match(/<button/g) ?? []).length, 1);
assert.match(unchanged, /View exchange/);
assert.doesNotMatch(unchanged, /Original agreement|Latest change/);

for (const source of [agreement.id, agreement.source]) {
    CreatorSource({ history, source, onOpen }).props.onClick();
}
assert.deepEqual(opened, [3, 55]);
// Display names cannot identify which character entered an agreement.
const other = { ...actor, id: "other", place: "Garden" };
const cast = [{ ...actor, place: "Bridge" }, other];
const pledge = {
    ...agreement, source: agreement.id, status: "agreed",
    partner_id: actor.id, promisor_id: "player",
};
function sheets(entry) {
    const creator = parseCreatorState({ turns: 2, stats: [], notes: [], agreements: [entry] });
    const record = { ...history, playerId: "player", participants: cast, creator };
    return [
        render(ReaderRelationships, { cast, history: record, onOpen }),
        render(AuthoredStoryRecord, { scope, history: record, title: {}, onOpenExchange: onOpen }),
    ];
}
for (const markup of sheets(pledge)) {
    assert.equal(markup.split("<button").length - 1, 1);
    assert.match(markup, /Promised by you/);
}
const [relationships] = sheets(pledge);
assert.match(relationships, /Fern · Bridge[\s\S]*Open commitment/);
assert.match(relationships, /Fern · Garden/);
assert.doesNotMatch(relationships.split("Fern · Garden")[1], /Open commitment/);
for (const markup of sheets({ ...pledge, promisor_id: actor.id })) {
    assert.match(markup, /Promised by Fern/);
}
for (const markup of sheets({ ...pledge, status: "proposed" })) {
    assert.doesNotMatch(markup, /Promised by/);
}
for (const item of [agreement, { ...pledge, partner_id: "missing" }]) {
    const [markup] = sheets(item);
    assert.doesNotMatch(markup.split("Unmatched agreements")[0], /Keep the envelope private/);
    assert.match(markup, /Unmatched agreements[\s\S]*Keep the envelope private/);
}
assert.throws(() => sheets({ ...pledge, partner_id: 42 }), /could not be read/);
const custody = [{ name: "Brass key", holder: actor.name, allocation: "loan", source: 3 }];
const held = { ...history, creator: { custody } };
assert.doesNotMatch(render(ReaderRelationships, { cast, history: held, onOpen }), /Brass key/);
assert.match(render(ReaderInventory, { history: held, onOpen }), /Brass key/);
assert.match(render(ReaderRelationships, { cast: [actor], history: held, onOpen }), /Brass key/);
console.log("Agreement provenance: exact original/latest boundaries, promisor attribution, namesakes, ambiguous custody and legacy sources passed (synthetic presentation only).");
