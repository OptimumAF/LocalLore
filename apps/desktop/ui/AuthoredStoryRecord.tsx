import { createContext, useContext, type ReactNode, type RefObject } from "react";
import { creatorParticipantLabels, historyWords, playerWords } from "./creator-play";
import type { CreatorTitle } from "./creator-library";
import type {
    CreatorActor,
    CreatorExchange,
    CreatorHistory,
    CreatorTurnVoice,
    CreatorVoiceFallbackReason,
} from "./creator-play";
import type { CreatorSceneValue, CreatorState } from "./creator-play-effects";
import { sameScope, type Scope } from "./model";
import { ReaderVoice } from "./ReaderTranscript";

export function AuthoredSceneArt({
    title,
    image,
}: {
    title: CreatorTitle;
    image?: string;
}) {
    const picture = image && title.sceneImages?.find(({ id }) => id === image);
    if (!picture) return null;
    return (
        <details className="authored-art">
            <summary>
                <img src={picture.src} alt="" />
                <span>{picture.label}</span>
            </summary>
            <img
                className="authored-scene-art"
                src={picture.src}
                alt={picture.label}
            />
        </details>
    );
}

export function AuthoredScene({
    title,
    scene,
}: {
    title: CreatorTitle;
    scene: CreatorSceneValue;
}) {
    return (
        <section className="authored-scene">
            <h3>{scene.title}</h3>
            <ReaderVoice speaker="Narrator" text={scene.text} />
            <AuthoredSceneArt title={title} image={scene.image_id} />
        </section>
    );
}

function sourceExchange(history: CreatorHistory | null | undefined, event: number, scope?: Scope) {
    const matches = (turn: CreatorExchange) => turn.eventIds?.includes(event) &&
        (!scope || (turn.originalScope && sameScope(turn.originalScope, scope)));
    return history?.exchanges.find(matches) ?? history?.citedExchanges?.find(matches);
}

export function CreatorSource({
    history,
    source,
    originalScope,
    context,
    label = "View exchange",
    onOpen,
}: {
    history: CreatorHistory | null;
    source?: number;
    originalScope?: Scope;
    context?: string;
    label?: string;
    onOpen: (boundary: number) => void;
}) {
    if (source === undefined) return null;
    const exchange = sourceExchange(history, source, originalScope);
    const words = context?.trim().split(/\s+/u) ?? [];
    const excerpt = words.slice(0, 18).join(" ");
    const accessibleLabel = excerpt
        ? `${label}. ${excerpt}${words.length > 18 ? "…" : ""} (source event ${source})`
        : `${label} (source event ${source})`;
    return exchange ? (
        <button
            type="button"
            className="sheet-source"
            aria-label={accessibleLabel}
            onClick={() => onOpen(exchange.after)}
        >
            {label}
        </button>
    ) : (
        <small className="sheet-dim">
            {label !== "View exchange" && `${label} · `}Source event {source}
        </small>
    );
}

type AgreementRecord = NonNullable<CreatorState["agreements"]>[number];

export function AgreementResponsibility({
    agreement,
    history,
}: {
    agreement: AgreementRecord;
    history: CreatorHistory | null;
}) {
    // A conversation partner need not be the person who promised to act.
    const who = agreement.promisor_id;
    if (!who || agreement.status === "proposed" || agreement.status === "declined") return null;
    const name = who === history?.playerId ? "you"
        : who === agreement.partner_id ? agreement.partner : undefined;
    return name ? <> · Promised by {name}</> : null;
}

export function AgreementSources({
    agreement,
    history,
    onOpen,
}: {
    agreement: AgreementRecord;
    history: CreatorHistory | null;
    onOpen: (boundary: number) => void;
}) {
    // Every agreement ID is the accepted event that first recorded it.
    // The current source may instead identify a later revision or outcome.
    if (agreement.id === agreement.source) {
        return <CreatorSource
            history={history}
            source={agreement.source}
            context={`Agreement with ${agreement.partner}. ${agreement.terms}`}
            onOpen={onOpen}
        />;
    }
    return (
        <>
            <CreatorSource
                history={history}
                source={agreement.id}
                label="Original agreement"
                context={`Agreement with ${agreement.partner}`}
                onOpen={onOpen}
            />
            <CreatorSource
                history={history}
                source={agreement.source}
                label="Latest change"
                context={`Agreement with ${agreement.partner}. ${agreement.terms}`}
                onOpen={onOpen}
            />
        </>
    );
}

type PartnerCommitment = NonNullable<
    CreatorState["direction"]
>["partners"][string];

export function activePartnerCommitment(
    history: CreatorHistory | null,
    actorId: string,
) {
    const partner = history?.creator?.direction?.partners[actorId];
    // Terms come from the player’s accepted invitation or revised arrangement.
    // Finished invitations are historical exchanges only.
    return partner && partner.role !== "finished" ? partner : undefined;
}

export function PartnerCommitmentRow({
    actorName,
    partner,
    history,
    onOpen,
}: {
    actorName: string;
    partner: PartnerCommitment;
    history: CreatorHistory | null;
    onOpen: (boundary: number) => void;
}) {
    if (partner.role === "finished") return null;
    const status = {
        companion: "Agreed to accompany you for one visit",
        visiting: "One agreed visit underway",
        stationary: "Agreed to stay at their post",
    }[partner.role];
    return (
        <li>
            <span>
                <strong>
                    {actorName} · {status}
                </strong>
                <br />
                {partner.terms}
            </span>
            <CreatorSource
                history={history}
                source={partner.source}
                context={`${actorName} · Commitment terms: ${partner.terms}`}
                onOpen={onOpen}
            />
        </li>
    );
}

export const EarlierExchangeContext = createContext<{
    history: CreatorHistory | null;
    open: (boundary: number, origin: HTMLButtonElement) => void;
} | null>(null);

