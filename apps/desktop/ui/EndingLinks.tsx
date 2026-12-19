import {
    useEffect,
    useMemo,
    useState,
    useSyncExternalStore,
    type ChangeEvent,
} from "react";
import { titleCopyLabel } from "./ListingMetadata";
import {
    creatorOpenings,
    creatorSessionName,
    readCreatorSessions,
} from "./authored-sessions";
import {
    creatorLibrary,
    currentCreatorDraft,
    maxEndingLinks,
    type CreatorDraft,
    type CreatorTitle,
    type EndingLink,
} from "./creator-library";
import { portableEditionKey } from "./PortableTitleTransfer";
import { readTimelineNames, scopeKey } from "./shell-catalog";
import type { TimelineBranch } from "./timeline-model";

function sourceMatches(title: CreatorTitle, link: EndingLink) {
    return (
        title.publication?.titleId === link.sourceTitleId &&
        title.publication?.edition === link.sourceEdition &&
        !!title.creator_rules?.endings.some(
            (ending) => ending.id === link.sourceEndingId,
        )
    );
}

function editionLabel(title: CreatorTitle) {
    const edition = title.publication
        ? `Edition ${title.publication.edition}`
        : "Legacy edition";
    const copy = titleCopyLabel(title, creatorLibrary.get().titles);
    return [title.title, edition, copy].filter(Boolean).join(" · ");
}

