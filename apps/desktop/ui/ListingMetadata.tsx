import type { CreatorDraft, CreatorTitle } from "./creator-library";

export function editionLabel(edition: number) {
    return `Edition ${edition}`;
}

export function titleWithEdition(title: Pick<CreatorDraft, "title" | "publication">) {
    return title.publication
        ? `${title.title} · ${editionLabel(title.publication.edition)}`
        : title.title;
}

type LocalListing = Pick<CreatorTitle, "id" | "title" | "publication" | "rehearsalFor">;

export function sharesListingName(title: LocalListing, other: LocalListing) {
    return other.id !== title.id && !other.rehearsalFor && !other.id.startsWith("cast-")
        && other.title.trim().toLowerCase() === title.title.trim().toLowerCase();
}

// The short label is a display aid, never the stored identity. Reveal
// extra digits only for copies whose ordinary suffix is ambiguous.
export function copyReference(id: string, others: readonly { id: string }[]) {
    let width = 8;
    while (width < id.length && others.some(other =>
        other.id !== id && other.id.slice(-width) === id.slice(-width)
    )) width += 4;
    return id.slice(-width);
}

export function titleCopyLabel(title: LocalListing, catalog: readonly LocalListing[]) {
    if (title.id.startsWith("cast-") || title.rehearsalFor) return undefined;
    // A legacy listing has no edition number. Keep its local copy label
    // searchable even when all other titles with this name are numbered.
    const peers = catalog.filter((other) =>
        sharesListingName(title, other) &&
        (!title.publication || other.publication?.edition === title.publication.edition)
    );
    return peers.length ? "Copy " + copyReference(title.id, peers) : undefined;
}

export function titleWithCopy(title: LocalListing, catalog: readonly LocalListing[]) {
    const label = titleWithEdition(title);
    const copy = titleCopyLabel(title, catalog);
    return copy ? label + " · " + copy : label;
}

type Listing = Pick<CreatorDraft, "publication" | "creator_rules"> & {
    kind?: CreatorDraft["kind"];
};

export function storyFocus({ kind, creator_rules: rules }: Listing) {
    if (kind === "character") return ["Conversation"];
    const focus = ["Narrative"];
    if (!rules) return focus;
    if (rules.advancement || rules.stats.some((stat) => stat.changes.some((change) => change.delta > 0))) {
        focus.push("Progression");
    }
    if (
        rules.endings.some((ending) => ending.decision) ||
        rules.stats.some((stat) => stat.changes.some(({ action }) =>
            action?.promise || action?.trust_witness || action?.required_credit
        ))
    ) focus.push("Relationships");
    return focus;
}

export function ListingMetadata({
    title,
    fieldsFromCatalog,
}: {
    title: Listing;
    fieldsFromCatalog?: Partial<NonNullable<Listing["publication"]>>;
}) {
    const publication = fieldsFromCatalog ?? title.publication;
    const fields = [
        ["Play style", storyFocus(title).join(" · ")],
        ["Public creator ID", publication?.creatorId],
        ["Language", publication?.language], ["Genre", publication?.genre],
        ["Content advisories", publication?.advisories], ["Credits", publication?.credits],
    ].filter(([, value]) => Boolean(value));
    return <dl>{fields.map(([label, value]) =>
        <div key={label}><dt>{label}</dt><dd>{value}</dd></div>)}</dl>;
}