const accountTitles = new Set([
    "Accounts differ", "Player judgment", "Judgment recalled", "Account reported", "Related account",
]);

// One exchange can contain both reports, or cite the action and its reply.
// Resolve the original turns in reading order, including saved older citations.
function accountExchanges(history: CreatorHistory, exchange?: CreatorExchange) {
    if (!exchange) return [];
    const turns = new Map<number, { turn: CreatorExchange; event: number }>();
    const audience = [exchange.actor.id, ...(exchange.listenerIds ?? [])];
    for (const effect of exchange.creator?.gameplay ?? []) {
        const event = effect.agreement;
        if (effect.kind !== "lead" || !accountTitles.has(effect.title) ||
            event === undefined || event > exchange.before) continue;
        const turn = sourceExchange(history, event);
        if (!turn || turn.after > exchange.before || turns.has(turn.after)) continue;
        // The reader can revisit a private exchange in the transcript. Keep
        // citations underneath this reply within its shared audience.
        if (!audience.every(id => turn.actor.id === id || turn.listenerIds?.includes(id))) continue;
        const witnesses = turn.creator?.gameplay?.find(g => g.source === event)?.event_witness_ids;
        if (witnesses && !audience.every(id => witnesses.includes(id))) continue;
        turns.set(turn.after, { turn, event });
    }
    return [...turns.values()].sort((a, b) => a.turn.after - b.turn.after);
}

function accountExcerpt(words: string) {
    const text = words.trim().replace(/\s+/gu, " ");
    const characters = Array.from(text);
    // The direction that separates the two versions often comes at the end.
    if (characters.length <= 88) return text;
    return characters.slice(0, 49).join("").trimEnd() + "…" + characters.slice(-32).join("").trimStart();
}

// Match the accepted transfer kinds in creator_object_evidence::recorded.
// A permission, offer or player report can name the same object.
function recordedAction(turn: CreatorExchange, event: number) {
    if (turn.creator?.source !== event) return;
    for (const { kind, title, detail, source, division, trust } of turn.creator.gameplay ?? []) {
        if (source !== event || division) continue;
        if (kind === "performed" && title === "Action witnessed") return { label: "the action", detail };
        if (kind === "entrusted" && trust?.subject === turn.actor.id &&
            ((title === "Agreed handoff" && trust.kind === "loan_kept") ||
             (title === "Loan terms broken" && trust.kind === "loan_diverted"))) {
            return { label: "the handoff", detail };
        }
        if (kind === "entrusted" && title === "Custody entrusted") return { label: "the handoff", detail };
        if (kind === "returned" && title === "Custody returned") return { label: "the return", detail };
        if (kind === "entrusted" && title === "Support lent") return { label: "the loan", detail };
        if (kind === "returned" && title === "Loan repaid") return { label: "the repayment", detail };
    }
}

// Both direct notices and relays cite the player’s speech. The accepted
// reply belongs to the next event and may have a narrower audience.
function correctionLead(turn: CreatorExchange, event: number) {
    const lead = turn.creator?.gameplay?.[0];
    if (!turn.reply || !turn.listenerIds?.includes(turn.actor.id) ||
        turn.eventIds[0] !== event || turn.eventIds[1] !== turn.creator?.source ||
        turn.creator?.gameplay?.length !== 1 || lead?.kind !== "lead" ||
        lead.title !== "Account reported" || lead.source !== turn.creator.source ||
        lead.agreement === undefined || lead.agreement >= event || lead.detail !== turn.response) return;
    const witnesses = lead.event_witness_ids;
    if (witnesses && !turn.listenerIds.every(id => witnesses.includes(id))) return;
    return lead;
}

function correctionReply(turn: CreatorExchange, event: number) {
    if (turn.listenerIds?.length !== 2) return;
    const lead = correctionLead(turn, event);
    if (!lead) return;
    // Start after the reminder of the old account so the two previews
    // show the part that actually changed.
    const start = lead.detail.search(/(?:The correction I heard was that |I heard (?:another correction|the correction was (?:withdrawn|reinstated))\.)/u);
    if (start < 0) return;
    return { speaker: turn.actor.name, answer: lead.detail.slice(start) };
}

export function AccountExchanges({ exchange, scope }: { exchange: CreatorExchange; scope: Scope }) {
    const reader = useContext(EarlierExchangeContext);
    if (!reader?.history) return null;
    const { history } = reader;
    const sources = accountExchanges(history, exchange);
    if (!sources.length) return null;
    return (
        <div className="authored-account-links" role="group" aria-label="Earlier exchanges">
            {sources.map(({ turn, event }) => {
                // A player's retelling and a saved reply have different speakers.
                const effects = turn.creator?.gameplay ?? [];
                const action = effects.find(g => g.source === event && g.division?.step === "perform")?.division;
                const choice = effects.some(g => g.title === "Player judgment" && g.kind === "lead");
                const actionRecord = recordedAction(turn, event);
                const personal = turn.reply && turn.creator?.source === event && effects.some(g =>
                    g.source === event && g.kind === "shared" && g.title === "In their own words");
                const reported = personal ? { speaker: turn.actor.name, answer: turn.response } : correctionReply(turn, event);
                const spoken = action ?? reported;
                const label = actionRecord?.label ?? (spoken ? spoken.speaker + "’s reply" :
                    choice ? "your decision" : "your account");
                // A short correction can put the recipient in the middle of
                // the sentence. Let it wrap instead of cutting out the name.
                const line = actionRecord?.detail ?? reported?.answer ??
                    accountExcerpt(action ? action.answer : historyWords(scope, history.playerId, turn, ""));
                return (
                    <button type="button" key={turn.after} className="sheet-source authored-account-source"
                        data-reader-source={turn.after}
                        onClick={(e) => reader.open(turn.after, e.currentTarget)}>
                        <span>Read {label}</span>
                        {line && <small>{actionRecord ? line : `“${line}”`}</small>}
                    </button>
                );
            })}
        </div>
    );
}