export function EndingLinksEditor({
    draft,
    onChange,
}: {
    draft: CreatorDraft;
    onChange: (links: EndingLink[]) => void;
}) {
    const { titles } = useSyncExternalStore(
        creatorLibrary.subscribe,
        creatorLibrary.get,
    );
    const [sourceId, setSource] = useState("");
    const [endingId, setEnding] = useState("");
    const [openingId, setOpening] = useState("");
    const [busy, setBusy] = useState(false);
    const [message, setMessage] = useState("");
    const links = draft.endingLinks ?? [];
    const sources = useMemo(
        () =>
            titles.filter(
                (title) =>
                    title.id !== draft.id &&
                    (!title.publication ||
                        title.publication.titleId !==
                            draft.publication?.titleId) &&
                    title.kind !== "character" &&
                    !title.rehearsalFor &&
                    title.creator_rules?.endings.length,
            ),
        [titles, draft.id, draft.publication?.titleId],
    );
    const [expanded, setExpanded] = useState(false);
    const [verified, setVerified] = useState<{
        sources: CreatorTitle[];
        links: EndingLink[];
        byKey: Map<string, CreatorTitle>;
    }>();

    // Two copies can share an edition number and ending ID. Use the same
    // portable identity as the campaign lookup, even for legacy editions.
    useEffect(() => {
        if (!expanded || !links.length) return;
        let current = true;
        async function check() {
            const byKey = new Map<string, CreatorTitle>();
            for (const title of sources) {
                if (!links.some((link) => sourceMatches(title, link))) continue;
                const key = await portableEditionKey(title).catch(
                    () => undefined,
                );
                if (!current) return;
                if (key) byKey.set(key, title);
            }
            setVerified({ sources, links, byKey });
        }
        void check();
        return () => {
            current = false;
        };
    }, [expanded, links, sources]);
    const checked =
        verified?.sources === sources && verified.links === links
            ? verified.byKey
            : undefined;
    const source = sources.find((title) => title.id === sourceId);
    const endings = source?.creator_rules?.endings ?? [];
    const openings = draft.creator_rules?.alternate_openings ?? [];

    async function addLink() {
        if (
            !source ||
            !endings.some((ending) => ending.id === endingId) ||
            !openings.some((opening) => opening.id === openingId)
        )
            return;
        setBusy(true);
        setMessage("");
        try {
            const sourceEditionKey = await portableEditionKey(source);
            const current = currentCreatorDraft();
            if (current?.id !== draft.id || current.kind !== "story") return;
            if (
                !current.creator_rules?.alternate_openings?.some(
                    (row) => row.id === openingId,
                )
            ) {
                setMessage(
                    "That opening changed. Choose an alternate opening again.",
                );
                return;
            }
            const currentLinks = current.endingLinks ?? [];
            if (currentLinks.length >= maxEndingLinks) return;
            if (
                currentLinks.some(
                    (link) =>
                        link.sourceEditionKey === sourceEditionKey &&
                        link.sourceEndingId === endingId,
                )
            ) {
                setMessage("That ending already points to an opening.");
                return;
            }
            onChange([
                ...currentLinks,
                {
                    ...(source.publication
                        ? {
                              sourceTitleId: source.publication.titleId,
                              sourceEdition: source.publication.edition,
                          }
                        : {}),
                    sourceEditionKey,
                    sourceEndingId: endingId,
                    openingId,
                },
            ]);
            setEnding("");
        } catch {
            setMessage(
                "This source edition could not be verified as a portable title.",
            );
        } finally {
            setBusy(false);
        }
    }

    return (
        <details
            className="creator-field"
            onToggle={(event) => setExpanded(event.currentTarget.open)}
        >
            <summary>Link earlier endings</summary>
            <p>
                A player can choose an earlier campaign to get an opening
                suggestion. Only the recorded ending is checked.
            </p>
            {links.length > 0 && (
                <ul>
                    {links.map((link, index) => {
                        const candidate = checked?.get(link.sourceEditionKey);
                        const linked =
                            candidate && sourceMatches(candidate, link)
                                ? candidate
                                : undefined;
                        const ending = linked?.creator_rules?.endings.find(
                            (row) => row.id === link.sourceEndingId,
                        );
                        const opening = openings.find(
                            (row) => row.id === link.openingId,
                        );
                        return (
                            <li
                                key={`${link.sourceEditionKey}:${link.sourceEndingId}`}
                            >
                                {linked
                                    ? editionLabel(linked)
                                    : !checked
                                      ? "Checking source edition…"
                                      : `${link.sourceEdition ? `Edition ${link.sourceEdition}` : "Legacy edition"} unavailable · Link ${link.sourceEditionKey.slice(-8)}`}{" "}
                                {" · "}
                                {ending?.title ?? link.sourceEndingId} →{" "}
                                {opening?.title ?? "Opening removed"}{" "}
                                <button
                                    type="button"
                                    className="creator-button"
                                    disabled={busy}
                                    aria-label={`Remove ending link ${index + 1}`}
                                    onClick={() =>
                                        onChange(
                                            links.filter(
                                                (_, row) => row !== index,
                                            ),
                                        )
                                    }
                                >
                                    Remove
                                </button>
                            </li>
                        );
                    })}
                </ul>
            )}
            {!openings.length || !sources.length ? (
                <p>
                    Add an alternate opening and install a different story with
                    an authored ending to make a link.
                </p>
            ) : links.length < maxEndingLinks ? (
                <fieldset disabled={busy}>
                    <legend>New ending link</legend>
                    <label>
                        Earlier story edition
                        <select
                            value={sourceId}
                            onChange={(event) => {
                                setSource(event.currentTarget.value);
                                setEnding("");
                            }}
                        >
                            <option value="">Choose a title</option>
                            {sources.map((title) => (
                                <option key={title.id} value={title.id}>
                                    {editionLabel(title)}
                                </option>
                            ))}
                        </select>
                    </label>
                    <label>
                        Earlier ending
                        <select
                            value={endingId}
                            onChange={(event) =>
                                setEnding(event.currentTarget.value)
                            }
                        >
                            <option value="">Choose an ending</option>
                            {endings.map((ending) => (
                                <option key={ending.id} value={ending.id}>
                                    {ending.title}
                                </option>
                            ))}
                        </select>
                    </label>
                    <label>
                        Suggested opening
                        <select
                            value={openingId}
                            onChange={(event) =>
                                setOpening(event.currentTarget.value)
                            }
                        >
                            <option value="">Choose an opening</option>
                            {openings.map((opening) => (
                                <option key={opening.id} value={opening.id}>
                                    {opening.title}
                                </option>
                            ))}
                        </select>
                    </label>
                    <button
                        type="button"
                        className="creator-button"
                        disabled={!source || !endingId || !openingId}
                        onClick={() => void addLink()}
                    >
                        Add ending link
                    </button>
                </fieldset>
            ) : (
                <p>All eight links are in use.</p>
            )}
            {message && <p role="status">{message}</p>}
        </details>
    );
}