// Keep these optional drafts tied to the clarification questions in
// creator_handoff_history::Clarification::prompt. The model can also say
// something similar in ordinary conversation, so require the accepted lead.
function handoffCount(exchange: CreatorExchange) {
    const lead = exchange.creator?.gameplay?.at(-1);
    if (!exchange.reply || lead?.kind !== "lead" || lead.title !== "Account reported" ||
        lead.source !== exchange.creator?.source || lead.detail !== exchange.response) return;
    const detail = /^(?:Which handoff of the .+? do you mean\?|I know of more than one handoff of the .+?\. Which did you mean\?) (.+)$/u
        .exec(lead.detail)?.[1];
    if (detail && /^The earlier one .+ or the later one .+\?$/u.test(detail)) return 2;
    if (detail && /^The first one .+, the second .+, or the third .+\?$/u.test(detail)) return 3;
    const count = Number(
        /^I know of (\d+)\. The first was .+, the last .+\. You can name someone or tell me the order\.$/u.exec(detail ?? "")?.[1] ??
        // The engine drops both names when the question would exceed its wire limit.
        /^Which of the (\d+) handoffs of the .+ do you mean\? You can tell me the order\.$/u.exec(lead.detail)?.[1] ??
        /^I know of (\d+) handoffs of the .+ like that\. Which one did you mean\?$/u.exec(lead.detail)?.[1],
    );
    if (Number.isSafeInteger(count) && count >= 2) return count;
}

function orderLabel(position: number) {
    const word = ["First", "Second", "Third", "Fourth", "Fifth", "Sixth", "Seventh", "Eighth", "Ninth"][position - 1];
    if (word) return word;
    const suffix = position >= 11 && position <= 13 ? "th" : (["th", "st", "nd", "rd"][position % 10] ?? "th");
    return position + suffix;
}

function directChange(detail: string) {
    if (/^(?:I’ll set that correction aside\. |All right, back to the previous version of )/u.test(detail)) {
        return "withdrawal";
    }
    if (/^(?:I’ll remember that you reinstated your correction\. |You’ve reinstated your correction\. )/u.test(detail)) {
        return "reinstatement";
    }
}

function heardChange(turn: CreatorExchange, event: number) {
    const relay = correctionReply(turn, event);
    if (relay?.answer.startsWith("I heard the correction was withdrawn.")) return "withdrawal";
    if (relay?.answer.startsWith("I heard the correction was reinstated.")) return "reinstatement";
    const lead = correctionLead(turn, event);
    if (lead) return directChange(lead.detail);
}


// A forwarded change cites the shared report. Two changes heard firsthand
// cite the intervening edit instead. Follow just that verified correction.
function originalNotice(history: CreatorHistory, accounts: ReturnType<typeof accountExchanges>) {
    const forwarded = accounts.find(({ turn, event }) => correctionReply(turn, event));
    if (forwarded) return forwarded.turn;
    const [first, second] = accounts;
    const previous = correctionLead(first.turn, first.event)?.agreement;
    if (previous === undefined || correctionLead(second.turn, second.event)?.agreement !== first.event) return;
    const edit = sourceExchange(history, previous);
    if (!edit || edit.after > first.turn.before || !edit.listenerIds?.includes(history.actor.id) ||
        !correctionLead(edit, previous)) return;
    return edit;
}

type ConversationPartner = Pick<CreatorActor, "id" | "name">;

function timelineNotice(turn: CreatorExchange, event: number) {
    const relay = correctionReply(turn, event);
    if (relay && / I was told the (?:withdrawal|reinstatement) came first\.(?: I heard this from .+\.)?$/u.test(relay.answer)) {
        return relay;
    }
}

// Only the shared original identifies possible recipients. A private message
// in someone’s source chain is never a reason to name them in the composer.
function knownListeners(history: CreatorHistory, relay: CreatorExchange, present: ConversationPartner[], cast: ConversationPartner[]) {
    const origin = relay.creator?.gameplay?.[0]?.agreement;
    if (origin === undefined) return [];
    const report = sourceExchange(history, origin);
    if (!report || report.after > relay.before || report.eventIds[0] !== origin ||
        !report.listenerIds?.includes(history.actor.id)) return [];
    // The agreement names player speech. Witnesses on the accepted
    // response can narrow the audience even when speech was public.
    const shared = (id: string) => report.listenerIds?.includes(id) &&
        (report.creator?.gameplay ?? []).every(effect =>
            (effect.source !== origin && effect.source !== report.eventIds[1]) ||
            !effect.event_witness_ids || effect.event_witness_ids.includes(id));
    if (!shared(history.actor.id)) return [];
    return present
        .filter(person => person.id !== history.actor.id && shared(person.id))
        .flatMap(person => messageAddress(person, cast) ?? []);
}

function messageAddress(person: ConversationPartner, cast: ConversationPartner[]) {
    const key = (name: string) => name.toLowerCase().replace(/’/gu, "'");
    const name = person.name.trim();
    if (!/^[\p{L}’'-]+(?: [\p{L}’'-]+){0,3}$/u.test(name)) return;
    const first = name.split(" ")[0];
    const others = cast.filter(other => other.id !== person.id);
    if (others.some(other => key(other.name) === key(name))) return;
    const ambiguous = others.some(other => key(other.name.split(/\s+/u)[0]) === key(first));
    if (ambiguous && !name.includes(" ")) return;
    return {name, address: ambiguous ? name : first};
}

// A messenger can repeat another person's story. Only the speakers of the
// two cited deliveries are candidates for a judgment about their timelines.
function rivalTimelines(accounts: ReturnType<typeof accountExchanges>, listener: CreatorActor, cast: ConversationPartner[]) {
    const choice = accounts[2];
    if (choice && (choice.turn.actor.id !== listener.id || choice.turn.listenerIds?.length !== 1 ||
        choice.turn.eventIds[0] !== choice.event || choice.turn.creator?.gameplay?.length !== 2 ||
        !choice.turn.response?.startsWith("You trust ") ||
        !accounts.slice(0, 2).every(({event}) => choice.turn.creator?.gameplay?.some(lead =>
            lead.kind === "lead" && lead.agreement === event)))) return;
    const reports = accounts.slice(0, 2).map(({ turn, event }) => {
        const notice = timelineNotice(turn, event);
        const origin = turn.creator?.gameplay?.[0]?.agreement;
        if (!notice || origin === undefined || turn.actor.id === listener.id ||
            !turn.listenerIds?.includes(listener.id)) return;
        const words = / I was told the (withdrawal|reinstatement) came first\.(?: I heard this from (.+)\.)?$/u.exec(notice.answer);
        const sender = messageAddress(turn.actor, cast);
        if (!words || !sender) return;
        const attribution = sender.name + " told me the " + words[1] + " came first." +
            (words[2] ? " They heard it from " + words[2] + "." : "");
        return {...sender, id: turn.actor.id, first: words[1], origin, attribution};
    });
    const [a, b] = reports;
    if (!a || !b || a.origin !== b.origin || a.first === b.first || a.id === b.id ||
        a.name.toLowerCase() === b.name.toLowerCase()) return;
    return [a, b];
}

export function HandoffReplies({ revision, listeners, onChoose, draft, present = [], cast = present }: {
    present?: ConversationPartner[];
    cast?: ConversationPartner[];
    revision: number;
    listeners: string[];
    onChoose: (text: string) => void;
    draft: string;
}) {
    const history = useContext(EarlierExchangeContext)?.history;
    const latest = history?.exchanges.at(-1);
    if (draft || !latest || latest.after !== revision || latest.actor.id !== history?.actor.id ||
        latest.listenerIds?.length !== listeners.length + 1 ||
        ![latest.actor.id, ...listeners].every(id => latest.listenerIds?.includes(id))) return null;
    const comparison = latest.creator?.gameplay?.at(-1);
    const verified = latest.reply && comparison?.kind === "lead" &&
        comparison.detail === latest.response && comparison.source === latest.creator?.source;
    const suggestion = (label: string, text = label) => (
        <button type="button" onClick={() => onChoose(text)}>{label}</button>
    );
    const question = (label: string, text = label) => (
        <div className="authored-handoff-replies">{suggestion(label, text)}</div>
    );
    // Only ask about the change this speaker just acknowledged in private.
    // Let the player decide whether to pass it on.
    if (verified && comparison.title === "Account reported" && listeners.length === 0 &&
        comparison.agreement !== undefined && comparison.agreement < comparison.source) {
        const change = directChange(comparison.detail);
        if (change) return question("Who heard that " + change + "?");
    }
    if (history && verified && (comparison.title === "Accounts differ" || comparison.title === "Account reported")) {
        const accounts = accountExchanges(history, latest);
        const detail = comparison.detail;
        // The recipient can ask for attribution using their own delivered
        // message. The messenger's private sources stay outside this reply.
        const sourceQuestion = "Who told you which came first?";
        const askedSource = /^who told you which came first\??$/iu.test(playerWords(latest, "").trim());
        const leads = latest.creator?.gameplay;
        if (!listeners.length && (accounts.length === 2 || accounts.length === 3) &&
            leads?.length === accounts.length && leads.every(lead =>
                lead.kind === "lead" && lead.source === comparison.source &&
                (!lead.event_witness_ids || lead.event_witness_ids.includes(latest.actor.id)))) {
            const rivals = rivalTimelines(accounts, latest.actor, cast);
            if (rivals) {
                const summary = rivals.map(source => source.attribution).join(" ");
                const prompt = "Whose timeline do you trust?";
                if (comparison.title === "Accounts differ" && accounts.length === 2 &&
                    (detail === summary + " " + prompt || detail === summary + " Those orders disagree. " + prompt)) {
                    return (
                        <div className="authored-handoff-replies" role="group" aria-label="Draft a reply about the timelines">
                            {rivals.map(({ id, address }) => (
                                <button key={id} type="button" onClick={() => onChoose("I trust " + address + "’s timeline.")}>
                                    Trust {address}
                                </button>
                            ))}
                            {!askedSource && suggestion(sourceQuestion)}
                        </div>
                    );
                }
                if (comparison.title === "Account reported") {
                    const chosen = rivals.find(person => {
                        const trust = "You trust " + person.name + "’s timeline.";
                        if (accounts[2] && !accounts[2].turn.response?.startsWith(trust)) return false;
                        return detail.startsWith(trust + " " + person.attribution) || detail === summary + " " + trust;
                    });
                    const other = chosen && rivals.find(person => person.id !== chosen.id);
                    if (other) return question("Ask " + other.address, "What order did " + other.address + " give you?");
                }
            }
        }
        // A missing or private rival is not a two-way decision. A single
        // citation can still answer a direct source question in dialogue.
        if (detail.endsWith("Whose timeline do you trust?") ||
            detail.includes("different versions from the same messenger.")) return null;
        if (!listeners.length && !askedSource) {
            for (const { turn, event } of accounts) {
                const notice = timelineNotice(turn, event);
                if (notice && turn.actor.id !== latest.actor.id &&
                    detail.startsWith(notice.speaker + " told me the ")) {
                    return question(sourceQuestion);
                }
            }
        }
        // A later delivery can carry older news. Offer both orders only if
        // the listener asks and the two notices are visible to this audience.
        const changes = accounts.map(({ turn, event }) => heardChange(turn, event)).filter(Boolean);
        if (!listeners.length && changes.length === 2 &&
            changes.includes("withdrawal") && changes.includes("reinstatement")) {
            if (comparison.title === "Accounts differ") {
                if (/^I heard about the (?:withdrawal|reinstatement) first\b.+ Which happened first\?$/u.test(detail)) {
                    return (
                        <div className="authored-handoff-replies" role="group" aria-label="Draft which change came first">
                            <button type="button" onClick={() => onChoose("The withdrawal came first.")}>Withdrawal first</button>
                            <button type="button" onClick={() => onChoose("The reinstatement came first.")}>Reinstatement first</button>
                        </div>
                    );
                }
                if (!accounts.some(({ turn, event }) => timelineNotice(turn, event)) &&
                    detail.includes("said the correction was reinstated.") &&
                    detail.includes("said the correction was withdrawn.")) {
                    return question("Which came first?");
                }
            } else if (/(?:^|\. )(?:So|You’re saying|You said|You told me) the (?:withdrawal|reinstatement) came first\./u.test(detail) ||
                /^(?:You told me about the (?:withdrawal|reinstatement) first, then the |I heard both from you\. The (?:withdrawal|reinstatement) came before the )/u.test(detail)) {
                const notice = originalNotice(history, accounts);
                const targets = notice ? knownListeners(history, notice, present, cast) : [];
                const confirmed = /^(?:So|You’re saying) the /u.test(detail);
                if (!targets.length) return confirmed ? question("Which version stands now?") : null;
                return (
                    <div className="authored-handoff-replies">
                        {confirmed && <button type="button" onClick={() => onChoose("Which version stands now?")}>
                            Which version stands now?
                        </button>}
                        <select aria-label="Draft a message about the order" value="" onChange={event => {
                            const to = targets.find(person => person.name === event.currentTarget.value);
                            if (to) onChoose("Tell " + to.address + " which came first.");
                        }}>
                            <option value="" disabled>Tell someone…</option>
                            {targets.map(person => <option key={person.name} value={person.name}>{person.name}</option>)}
                        </select>
                    </div>
                );
            }
        }
        if (comparison.title === "Accounts differ" && accounts.length > 1 &&
            accounts.some(({ turn, event }) => correctionReply(turn, event)) &&
            /(?:passed on the correction|said the correction was (?:withdrawn|reinstated)\.)/u.test(detail) &&
            !/^who (?:said what|told you what)\??$/iu.test(playerWords(latest, "").trim())) {
            return question("Who said what?");
        }
    }
    const count = handoffCount(latest);
    if (!count) return null;
    const reply = (label: string) => onChoose(`The ${label.toLowerCase()} one.`);
    const button = (label: string) => (
        <button type="button" key={label} onClick={() => reply(label)}>
            {count === 2 ? `${label} one` : label}
        </button>
    );
    const labels = count === 2 ? ["Earlier", "Later"] :
        count <= 4 ? Array.from({ length: count }, (_, i) => orderLabel(i + 1)) : undefined;
    return (
        <div role="group" aria-label="Draft a reply about the handoff" className="authored-handoff-replies">
            {labels ? labels.map(button) : (
                <>
                    {button("First")}
                    {/* Bound the number of options even for an unusually large count in a saved line. */}
                    {count <= 100 && (
                        <select aria-label="Choose a handoff by order" defaultValue=""
                            onChange={event => {
                                const order = Number(event.currentTarget.value);
                                if (order > 1 && order < count) reply(orderLabel(order));
                            }}>
                            <option value="" disabled>By order…</option>
                            {Array.from({ length: count - 2 }, (_, i) =>
                                <option key={i + 2} value={i + 2}>{orderLabel(i + 2)}</option>
                            )}
                        </select>
                    )}
                    {button("Last")}
                </>
            )}
        </div>
    );
}