type SourceCampaign = {
    title: CreatorTitle;
    branch: TimelineBranch;
    links: EndingLink[];
};
type Offer = {
    campaign: SourceCampaign;
    endingId: string;
    ending: string;
    openingId: string;
    opening: string;
};

async function earnedEnding(campaign: SourceCampaign): Promise<string | null> {
    // A source can be removed or revised while the suggestion is on screen.
    // Check its edition as well as the saved branch head on both clicks.
    const { title, branch, links } = campaign;
    const current = creatorLibrary.get().titles.find(
        (row) =>
            !row.rehearsalFor &&
            row.id === title.id &&
            row.scope.story === branch.scope.story &&
            row.scope.branch === title.scope.branch,
    );
    if (!current) throw Error("EpisodeUnavailable");
    const key = await portableEditionKey(current);
    if (
        !links.some(
            (link) =>
                link.sourceEditionKey === key && sourceMatches(current, link),
        )
    )
        throw Error("EditionChanged");
    const ending = await window.__TAURI__.core.invoke("episode_ending", {
        head: { scope: branch.scope, revision: branch.revision },
    });
    if (!creatorLibrary.get().titles.includes(current))
        throw Error("EditionChanged");
    if (
        ending !== null &&
        (typeof ending !== "string" || !/^[A-Za-z0-9_-]{1,32}$/.test(ending))
    ) {
        throw Error("EpisodeUnavailable");
    }
    return ending;
}

function campaignLabel(campaign: SourceCampaign) {
    const { title, branch } = campaign;
    const name =
        readTimelineNames().get(scopeKey(branch.scope)) ||
        creatorSessionName(title, branch.scope.branch);
    return `${editionLabel(title)} · ${name} · Saved step ${branch.revision}`;
}