export function LatestExchangeLink({ feed, hidden }: {
    feed: RefObject<HTMLDivElement | null>;
    hidden: boolean;
}) {
    const reader = useContext(EarlierExchangeContext);
    if (!reader?.history) return null;
    const history = reader.history;
    const accounts = accountExchanges(history, history.exchanges.at(-1));
    return (
        <button type="button" className="reader-jump reader-latest-source" hidden={hidden}
            onClick={(event) => {
                if (accounts.length > 1) {
                    // Start with the earlier account. Tab moves to the next
                    // one without opening a separate chooser over the draft.
                    const first = feed.current?.querySelector<HTMLButtonElement>(
                        ".reader-transcript > li:last-child .authored-account-links button",
                    );
                    first?.focus({ preventScroll: true });
                    first?.scrollIntoView({ block: "start" });
                    return;
                }
                const sources = feed.current?.querySelectorAll<HTMLButtonElement>(
                    ".reader-transcript > li:last-child .reader-turn-response [data-reader-source]",
                );
                const last = sources?.item(sources.length - 1);
                if (last) reader.open(Number(last.dataset.readerSource), event.currentTarget);
            }}
        >
            {accounts.length > 1 ? "Compare accounts" : "Read linked exchange"}
        </button>
    );
}

export function EarlierExchange({
    event,
    label = "Read earlier exchange",
    showAudience = false,
}: {
    event: number;
    label?: string;
    showAudience?: boolean;
}) {
    const reader = useContext(EarlierExchangeContext);
    const earlier = sourceExchange(reader?.history, event);
    if (!reader || !earlier) return null;
    // A citation can point to either side of the conversation. Show who
    // was there without claiming that anyone saw the action being discussed.
    const audience = showAudience && earlier.listenerIds?.includes(earlier.actor.id);
    const participants = reader.history?.participants ?? [];
    const names = audience && participants.length ? creatorParticipantLabels(participants) : null;
    const others = names
        ? participants.filter(person => person.id !== earlier.actor.id && earlier.listenerIds?.includes(person.id))
              .map(person => names.get(person.id) ?? person.name)
        : earlier.witnesses;
    return (
        <button
            type="button"
            className={showAudience ? "sheet-source authored-account-source" : "sheet-source"}
            data-reader-source={earlier.after}
            onClick={(e) => reader.open(earlier.after, e.currentTarget)}
        >
            {audience ? <>
                <span>Read your exchange with {names?.get(earlier.actor.id) ?? earlier.actor.name}</span>
                {!!others?.length && <small>Also heard by {others.join(", ")}</small>}
            </> : label}
        </button>
    );
}

function GameplayRows({ exchange }: { exchange: CreatorExchange }) {
    const gameplay = exchange.creator?.gameplay;
    if (!gameplay?.length) return null;
    return (
        <ul className="authored-receipt-events">
            {gameplay.map(
                (
                    {
                        kind,
                        title,
                        detail,
                        source,
                        event_witnesses,
                        agreement,
                        trust,
                        practical,
                        handoff,
                        division,
                        conduct,
                    },
                    index,
                ) => (
                    <li key={`${source}-${kind}-${index}`}>
                        <strong>{title}</strong>
                        {division?.relay ? <>
                            {division.relay.place_offer ? <>
                                <span>{division.relay.place_offer.holder} · one return place</span>
                                {division.relay.place_offer.condition && <span>{division.relay.place_offer.condition}</span>}
                                {division.relay.place_offer.public_source != null &&
                                    <span>{division.relay.place_offer.individual ? "Spoken to one person" : "Heard by the waiting group"} · {division.relay.place_offer.member_reply}</span>}
                                {division.relay.place_offer.assigned_to &&
                                    <span>Recognizing the person on return · {division.relay.place_offer.assigned_to}</span>}
                                {division.relay.place_offer.returned && <span>The person reclaimed their place.</span>}
                            </> : division.relay.finding ? <>
                                {division.relay.inspection_part && <span>Inspected · {division.relay.inspection_part}</span>}
                                <span>{division.speaker}’s finding · {division.relay.finding}</span>
                            </> : <>
                                <span>{division.relay.issuer}’s account of {division.relay.subject}</span>
                                <span>{division.relay.delivery !== undefined
                                    ? "Passed on by you" : "You asked to pass it on"}</span>
                                {division.relay.recipient && <span>Recipient · {division.relay.recipient}</span>}
                            </>}
                        </> : division && <>
                            <span>{division.helper} · {division.helper_task}</span>
                            {division.player_task && <span>Your part · {division.player_task}</span>}
                            {division.recipient && <span>Recipient · {division.recipient}</span>}
                        </>}
                        {practical ? (
                            <>
                                <span>
                                    {practical.tool} · {practical.operation} ·{" "}
                                    {practical.target}
                                </span>
                                <span>{practical.limit}</span>
                            </>
                        ) : (
                            detail && <span>{detail}</span>
                        )}
                        {event_witnesses?.length ? (
                            <small>Witnessed by {event_witnesses.join(", ")}</small>
                        ) : null}
                        <small>
                            Event {source}
                            {agreement !== undefined && (title === "Recalls the player’s view"
                                ? <> · Account {agreement} <EarlierExchange event={agreement} label="Read the source" /></>
                                : ` · Agreement ${agreement}`)}
                            {conduct?.account !== undefined && (
                                <EarlierExchange
                                    event={conduct.account}
                                    label="Read the original observation"
                                />
                            )}
                            {handoff && (
                                <>
                                    <EarlierExchange
                                        event={handoff.work}
                                        label="View the witnessed work"
                                    />
                                    <EarlierExchange
                                        event={handoff.signed}
                                        label="View the signed handoff"
                                    />
                                    {handoff.delivered !== source && (
                                        <EarlierExchange
                                            event={handoff.delivered}
                                            label="View the delivery"
                                        />
                                    )}
                                </>
                            )}
                            {trust?.basis !== undefined &&
                                ` · Based on event ${trust.basis}`}
                        </small>
                        {!handoff && conduct?.kind === "account_recalled" &&
                            conduct.basis < source &&
                            (title === "Handoff scope confirmed" || title === "Witness signs the handoff") && (
                                <EarlierExchange
                                    event={conduct.basis}
                                    label={title === "Handoff scope confirmed"
                                        ? "Read the handoff offer" : "Read the witnessed check"}
                                />
                            )}
                        {trust?.basis !== undefined &&
                            trust.basis !== source && (
                                <EarlierExchange event={trust.basis} />
                            )}
                    </li>
                ),
            )}
        </ul>
    );
}

const voiceFallback: Record<CreatorVoiceFallbackReason, string> = {
    rule_response:
        "The story rules determined this answer from your shared history.",
    witnessed_recall:
        "Checked what you and this character heard on this timeline.",
    model_unavailable: "No local model was ready.",
    generation_failed: "The local model could not finish generating this reply.",
    wording_rejected: "The generated wording did not pass the scene or dialogue checks.",
    unsupported_turn: "Local phrasing was unavailable for this turn.",
    busy: "The local model was busy.",
    stale: "The active session changed during generation.",
    unavailable: "The local model request could not be completed.",
};