export function EarlierCampaignOpening({
    title,
    disabled,
    onApply,
}: {
    title: CreatorTitle;
    disabled: boolean;
    onApply: (openingId: string) => void;
}) {
    const [campaigns, setCampaigns] = useState<SourceCampaign[]>();
    const [selected, setSelected] = useState("");
    const [offer, setOffer] = useState<Offer>();
    const [busy, setBusy] = useState(false);
    const [message, setMessage] = useState("");
    const links = title.endingLinks ?? [];
    if (!links.length) return null;
    const labels = campaigns?.map(campaignLabel) ?? [];
    const labelCounts = new Map<string, number>();
    for (const label of labels)
        labelCounts.set(label, (labelCounts.get(label) ?? 0) + 1);

    async function findCampaigns() {
        setBusy(true);
        setMessage("");
        setSelected("");
        setOffer(undefined);
        try {
            const installed = creatorLibrary
                .get()
                .titles.filter(
                    (source) =>
                        !source.rehearsalFor &&
                        links.some((link) => sourceMatches(source, link)),
                );
            const found: SourceCampaign[] = [];
            let compatible = false;
            let unreadable = false;
            for (const source of installed) {
                try {
                    const digest = await portableEditionKey(source);
                    const matches = links.filter(
                        (link) =>
                            sourceMatches(source, link) &&
                            link.sourceEditionKey === digest,
                    );
                    if (!matches.length) continue;
                    compatible = true;
                    const branches = await readCreatorSessions(source);
                    for (const branch of branches) {
                        if (branch.revision > 0)
                            found.push({
                                title: source,
                                branch,
                                links: matches,
                            });
                    }
                } catch {
                    unreadable = true;
                }
            }
            setCampaigns(found);
            if (unreadable) {
                setMessage(
                    "Some earlier campaigns could not be checked. Refresh to try again or choose any opening.",
                );
            } else if (!found.length) {
                setMessage(
                    compatible
                        ? "There are no played campaigns in a linked edition."
                        : "A compatible source edition is not installed. Import the earlier adventure or choose any opening.",
                );
            }
        } catch {
            setCampaigns([]);
            setMessage(
                "Earlier campaigns could not be read. You can still choose any opening.",
            );
        } finally {
            setBusy(false);
        }
    }

    async function chooseCampaign(event: ChangeEvent<HTMLSelectElement>) {
        const value = event.currentTarget.value;
        setSelected(value);
        setOffer(undefined);
        setMessage("");
        const campaign = value ? campaigns?.[Number(value)] : undefined;
        if (!campaign) return;
        setBusy(true);
        try {
            const endingId = await earnedEnding(campaign);
            const ending = campaign.title.creator_rules?.endings.find(
                (row) => row.id === endingId,
            );
            const link = campaign.links.find(
                (row) => row.sourceEndingId === endingId,
            );
            const opening = creatorOpenings(title).find(
                (row) => row.id === link?.openingId,
            );
            if (ending && opening) {
                setOffer({
                    campaign,
                    endingId: ending.id,
                    ending: ending.title,
                    openingId: opening.id,
                    opening: opening.title,
                });
            } else {
                setMessage(
                    ending
                        ? "That campaign has a different ending. Choose any opening or try another campaign."
                        : "That campaign has no recorded ending. Choose any opening or try another campaign.",
                );
            }
        } catch {
            setMessage(
                "That campaign changed or could not be read. Refresh the campaign list to try again.",
            );
        } finally {
            setBusy(false);
        }
    }

    async function apply(confirmed: Offer) {
        setBusy(true);
        try {
            if ((await earnedEnding(confirmed.campaign)) !== confirmed.endingId)
                throw Error("EpisodeChanged");
            onApply(confirmed.openingId);
            setMessage("Opening selected. You can change it before you start.");
        } catch {
            setOffer(undefined);
            setMessage(
                "That campaign or edition changed or could not be read. Refresh earlier campaigns to try again.",
            );
        } finally {
            setBusy(false);
        }
    }

    return (
        <fieldset disabled={disabled || busy} className="shell-ending-choice">
            <legend>Start from an earlier ending</legend>
            <p>Choose a local campaign to suggest an opening.</p>
            <button
                type="button"
                className="shell-secondary"
                onClick={() => void findCampaigns()}
            >
                {campaigns === undefined
                    ? "Find earlier campaigns"
                    : "Refresh earlier campaigns"}
            </button>
            {!!campaigns?.length && (
                <label>
                    Earlier campaign
                    <select
                        value={selected}
                        onChange={(event) => void chooseCampaign(event)}
                    >
                        <option value="">Choose a campaign</option>
                        {campaigns.map((campaign, index) => (
                            <option
                                key={scopeKey(campaign.branch.scope)}
                                value={index}
                            >
                                {labels[index]}
                                {(labelCounts.get(labels[index]) ?? 0) > 1
                                    ? ` · Campaign ${index + 1}`
                                    : ""}
                            </option>
                        ))}
                    </select>
                </label>
            )}
            {offer && (
                <>
                    <p>
                        {campaignLabel(offer.campaign)} recorded “{offer.ending}
                        ”. Suggested opening “{offer.opening}”.
                    </p>
                    <button
                        type="button"
                        className="shell-secondary"
                        onClick={() => void apply(offer)}
                    >
                        Use suggested opening
                    </button>
                </>
            )}
            {message && <p role="status">{message}</p>}
        </fieldset>
    );
}