export function AuthoredTurnReceipt({
    exchange,
    voice,
    interpreted = false,
    acceptedReply,
    replacedWording = false,
}: {
    exchange: CreatorExchange;
    voice?: CreatorTurnVoice;
    interpreted?: boolean;
    acceptedReply?: ReactNode;
    replacedWording?: boolean;
}) {
    const effects = exchange.creator;
    const structured =
        exchange.input.startsWith("Open scene: {") ||
        (exchange.input.startsWith("Share a firsthand account with ") &&
            Boolean(exchange.interpretation?.original));
    const modelLabel = voice?.provenance === "local_model" && (
        voice.suggested_lead ? "Local model suggestion"
            : voice.presentation ? "Local model reaction" : "Local model dialogue"
    );
    return (
        <div className="authored-turn-receipt">
            <p className="authored-turn-source">
                Accepted {exchange.eventIds.length === 1 ? "event" : "events"}{" "}
                {exchange.eventIds.join(", ")} ·{" "}
                {voice?.provenance === "local_model"
                    ? `${modelLabel} · ${voice.model_profile}`
                    : voice?.reason === "witnessed_recall"
                      ? "Conversation memory"
                      : exchange.arrival
                        ? "Accepted world action"
                        : "Authored response"}
            </p>
            {voice?.witnessed_event !== undefined && voice.witnessed_event <= exchange.before && (
                <p className="authored-turn-source">
                    Witnessed event {voice.witnessed_event}{" "}
                    <EarlierExchange event={voice.witnessed_event} label="Read witnessed exchange" />
                </p>
            )}
            {voice?.provenance === "local_model" && voice.suggested_lead && (
                <p className="authored-turn-source">
                    <strong>Lead behind the suggestion</strong>{" "}
                    {voice.suggested_lead}
                </p>
            )}
            {voice?.provenance === "authored_fallback" && (
                <p className="authored-turn-source">
                    {voiceFallback[voice.reason]}
                </p>
            )}
            {exchange.timedArrival && (
                <p className="authored-turn-source">
                    {exchange.timedArrival.actor.name} arrives · Event{" "}
                    {exchange.timedArrival.source}
                </p>
            )}
            <GameplayRows exchange={exchange} />
            {effects &&
                (effects.notes.length > 0 ||
                    effects.stats.length > 0 ||
                    !!effects.scenes?.length ||
                    effects.ending) && (
                    <ul className="authored-receipt-events">
                        {effects.notes.map(({ id, title, phrase }) => (
                            <li key={`note-${id}`}>
                                <strong>{title}</strong>
                                <span>Note matched “{phrase}”.</span>
                                <small>Event {effects.source}</small>
                            </li>
                        ))}
                        {effects.stats.map(
                            ({ id, name, previous, value, phrase }) => (
                                <li key={`stat-${id}`}>
                                    <strong>
                                        {name} {previous} → {value}
                                    </strong>
                                    <span>Matched “{phrase}”.</span>
                                    <small>Event {effects.source}</small>
                                </li>
                            ),
                        )}
                        {effects.scenes?.map(({ id, title, source }) => (
                            <li key={`scene-${id}`}>
                                <strong>{title}</strong>
                                <span>Scene reached</span>
                                <small>Event {source}</small>
                            </li>
                        ))}
                        {effects.ending && (
                            <li>
                                <strong>{effects.ending.title}</strong>
                                <span>{effects.ending.epilogue}</span>
                                <small>
                                    Ending · Event {effects.ending.source}
                                </small>
                            </li>
                        )}
                    </ul>
                )}
            {interpreted && (
                <div className="reader-turn-option-group">
                    <strong>{structured && exchange.interpretation?.label
                        ? exchange.interpretation.label
                        : "Accepted interpretation"}</strong>
                    <p style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
                        {structured ? playerWords(exchange) : exchange.input}
                    </p>
                    {structured && (
                        <details style={{ minWidth: 0, maxWidth: "100%" }}>
                            <summary>Technical details</summary>
                            <code style={{ whiteSpace: "pre-wrap", overflowWrap: "anywhere" }}>
                                {exchange.input}
                            </code>
                        </details>
                    )}
                    {exchange.interpretation?.model_profile && (
                        <small className="reader-narration-source">
                            Local model ·{" "}
                            {exchange.interpretation.model_profile}
                        </small>
                    )}
                </div>
            )}
            {acceptedReply && replacedWording && (
                <details className="reader-turn-option-group">
                    <summary>Saved wording before local dialogue</summary>
                    <p>{exchange.response}</p>
                </details>
            )}
            {acceptedReply && !replacedWording && (
                <div className="reader-turn-option-group">
                    <strong>
                        {exchange.reply
                            ? "Accepted reply"
                            : "Accepted narration"}
                    </strong>
                    {acceptedReply}
                </div>
            )}
        </div>
    );
}

export function AuthoredStoryRecord({
    scope,
    history,
    title,
    onOpenExchange,
}: {
    scope: Scope;
    history: CreatorHistory | null;
    title: CreatorTitle;
    onOpenExchange: (boundary: number) => void;
}) {
    if (!history) return <p className="sheet-dim">Opening the story record.</p>;

    const { goal, agreements, custody, ending, scenes, work, direction } =
        history.creator ?? {};
    const directionBeforeGoal = direction && goal && direction.source < goal.source;
    const latestRole = history.latestRole;
    const roleRecord = latestRole?.record;
    const partners = (history.participants ?? []).flatMap((actor) => {
        const partner = activePartnerCommitment(history, actor.id);
        return partner ? [{ actor, partner }] : [];
    });
    const clues = title.creator_rules?.endings.flatMap((ending) => {
        const hint = ending.hint?.trim();
        if (!hint) return [];
        const stat = history.creator?.stats.find(
            ({ id }) => id === ending.condition?.stat,
        );
        return [{ id: ending.id, hint, stat }];
    });
    const link = (source: number, context: string) => (
        <CreatorSource
            history={history}
            source={source}
            context={context}
            onOpen={onOpenExchange}
        />
    );

    return (
        <>
            <section className="sheet-section">
                <h3>Goal</h3>
                {goal ? (
                    <ul className="sheet-records">
                        <li>
                            <span>
                                <strong>{goal.title}</strong> ·{" "}
                                {goal.status === "completed"
                                    ? "Completed"
                                    : "Active"}
                            </span>
                            {link(goal.source, `Goal: ${goal.title}`)}
                        </li>
                    </ul>
                ) : (
                    <p className="sheet-dim">No goal has been set.</p>
                )}
            </section>
            {direction && direction.source > 0 && (direction.decision || direction.next) && (
                <section className="sheet-section">
                    <h3>{directionBeforeGoal ? "Earlier scene direction" : "Latest scene direction"}</h3>
                    {directionBeforeGoal && <p className="sheet-dim">This record precedes the latest goal.</p>}
                    {direction.decision && <p>{direction.decision}</p>}
                    {direction.next && direction.next !== direction.decision && (
                        <p>
                            <strong>Recorded next step</strong><br />
                            {direction.next}
                        </p>
                    )}
                    <CreatorSource
                        history={history}
                        source={direction.source}
                        label="Latest direction record"
                        context={direction.decision || direction.next}
                        onOpen={onOpenExchange}
                    />
                </section>
            )}
            {latestRole && (
                <section className="sheet-section">
                    <h3>Latest recorded work roles</h3>
                    {roleRecord ? (
                        <>
                            <p><strong>{roleRecord.effect.title}</strong></p>
                            {roleRecord.division.helper_task && (
                                <p><strong>Recorded helper role</strong><br />
                                    {roleRecord.division.helper && `${roleRecord.division.helper}: `}
                                    {roleRecord.division.helper_task}</p>
                            )}
                            {roleRecord.division.player_task && (
                                <p><strong>Recorded player role</strong><br />{roleRecord.division.player_task}</p>
                            )}
                            {roleRecord.effect.detail && roleRecord.effect.detail !== direction?.decision &&
                                roleRecord.effect.detail !== direction?.next && <p>{roleRecord.effect.detail}</p>}
                            <CreatorSource
                                history={history}
                                source={latestRole.source}
                                originalScope={roleRecord.exchange.originalScope}
                                context={roleRecord.effect.title}
                                label="Latest work role record"
                                onOpen={onOpenExchange}
                            />
                        </>
                    ) : <p className="sheet-dim">Role record unavailable in this view · Source event {latestRole.source}</p>}
                </section>
            )}
            <section className="sheet-section">
                <h3>Agreements and obligations</h3>
                {agreements?.length ? (
                    <ul className="sheet-records">
                        {agreements.map(
                            (agreement) => (
                                <li key={agreement.id}>
                                    <span>
                                        <strong>{agreement.partner}</strong> · {agreement.status}
                                        <AgreementResponsibility agreement={agreement} history={history} />
                                        <br />
                                        {agreement.terms}
                                    </span>
                                    <AgreementSources agreement={agreement} history={history} onOpen={onOpenExchange} />
                                </li>
                            ),
                        )}
                    </ul>
                ) : (
                    <p className="sheet-dim">
                        No formal agreements have been recorded.
                    </p>
                )}
            </section>
            {!!partners.length && (
                <section className="sheet-section">
                    <h3>Current partner commitments</h3>
                    <ul className="sheet-records">
                        {partners.map(({ actor, partner }) => (
                            <PartnerCommitmentRow
                                key={actor.id}
                                actorName={actor.name}
                                partner={partner}
                                history={history}
                                onOpen={onOpenExchange}
                            />
                        ))}
                    </ul>
                </section>
            )}
            {!!custody?.length && (
                <section className="sheet-section">
                    <h3>Custody</h3>
                    <ul className="sheet-records">
                        {custody.map(
                            ({ name, holder, allocation, source }, index) => (
                                <li key={`${source}-${name}-${index}`}>
                                    <span>
                                        <strong>{name}</strong> · {holder}
                                        <br />
                                        {allocation}
                                    </span>
                                    {link(source, `${name} · Held by ${holder}`)}
                                </li>
                            ),
                        )}
                    </ul>
                </section>
            )}
            {!!work?.length && (
                <section className="sheet-section">
                    <h3>Objects</h3>
                    <ul className="sheet-records">
                        {work.map(({ name, condition, source }) => (
                            <li key={`${source}-${name}`}>
                                <span>
                                    <strong>{name}</strong> · {condition}
                                </span>
                                {link(source, `${name} · Condition: ${condition}`)}
                            </li>
                        ))}
                    </ul>
                </section>
            )}
            {!!clues?.length && !ending && (
                <section className="sheet-section">
                    <h3>Ending clues</h3>
                    <ul className="sheet-records">
                        {clues.map(({ id, hint, stat }) => (
                            <li key={id}>
                                <span>
                                    {hint}
                                    {stat && (
                                        <>
                                            <br />
                                            <small>
                                                {stat.name} · {stat.value} /{" "}
                                                {stat.max}
                                                {stat.unit && ` ${stat.unit}`}
                                            </small>
                                        </>
                                    )}
                                </span>
                                {stat?.source !== undefined &&
                                    link(stat.source, `Ending clue: ${stat.name}`)}
                            </li>
                        ))}
                    </ul>
                </section>
            )}
            {(ending || !!scenes?.length) && (
                <section className="sheet-section">
                    <h3>Story milestones</h3>
                    <ul className="sheet-records">
                        {scenes?.map(({ id, title, source }) => (
                            <li key={id}>
                                <span>{title}</span>
                                {link(source, `Story milestone: ${title}`)}
                            </li>
                        ))}
                        {ending && (
                            <li>
                                <span>
                                    <strong>{ending.title}</strong>
                                    <br />
                                    {ending.epilogue}
                                </span>
                                {link(ending.source, `Ending: ${ending.title}`)}
                            </li>
                        )}
                    </ul>
                </section>
            )}
            <section className="sheet-section">
                <h3>Turn receipts</h3>
                {history.exchanges.length ? (
                    <ul className="sheet-records authored-receipts">
                        {history.exchanges
                            .slice()
                            .reverse()
                            .map((exchange) => (
                                <li key={exchange.id}>
                                    <div>
                                        <strong>
                                            {historyWords(scope, history.playerId, exchange)}
                                        </strong>
                                        <GameplayRows exchange={exchange} />
                                    </div>
                                    {link(exchange.after, `Turn receipt. ${historyWords(scope, history.playerId, exchange)}`)}
                                </li>
                            ))}
                    </ul>
                ) : (
                    <p className="sheet-dim">No turns have been accepted.</p>
                )}
            </section>
        </>
    );
}
