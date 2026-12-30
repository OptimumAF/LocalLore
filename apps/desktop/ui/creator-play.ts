import {
    creatorHost,
    recordCreatorRevision,
    rememberCreatorEnding,
    type CreatorTitle,
} from "./creator-library";
import {
    parseCreatorEffects,
    parseCreatorState,
    type CreatorDialogueEffects,
    type CreatorGameplay,
    type CreatorState,
} from "./creator-play-effects";
import {
    getPlayerPreferenceEdit,
    replyLengthKey,
    responsePrefix,
} from "./desktop-preferences";
import { sameScope, type Request, type Scope, type TurnStatus } from "./model";
import { rememberSessionPreview } from "./shell-catalog";
import {
    checkedPageV2,
    type InspectionQueryV2,
    type SourceV2,
} from "./v2-view-model";

export type CreatorActor = {
    id: string;
    name: string;
    place: string;
    placeId?: string;
    opening: string;
    portrait?: string;
    confidence?: string;
};

type TimedVisitor = { id: string; place: string; source: number };
type ScheduledActorPresence = { id: string; present: boolean };

export function creatorActorHere(
    actor: CreatorActor,
    place: string | undefined,
    preview?: ScheduledActorPresence,
): boolean {
    return actor.placeId === place && (actor.id !== preview?.id || preview.present);
}

export function creatorCast(
    title: CreatorTitle,
    direction?: CreatorState["direction"],
    timedVisitor?: TimedVisitor,
): CreatorActor[] {
    const {
        placeId,
        supportingCharacter,
        supportingSpeaker,
        supportingPlaceId,
    } = title;
    const cast: CreatorActor[] = [
        {
            id: title.speaker,
            name: title.characterName,
            place: title.place,
            opening: title.opening,
            confidence: title.confidence,
            portrait: title.portrait,
            placeId,
        },
    ];
    if (
        placeId &&
        supportingCharacter &&
        supportingSpeaker &&
        supportingPlaceId
    ) {
        cast.push({
            id: supportingSpeaker,
            name: supportingCharacter.name,
            place: supportingCharacter.place,
            opening: supportingCharacter.opening,
            confidence: supportingCharacter.confidence,
            portrait: supportingCharacter.portrait,
            placeId: supportingPlaceId,
        });
    }
    title.ensemble?.forEach((member, i) => {
        const binding = title.ensembleCast?.[i];
        if (binding) cast.push({ ...member, ...binding });
    });
    if (!direction && !timedVisitor) return cast;
    return cast.map(actor => {
        const location = timedVisitor?.id === actor.id
            ? timedVisitor.place
            : direction?.partners[actor.id]?.location;
        const place = location && cast.find(p => p.placeId === location);
        return place ? { ...actor, place: place.place, placeId: place.placeId } : actor;
    });
}

export function creatorWrittenDestination(
    draft: string,
    destinations: readonly CreatorActor[],
    present: readonly CreatorActor[],
    partners: NonNullable<CreatorState["direction"]>["partners"],
    visit?: { speaker: CreatorActor; exchanges: readonly CreatorExchange[] },
): (CreatorActor & { purpose: string; needsConsent?: string; alone?: boolean }) | undefined {
    const normalize = (text: string) =>
        text.normalize("NFKC").trim().toLowerCase().replace(/\s+/g, " ");
    // A direct departure can have a second sentence for the next scene.
    // Keep its wording in the arrival draft, including newlines and questions.
    const clauses = /^([^.!?;\n]+)(?:[.!]|\r?\n|$)([\s\S]*)$/u.exec(draft.trim());
    if (!clauses) return;
    const travel = clauses[1].trim();
    const following = clauses[2].trim();
    if (/^(?:actually\b|unless\b|if\b|on second thought\b)/iu.test(following)) return;
    // The player may lead with an already agreed companion. Resolve that
    // person here too so "Cora and I" can never imply her consent.
    const pair = /^([^,;!?]+?)\s+and\s+I\s+(.+)$/iu.exec(travel);
    const alongside = /^(?:i\s+)?(go|walk|head|move|travel|return|come)\s+with\s+(.+?)\s+(to|into)\s+(.+)$/iu.exec(travel);
    // A plural departure needs the same witnessed invitation as “there”.
    // Treat “together” as a modifier only after checking the full place name.
    const shared = /^we\s+(.+)$/iu.exec(travel);
    const depart = alongside ? [alongside[1], alongside[3], alongside[4]].join(" ") : pair ? pair[2] : shared?.[1] ?? travel;
    const intent = /^(?:i\s+)?(?:(?:go|walk|head|move|travel|return|come|make my way|make our way)\s+(?:(?:back|upstairs|downstairs|over|across)\s+)?(?:to|into)\s+|(?:head for|visit|approach|go see|go find)\s+)(.+)$/iu.exec(depart);
    const target = intent?.[1];
    if (target && /^(?:if|unless|when)\b/iu.test(target)) return;
    const bare = (s: string) => normalize(s).replace(/^the /u, "");
    const matchPlace = (text: string, purpose = "") => {
        const label = bare(text);
        if (!label) return;
        const exact = destinations.filter(({ placeId, place, name }) =>
            placeId && (bare(place) === label || bare(name) === label));
        if (exact.length) {
            return new Set(exact.map(p => p.placeId)).size === 1 ? exact[0] : undefined;
        }
        // Use cast and route names, never a substring of an arbitrary word.
        // A short place (e.g. "the hall") may name multiple exits. The
        // addressee of a conversation can distinguish them, not a guess.
        const called = (person: CreatorActor) => bare(person.name).split(" ")[0];
        const places = destinations.filter(p => p.placeId && bare(p.place).endsWith(" " + label));
        const people = destinations.filter(p => p.placeId && called(p) === label);
        const matches = [...places, ...people];
        if (!matches.length || present.some(p =>
            called(p) === label || bare(p.name) === label ||
            bare(p.place) === label || bare(p.place).endsWith(" " + label))) return;
        if (new Set(matches.map(p => p.placeId)).size === 1) return matches[0];
        const recipient = /^(?:ask|meet|tell|see|find|speak to|talk to|talk with)\s+(.+)$/iu.exec(purpose)?.[1];
        if (!recipient || people.length) return;
        const subject = normalize(recipient);
        const named = places.filter(p => bare(p.name) !== bare(p.place) &&
            [bare(p.name), called(p)].some(n => subject === n || subject.startsWith(n + " ")));
        return new Set(named.map(p => p.placeId)).size === 1 ? named[0] : undefined;
    };
    if (!target || shared) {
        // Resolve "there" only against a witnessed, still-active invitation.
        // A route in a suggestion, a resident's private task, or a second
        // outstanding trip cannot supply consent or choose the destination.
        if (!visit || pair || alongside) return;
        if (!target && (following ||
            !/^(?:(?:okay|ok|yes|right|now)[,\s]+)?(?:let['’]s\s+|we\s+|i\s+)?(?:go|head|walk|travel|move|make our way)(?:\s+over)?\s+there(?:\s+(?:now|together|then))*$/iu.test(travel))) return;
        const { speaker, exchanges } = visit;
        const agreement = partners[speaker.id];
        if (agreement?.role !== "companion" || agreement.location !== speaker.placeId ||
            Object.values(partners).some(p => p !== agreement && p.location === speaker.placeId &&
                (p.role === "companion" || p.role === "visiting"))) return;
        const accepted = exchanges.find(turn => turn.actor.id === speaker.id &&
            turn.creator?.gameplay?.some(effect => effect.source === agreement.source &&
                effect.title === "Invitation answered" && effect.kind === "agreed"));
        if (!accepted || exchanges.some(turn => turn.after > accepted.after && turn.arrival)) return;
        const terms = normalize(agreement.terms);
        if (/\b(?:if|unless|until|before|after|or|instead|except|without|not)\b/iu.test(terms)) return;
        const route = /\b(?:to|into|towards?|visit|meet|see)\s+([^.,;!?]+?)(?=\s+(?:so|to|and|with|for|while)\b|[.,;!?]|$)/giu;
        const places = [...terms.matchAll(route)].map(part => matchPlace(part[1])).filter(Boolean);
        const [agreed] = places;
        if (!agreed || places.some(place => place?.placeId !== agreed.placeId)) return;
        if (target) {
            const named = matchPlace(target) ?? matchPlace(target.replace(/\s+together$/iu, ""));
            if (named?.placeId !== agreed.placeId) return;
        }
        return { ...agreed, purpose: following };
    }
    const full = matchPlace(target);
    if (full && !pair && !alongside) return { ...full, purpose: following };
    if (/\b(if|unless|when|before|after|or|instead|provided|until)\b/iu.test(target)) return;
    const parts = /^(.+?)(?:\s+with\s+(.+?)|\s+(alone|on my own|by myself))?(?:\s+(?:to|so i can)\s+(.+))?$/iu.exec(target);
    if (!parts || ((pair || alongside) && (parts[2] || parts[3]))) return;
    const destination = full ?? matchPlace(parts[1], parts[4]);
    if (!destination) return;
    const companion = pair?.[1] ?? alongside?.[2] ?? parts[2];
    let needsConsent: string | undefined;
    if (companion) {
        const named = normalize(companion);
        const matches = present.filter(person =>
            [person.name, person.name.split(/\s+/u)[0]].some(name => normalize(name) === named));
        if (matches.length !== 1) return;
        const person = matches[0];
        const terms = partners[person.id];
        if (terms?.role !== "companion" && !(terms?.role === "visiting" && terms.home === destination.placeId))
            needsConsent = person.name;
    }
    const purpose = parts[4] ? draft.trim().slice(travel.lastIndexOf(parts[4])) : following;
    return { ...destination, purpose, needsConsent, alone: parts[3] ? true : undefined };
}

/** Offer a separate turn here only when the next sentence starts an
 * explicit personal departure. Recheck travel when that draft is sent. */
export function creatorDepartureAfterLine(
    draft: string,
    readTravel: (text: string) => ReturnType<typeof creatorWrittenDestination>,
) {
    const match = /^([^.!?;\n]+)([.!?;\n])\s*(I\s+[\s\S]+)$/iu.exec(draft.trim());
    if (!match) return;
    const [, clause, separator, departure] = match;
    const destination = readTravel(departure);
    if (!destination) return;
    const line = (clause + (separator === ";" ? "" : separator)).trim();
    return { line, departure, place: destination.place };
}

/** A named trip can be checked now. The ownership clause can wait in the
 * arrival composer until the player decides who actually holds the item. */
export function creatorTravelHandoff(
    draft: string,
    readTravel: (text: string) => ReturnType<typeof creatorWrittenDestination>,
) {
    const clauses = /^([^.!?;\n]+?)\s+and\s+((?:I\s+)?(?:leave|return|give|hand|pass|keep|put|place)\b[\s\S]*)$/iu.exec(draft.trim());
    if (!clauses) return;
    const [, departure, handoff] = clauses;
    // An unspecified owner or an unnamed recipient is consequential. An
    // explicitly named recipient can still use the ordinary gameplay route.
    if (!/\b(?:owner|keeper|holder|custodian)\b|\b(?:their|her|his|its)\s+(?:hands|care|keeping)\b|\b(?:to|with)\s+(?:them|him|her)\b/iu.test(handoff)) return;
    const destination = readTravel(departure);
    if (!destination) return;
    return { departure, handoff, destination };
}

export type CreatorExchange = {
    id: string;
    input: string;
    response: string;
    reply: boolean;
    before: number;
    after: number;
    eventIds: number[];
    actor: CreatorActor;
    witnesses?: string[];
    /** Where the exchange happened, independent of an actor's location today. */
    exchangePlace?: string;
    listenerIds?: string[];
    witnessedAnswer?: string;
    timedArrival?: { actor: CreatorActor; source: number };
    arrival?: true;
    canForkAfter?: false;
    arrivalVoice?: { actor: CreatorActor; text: string };
    earlierArrivalVoices?: { actor: CreatorActor; text: string }[];
    firstMeeting?: boolean;
    originalScope?: Scope;
    interpretation?: CreatorInputOrigin;
    creator?: CreatorDialogueEffects;
};
export function playerWords(
    exchange: Pick<CreatorExchange, "input" | "interpretation">,
    unavailable = "Open the exchange to review this turn.",
) {
    if (exchange.interpretation?.original) return exchange.interpretation.original;
    if (!exchange.input.startsWith("Open scene: {")) return exchange.input;
    try {
        const proposal = JSON.parse(exchange.input.slice("Open scene: ".length));
        if (typeof proposal.original === "string" && proposal.original.trim()) return proposal.original;
    } catch {
        // Earlier records may not contain a recoverable player quotation.
    }
    return unavailable;
}

export type CreatorSession = {
    session: string;
    scope: Scope;
    revision: number;
};
type CreatorHistoryParticipant = Pick<CreatorActor, "id" | "name"> & { home?: string };

/** Keep namesake labels stable across travel and historical displays. */
export function creatorParticipantLabels(participants: CreatorHistoryParticipant[]) {
    return new Map(participants.map((person) => {
        const namesakes = participants.filter(other => other.name === person.name);
        if (namesakes.length === 1) return [person.id, person.name] as const;
        const sameHome = namesakes.filter(other => other.home === person.home);
        const home = person.home ? ` · ${person.home}` : "";
        const suffix = sameHome.length > 1 ? ` (${sameHome.indexOf(person) + 1})` : "";
        return [person.id, person.name + home + suffix] as const;
    }));
}

export type CreatorHistory = {
    /** Original story location distinguishes namesakes even after they travel. */
    participants?: CreatorHistoryParticipant[];
    exchanges: CreatorExchange[];
    citedExchanges?: CreatorExchange[];
    latestRole?: {
        source: number;
        record?: { exchange: CreatorExchange; effect: CreatorGameplay; division: NonNullable<CreatorGameplay["division"]> };
    };
    earlier: number;
    playerName: string;
    playerId: string;
    actor: CreatorActor;
    timedVisitor?: TimedVisitor;
    scheduledActorPresence?: ScheduledActorPresence;
    creator?: CreatorState;
};

type ObservedDetail = {
    text: string;
    source?: Extract<SourceV2, { kind: "scoped_event" }>["value"];
    fromSeed: boolean;
};

export type CreatorKnowledge = {
    persona?: ObservedDetail;
    facts: (ObservedDetail & { id: string })[];
};

const fallbackReasons = [
    "rule_response",
    "witnessed_recall",
    "model_unavailable",
    "generation_failed",
    "wording_rejected",
    "unsupported_turn",
    "busy",
    "stale",
    "unavailable",
] as const;
export type CreatorVoiceFallbackReason = (typeof fallbackReasons)[number];
export type CreatorTurnVoice =
    | {
          provenance: "local_model";
          text: string;
          model_profile: string;
          presentation?: "reaction" | "decision_recall";
          suggested_lead?: string;
          witnessed_event?: number;
      }
    | {
          provenance: "authored_fallback";
          reason: CreatorVoiceFallbackReason;
          witnessed_event?: number;
          text?: string;
      };
const profileId = /^[A-Za-z0-9._-]{1,64}$/;

function validVoiceText(text: unknown): text is string {
    return (
        typeof text === "string" &&
        Boolean(text.trim()) &&
        !/[\p{Cc}\u2028\u2029]/u.test(text) &&
        [...text].length <= 300 &&
        new TextEncoder().encode(text).length <= 600
    );
}

function creatorTurnVoice(value: unknown): CreatorTurnVoice | undefined {
    const reply = value as Partial<CreatorTurnVoice> | null;
    const event = reply?.witnessed_event;
    if (event !== undefined && (!Number.isSafeInteger(event) || event < 1)) return undefined;
    const memory = event === undefined ? {} : { witnessed_event: event };
    if (reply?.provenance === "authored_fallback") {
        const reason = fallbackReasons.find(
            (reason) => reason === reply.reason,
        );
        return (
            reason && {
                provenance: "authored_fallback",
                ...memory,
                reason,
                ...(validVoiceText(reply.text) && { text: reply.text }),
            }
        );
    }
    if (
        reply?.provenance !== "local_model" ||
        !validVoiceText(reply.text) ||
        typeof reply.model_profile !== "string" ||
        !profileId.test(reply.model_profile) ||
        (reply.suggested_lead !== undefined && !validVoiceText(reply.suggested_lead)) ||
        (reply.presentation !== undefined && reply.presentation !== "reaction" && reply.presentation !== "decision_recall")
    )
        return undefined;
    return {
        provenance: "local_model",
        ...memory,
        text: reply.text,
        model_profile: reply.model_profile,
        ...(reply.presentation && { presentation: reply.presentation }),
        ...(reply.suggested_lead && { suggested_lead: reply.suggested_lead }),
    };
}

type Dialogue = Extract<Request["intent"], { kind: "dialogue" }>["value"];
export type CreatorInputOrigin = NonNullable<Dialogue["interpretation"]>;
export type CreatorCandidate = { label: string; text: string };
type CreatorClarification = {
    kind: "clarification";
    candidates: CreatorCandidate[];
    modelProfile?: string;
};
const interpretationFallbackReasons = [
    ...fallbackReasons,
    "grounded",
    "uncertain",
] as const;
export type CreatorInterpretation =
    | { kind: "checked"; candidate: CreatorCandidate }
    | { kind: "local_model"; candidate: CreatorCandidate; modelProfile: string }
    | CreatorClarification
    | {
          kind: "authored_fallback";
          reason: (typeof interpretationFallbackReasons)[number];
      };

export type CreatorDraftClarification = CreatorClarification & {
    original: string;
    revision: number;
};

export type ConfirmedCreatorInterpretation = {
    original: string;
    accepted: string;
    label?: string;
    model_profile?: string;
};

const encoder = new TextEncoder();
const validInput = (value: unknown): value is string =>
    typeof value === "string" &&
    Boolean(value.trim()) &&
    encoder.encode(value).length <= 2048;
const validLabel = (value: unknown): value is string =>
    typeof value === "string" &&
    Boolean(value.trim()) &&
    [...value].length <= 160 &&
    !/[\p{Cc}\u2028\u2029]/u.test(value);

function candidateOf(value: unknown, original: string): CreatorCandidate | undefined {
    const candidate = value as Partial<CreatorCandidate> | null;
    const quoted = candidate?.label === "Send the cue first" && validInput(candidate.text) &&
        original.trimStart().startsWith(candidate.text) ? candidate.text : original;
    if (
        !validLabel(candidate?.label) ||
        !validInput(candidate?.text) ||
        // Native actions may carry the player's complete multiline quotation.
        // Only that verbatim text may supply ordinary composer line breaks.
        /[\p{Cc}\u2028\u2029]/u.test(candidate.text.replace(quoted, () => quoted.replace(/\r?\n/g, " ")))
    )
        return undefined;
    return { label: candidate.label, text: candidate.text.trim() };
}

function candidateList(value: unknown, original: string): CreatorCandidate[] | undefined {
    if (!Array.isArray(value) || value.length > 4) return undefined;
    const candidates = value.map((candidate) => candidateOf(candidate, original));
    if (!candidates.every((candidate) => candidate !== undefined))
        return undefined;
    return [
        ...new Map(
            candidates.map((candidate) => [candidate.text, candidate]),
        ).values(),
    ];
}

export function parseConfirmedCreatorInterpretation(
    value?: string | null,
): ConfirmedCreatorInterpretation | undefined {
    if (!value) return undefined;
    try {
        const { original, accepted, label, model_profile } = JSON.parse(
            value,
        ) as Partial<ConfirmedCreatorInterpretation>;
        if (
            validInput(original) &&
            validInput(accepted) &&
            (label === undefined || validLabel(label)) &&
            (model_profile === undefined ||
                (typeof model_profile === "string" &&
                    profileId.test(model_profile)))
        )
            return { original, accepted, label, model_profile };
    } catch {
        // Presentation metadata is optional on previously saved receipts.
    }
    return undefined;
}

export function parseCreatorDraftClarification(
    value: string | undefined,
    original: string,
    revision: number,
): CreatorDraftClarification | undefined {
    if (!value) return undefined;
    try {
        const saved = JSON.parse(value) as Partial<CreatorDraftClarification>;
        const candidates = candidateList(saved.candidates, original);
        if (
            saved.kind === "clarification" &&
            saved.original === original &&
            saved.revision === revision &&
            candidates &&
            (saved.modelProfile === undefined ||
                (typeof saved.modelProfile === "string" &&
                    profileId.test(saved.modelProfile)))
        )
            return {
                kind: "clarification",
                candidates,
                modelProfile: saved.modelProfile,
                original,
                revision,
            };
    } catch {
        // A damaged prompt can be regenerated without losing the player's draft.
    }
    return undefined;
}

export async function readCreatorInterpretation(
    actor: CreatorActor,
    session: CreatorSession,
    draft: string,
    listeners: string[] = [],
): Promise<CreatorInterpretation> {
    const reply = (await window.__TAURI__.core.invoke(
        "creator_turn_interpret",
        {
            session: session.session,
            scope: session.scope,
            revision: session.revision,
            speaker: actor.id,
            draft,
            listeners,
        },
    )) as {
        provenance?: unknown;
        candidate?: unknown;
        candidates?: unknown;
        model_profile?: unknown;
        reason?: unknown;
    } | null;
    const profile = reply?.model_profile;
    const modelProfile =
        typeof profile === "string" && profileId.test(profile)
            ? profile
            : undefined;
    if (reply?.provenance === "checked" && profile === undefined) {
        const candidate = candidateOf(reply.candidate, draft);
        if (candidate) return { kind: "checked", candidate };
    }
    if (reply?.provenance === "local_model") {
        const candidate = candidateOf(reply.candidate, draft);
        if (candidate && modelProfile)
            return { kind: "local_model", candidate, modelProfile };
    }
    if (reply?.provenance === "clarification") {
        const candidates = candidateList(reply.candidates, draft);
        if (candidates && (profile === undefined || modelProfile))
            return { kind: "clarification", candidates, modelProfile };
    }
    if (reply?.provenance === "authored_fallback") {
        const reason = interpretationFallbackReasons.find(
            (reason) => reason === reply.reason,
        );
        if (reason) return { kind: "authored_fallback", reason };
    }
    throw Error("InterpretationUnavailable");
}

function creatorTurnPreferenceKey(
    kind: string,
    scope: Scope,
    playerId: string,
    exchange: CreatorExchange,
) {
    return (
        responsePrefix +
        JSON.stringify([
            kind,
            (exchange.originalScope ?? scope).story,
            (exchange.originalScope ?? scope).branch,
            playerId,
            exchange.id,
            exchange.before,
            exchange.after,
        ])
    );
}

export function creatorTurnVoiceKey(
    scope: Scope,
    playerId: string,
    exchange: CreatorExchange,
) {
    return creatorTurnPreferenceKey(
        "authored-model-v2",
        scope,
        playerId,
        exchange,
    );
}

export function creatorTurnInterpretationKey(
    scope: Scope,
    playerId: string,
    exchange: CreatorExchange,
) {
    return creatorTurnPreferenceKey(
        "authored-interpretation-v1",
        scope,
        playerId,
        exchange,
    );
}

// Old confirmations can live only in this player's scoped preferences.
// Use the same accepted-input check as the transcript, including on forks.
export function historyWords(scope: Scope, playerId: string, exchange: CreatorExchange, unavailable?: string) {
    if (!exchange.interpretation?.original) {
        const confirmed = parseConfirmedCreatorInterpretation(
            getPlayerPreferenceEdit(creatorTurnInterpretationKey(scope, playerId, exchange)).value,
        );
        if (confirmed?.accepted === exchange.input) return confirmed.original;
    }
    return playerWords(exchange, unavailable);
}

export function parseSavedCreatorTurnVoice(value: string | null) {
    try {
        return creatorTurnVoice(value && JSON.parse(value));
    } catch {
        return undefined;
    }
}

export function voicesDecision(voice: CreatorTurnVoice | undefined, turn: CreatorExchange) {
    return voice?.provenance === "local_model" && voice.presentation === "decision_recall"
        && voice.witnessed_event !== undefined && voice.witnessed_event <= turn.before;
}

export function localReplyFailed(voice: CreatorTurnVoice): boolean {
    return voice.provenance === "authored_fallback" &&
        ["generation_failed", "wording_rejected", "model_unavailable", "busy", "unavailable", "stale"].includes(voice.reason);
}

export async function readCreatorTurnVoice(
    session: CreatorSession,
    turn: string,
    direction?: "balanced" | "action" | "dialogue" | "consequences",
): Promise<CreatorTurnVoice> {
    try {
        const reply = await window.__TAURI__.core.invoke("creator_turn_voice", {
            session: session.session,
            scope: session.scope,
            revision: session.revision,
            turn,
            ...(direction && { direction }),
            brief:
                getPlayerPreferenceEdit(replyLengthKey(session.scope)).value ===
                "brief",
        });
        return (
            creatorTurnVoice(reply) ?? {
                provenance: "authored_fallback",
                reason: "generation_failed",
            }
        );
    } catch {
        return { provenance: "authored_fallback", reason: "unavailable" };
    }
}

export async function resumeCreator(
    title: CreatorTitle,
    branch = title.scope.branch,
): Promise<CreatorSession> {
    const scope = { story: title.scope.story, branch };
    const session = (await creatorHost.call({
        op: "resume",
        scope,
    })) as CreatorSession;
    if (
        typeof session?.session !== "string" ||
        !session.scope ||
        !sameScope(session.scope, scope) ||
        !Number.isSafeInteger(session.revision) ||
        session.revision < 0
    )
        throw new Error("The saved title could not be verified.");
    return session;
}

export async function closeCreator(session: CreatorSession) {
    await creatorHost.call({
        op: "close",
        session: session.session,
        scope: session.scope,
    });
}

type PresentationTurn = {
    turn: string;
    original_scope?: Scope;
    event_ids: number[];
    can_fork_after?: false;
    intent: Request["intent"];
    narration: string;
    witnessed_answer?: string;
    timed_arrival?: { id: string; source: number };
    arrival_voice?: { id: string; text: string };
    earlier_arrival_voices?: { id: string; text: string }[];
    creator?: unknown;
};

export async function readCreatorHistory(
    title: CreatorTitle,
    session: CreatorSession,
): Promise<CreatorHistory> {
    const raw = (await creatorHost.call({
        op: "play_presentation_v2",
        session: session.session,
        scope: session.scope,
        expected_revision: session.revision,
    })) as {
        version: number;
        scope: Scope;
        revision: number;
        player: {
            observer: string;
            self_state: { name: string; location?: string };
            timed_visitor?: TimedVisitor;
            scheduled_actor_presence?: ScheduledActorPresence;
            latest_role_source?: unknown;
            creator?: unknown;
        };
        window: { start: number; end: number; total: number };
        turns: PresentationTurn[];
        cited_turns?: PresentationTurn[];
    };
    if (
        raw?.version !== 2 ||
        !raw.scope ||
        raw.scope.story !== title.scope.story ||
        !sameScope(raw.scope, session.scope) ||
        raw.revision !== session.revision ||
        typeof raw.player?.observer !== "string" ||
        typeof raw.player?.self_state?.name !== "string" ||
        !Array.isArray(raw.turns) ||
        (raw.cited_turns !== undefined && (!Array.isArray(raw.cited_turns) || raw.cited_turns.length > 8)) ||
        !Number.isSafeInteger(raw.window?.start) ||
        raw.window.start < 0 ||
        raw.window.end - raw.window.start !== raw.turns.length ||
        raw.window.total !== raw.window.end
    )
        throw new Error("The accepted conversation could not be read.");
    const creator = parseCreatorState(raw.player.creator);
    const homes = creatorCast(title);
    const reportedVisitor = raw.player.timed_visitor;
    const timedVisitor = reportedVisitor &&
        Number.isSafeInteger(reportedVisitor.source) &&
        reportedVisitor.source > 0 && reportedVisitor.source <= session.revision &&
        homes.some(person => person.id === reportedVisitor.id) &&
        homes.some(person => person.placeId === reportedVisitor.place)
        ? reportedVisitor : undefined;
    const reportedPresence = raw.player.scheduled_actor_presence;
    const scheduledActorPresence = reportedPresence &&
        typeof reportedPresence.present === "boolean" &&
        homes.some(person => person.id === reportedPresence.id)
        ? reportedPresence : undefined;
    const cast = creatorCast(title, creator?.direction, timedVisitor);
    const here = (person: CreatorActor) => creatorActorHere(
        person, raw.player.self_state.location, scheduledActorPresence,
    );
    let actor = cast.length === 1 && !scheduledActorPresence ? cast[0] : cast.find(here);
    if (!actor) {
        // A companion may be working away from home. Keep the player's
        // actual location available for navigation and their private draft.
        const place = homes.find(home => home.placeId === raw.player.self_state.location);
        if (!place) throw new Error("The accepted story location could not be read.");
        actor = { id: raw.player.observer, name: raw.player.self_state.name,
            place: place.place, placeId: place.placeId, opening: "" };
    }
    if (
        creator &&
        ((creator.ending?.source ?? 0) > session.revision ||
            creator.notes.some((note) => note.source > session.revision) ||
            creator.stats.some(
                (stat) => (stat.source ?? 0) > session.revision,
            ) ||
            creator.practice?.some(
                (entry) =>
                    entry.source > session.revision ||
                    entry.activities.some(
                        ({ source }) => source > session.revision,
                    ),
            ) ||
            (creator.goal?.source ?? 0) > session.revision ||
            [
                creator.agreements,
                creator.custody,
                creator.scenes,
                creator.work,
            ].some((list) =>
                list?.some((entry) => entry.source > session.revision),
            ))
    )
        throw new Error("The accepted play rules state could not be read.");
    const met = new Set([title.speaker]);
    const parseTurn = (turn: PresentationTurn): CreatorExchange[] => {
        const intent = turn.intent;
        const spoken =
            (intent?.kind === "dialogue" ||
                intent?.kind === "group_dialogue") &&
            Array.isArray(intent.value?.audience) &&
            intent.value.audience.length >= 1;
        const movement =
            intent?.kind === "actions" &&
            Array.isArray(intent.value) &&
            intent.value.length === 1 &&
            (intent.value[0]?.op === "move" || intent.value[0]?.op === "move_alone") &&
            intent.value[0];
        const listener = spoken
            ? cast.find(
                  ({ id }) =>
                      id ===
                      (intent.kind === "group_dialogue"
                          ? intent.value.speaker
                          : intent.value.audience[0]),
              )
            : undefined;
        const arrival = movement
            ? homes.find(({ placeId }) => placeId === movement.to)
            : undefined;
        const participant = listener ?? arrival;
        if (!participant) return [];
        const firstMeeting = !met.has(participant.id);
        met.add(participant.id);
        const input = arrival
            ? `Travel to ${arrival.place}`
            : spoken
              ? intent.value.text
              : undefined;
        if (
            typeof turn.turn !== "string" ||
            typeof input !== "string" ||
            typeof turn.narration !== "string" ||
            !Array.isArray(turn.event_ids) ||
            !turn.event_ids.length ||
            turn.event_ids.some(
                (event, index, events) =>
                    !Number.isSafeInteger(event) ||
                    event < 1 ||
                    event > session.revision ||
                    (index > 0 && event !== events[index - 1] + 1),
            )
        )
            throw new Error("An accepted exchange could not be read.");
        const arrivalSpeaker = arrival && cast.find(
            (person) => person.id === turn.arrival_voice?.id,
        );
        const timed = turn.timed_arrival;
        const visitor = cast.find(person => person.id === timed?.id);
        const effects = parseCreatorEffects(turn.creator);
        if (
            effects &&
            (!turn.event_ids.includes(effects.source) ||
                [effects.gameplay, effects.scenes].some((list) =>
                    list?.some(
                        (entry) => !turn.event_ids.includes(entry.source),
                    ),
                ))
        )
            throw new Error(
                "The accepted play rules effects could not be read.",
            );
        return [
            {
                id: turn.turn,
                input,
                response: arrival
                    ? `You arrive at ${arrival.place}.`
                    : turn.narration,
                // Manual dialogue accepts both the player's statement and the
                // listener's spoken reply. Older one-event receipts display narration.
                reply:
                    !!listener && (turn.event_ids.length === (effects ? 3 : 2) ||
                        effects?.gameplay?.some(g => g.title === "Time passed" || g.division?.step === "choose") === true),
                before: turn.event_ids[0] - 1,
                after: turn.event_ids[turn.event_ids.length - 1],
                eventIds: turn.event_ids,
                actor: participant,
                listenerIds: spoken ? intent.value.audience : undefined,
                timedArrival: timed && visitor && turn.event_ids.includes(timed.source)
                    ? { actor: visitor, source: timed.source }
                    : undefined,
                witnessedAnswer:
                    typeof turn.witnessed_answer === "string"
                        ? turn.witnessed_answer
                        : undefined,
                witnesses: spoken
                    ? cast
                          .filter(
                              (person) =>
                                  person.id !== participant.id &&
                                  intent.value.audience.includes(person.id),
                          )
                          .map((person) => person.name)
                    : undefined,
                arrival: arrival ? true : undefined,
                canForkAfter: turn.can_fork_after,
                earlierArrivalVoices: arrival && Array.isArray(turn.earlier_arrival_voices)
                    ? turn.earlier_arrival_voices.flatMap(voice => {
                        const actor = cast.find(person => person.id === voice?.id);
                        return actor && typeof voice.text === "string" ? [{actor, text: voice.text}] : [];
                    }) : undefined,
                arrivalVoice: arrivalSpeaker && typeof turn.arrival_voice?.text === "string"
                    ? { actor: arrivalSpeaker, text: turn.arrival_voice.text }
                    : undefined,
                firstMeeting,
                originalScope:
                    turn.original_scope?.story === session.scope.story &&
                    typeof turn.original_scope.branch === "string"
                        ? turn.original_scope
                        : undefined,
                creator: effects,
                interpretation: spoken
                    ? (intent.value.interpretation ?? undefined)
                    : undefined,
            },
        ];
    };
    const exchanges = raw.turns.flatMap(parseTurn);
    // Actor cards reflect current whereabouts. Replay travel in order for
    // the timeline. In a truncated window the room before the first move
    // is unknown, unless there is no move and we are still there.
    let room = !raw.window.start
        ? title.place
        : exchanges.some(turn => turn.arrival)
          ? undefined
          : homes.find(home => home.placeId === raw.player.self_state.location)?.place;
    for (const turn of exchanges) {
        if (turn.arrival) room = turn.actor.place;
        turn.exchangePlace = room;
    }
    const citedExchanges = (raw.cited_turns ?? []).flatMap(parseTurn)
        .map(turn => ({ ...turn, firstMeeting: false }));
    const roleSource = raw.player.latest_role_source;
    let latestRole: CreatorHistory["latestRole"];
    if (typeof roleSource === "number" && Number.isSafeInteger(roleSource) &&
        roleSource > 0 && roleSource <= session.revision) {
        latestRole = { source: roleSource };
        const containingTurns = [...exchanges, ...citedExchanges].filter(turn => turn.eventIds.includes(roleSource));
        if (containingTurns.length === 1) {
            const exchange = containingTurns[0];
            if (exchange.canForkAfter === undefined && !exchange.arrival && exchange.originalScope) {
                const effect = exchange.creator?.gameplay?.slice().reverse().find(entry =>
                    entry.source === roleSource && entry.division?.source === roleSource &&
                    entry.division.step !== "checkpoint" && !entry.division.relay);
                if (effect?.division) latestRole.record = { exchange, effect, division: effect.division };
            }
        }
    }
    if (creator?.ending) {
        void rememberCreatorEnding(title, creator.ending).catch(() => {});
    }
    // The counter is a local card hint. Render the accepted native history
    // independently of its save.
    if (sameScope(title.scope, session.scope)) {
        void recordCreatorRevision(title, session.revision).catch(() => {});
    }
    const latest = exchanges.at(-1);
    rememberSessionPreview(session.scope, {
        revision: session.revision,
        place: actor.place,
        exchange: latest ? playerWords(latest) : undefined,
    });
    return {
        exchanges,
        citedExchanges,
        latestRole,
        earlier: raw.window.start,
        participants: homes.map(({ id, name, place }) => ({ id, name, home: place })),
        playerName: raw.player.self_state.name,
        playerId: raw.player.observer,
        actor: cast.find(p => p.id === latest?.actor.id && here(p)) ?? actor,
        timedVisitor,
        scheduledActorPresence,
        creator,
    };
}

/** The existing bounded Query2 history view applies player and branch visibility
 * before filtering its serialized rows. Select recorded messages only; the
 * fixed presentation window and its voice reconstruction remain independent. */
export async function readCreatorRecordPage(
    session: CreatorSession,
    playerId: string,
    cursor: string | null,
) {
    const query: InspectionQueryV2 = {
        version: 2,
        scope: session.scope,
        expected_head: session.revision,
        at_revision: null,
        observer: { kind: "player" },
        view: "history",
        cursor,
        limit: 12,
        search: '"kind":"scoped_message"',
    };
    const page = checkedPageV2(
        await creatorHost.call({
            op: "inspection_query",
            session: session.session,
            query,
        }),
        query,
        playerId,
    );
    const rows = page.rows.filter(row => row.kind === "scoped_message");
    if (rows.length !== page.rows.length)
        throw new Error("Unexpected story record row.");
    return { rows, total: page.total, next: page.next_cursor };
}

export async function readCreatorKnowledge(
    actor: CreatorActor,
    session: CreatorSession,
    playerId: string,
): Promise<CreatorKnowledge> {
    const query: InspectionQueryV2 = {
        version: 2,
        scope: session.scope,
        expected_head: session.revision,
        at_revision: null,
        observer: { kind: "player" },
        view: "knowledge",
        cursor: null,
        limit: 16,
        search: "known_as_observed",
    };
    const match = /^a-([0-9a-f]{20})-(\d+)$/.exec(actor.id);
    const characterFact =
        match && `f-${match[1]}-character-${Number(match[2]) - 1}`;
    const worldFact = match && `f-${match[1]}-world-`;
    const characterPrefix = `Character ${actor.name}: `;
    const facts: CreatorKnowledge["facts"] = [];
    let persona: CreatorKnowledge["persona"];
    let received = 0;
    let total: number | undefined;
    do {
        const page = checkedPageV2(
            await creatorHost.call({
                op: "inspection_query",
                session: session.session,
                query,
            }),
            query,
            playerId,
        );
        total ??= page.total;
        received += page.rows.length;
        const next = page.next_cursor;
        if (
            page.total !== total ||
            received > total ||
            (next === null
                ? received !== total
                : Number(next.split(":")[1]) !== received)
        ) {
            throw new Error("Incomplete story information.");
        }
        for (const row of page.rows) {
            if (
                row.kind !== "knowledge" ||
                row.origin !== "known_as_observed" ||
                row.subject !== playerId
            )
                continue;
            const source = row.sources.find(
                (entry) => entry.kind === "scoped_event",
            )?.value;
            const fromSeed = !source && row.sources.some((entry) => entry.kind === "seed");
            if (row.id === characterFact)
                persona = {
                    text: row.text.startsWith(characterPrefix)
                        ? row.text.slice(characterPrefix.length)
                        : row.text,
                    source,
                    fromSeed,
                };
            else if (worldFact && row.id.startsWith(worldFact))
                facts.push({ id: row.id, text: row.text, source, fromSeed });
        }
        query.cursor = next;
    } while (query.cursor !== null);
    return { persona, facts };
}

export function creatorRequest(
    actor: CreatorActor,
    session: CreatorSession,
    text: string,
    interpretation?: CreatorInputOrigin,
    listeners: string[] = [],
): Request {
    return {
        version: 1,
        scope: session.scope,
        turn: `creator-${crypto.randomUUID()}`,
        expected_revision: session.revision,
        intent: listeners.length
            ? {
                  kind: "group_dialogue",
                  value: {
                      text,
                      speaker: actor.id,
                      audience: [actor.id, ...listeners],
                      interpretation,
                  },
              }
            : {
                  kind: "dialogue",
                  value: { text, audience: [actor.id], interpretation },
              },
    };
}

export function creatorTravelRequest(
    session: CreatorSession,
    place: string,
    alone = false,
): Request {
    return {
        version: 1,
        scope: session.scope,
        turn: `creator-${crypto.randomUUID()}`,
        expected_revision: session.revision,
        intent: { kind: "actions", value: [{ op: alone ? "move_alone" : "move", to: place }] },
    };
}

export async function acceptCreatorExchange(
    session: CreatorSession,
    request: Request,
    recover: boolean,
) {
    const selected = {
        session: session.session,
        scope: session.scope,
        turn: request.turn,
    };
    function statusOf(value: unknown) {
        const status = value as TurnStatus;
        if (
            typeof status?.phase !== "string" ||
            status.turn !== request.turn ||
            !status.scope ||
            !sameScope(status.scope, session.scope)
        )
            throw new Error("Wire");
        return status;
    }
    const submit = () =>
        creatorHost.call({
            op: "submit",
            session: selected.session,
            request,
            mode: "accepted",
        });
    const first = recover
        ? await creatorHost
              .call({ op: "turn_status", ...selected })
              .catch((error) => {
                  if (error instanceof Error &&
                      (error.message === "UnknownTurn" || error.message === "NotFound"))
                      return submit();
                  throw error;
              })
        : await submit();
    let status = statusOf(first);
    if (status.phase === "queued")
        status = statusOf(
            await creatorHost.call({
                op: "prepare",
                ...selected,
            }),
        );
    if (status.phase === "ready")
        status = statusOf(
            await creatorHost.call({
                op: "commit",
                ...selected,
            }),
        );
    if (status.phase === "running") throw new Error("Busy");
    if (status.phase !== "committed")
        throw new Error(status.error ?? "ExchangeNotAccepted");
}

export function creatorPlayError(error: unknown) {
    const message = error instanceof Error ? error.message : "";
    if (message === "InterpretationUnavailable")
        return "Couldn’t check this turn. Your draft is ready to send again.";
    if (message === "InterpretationBusy")
        return "The local model is busy. Send again in a moment.";
    if (message === "Stale")
        return "This conversation changed. The latest accepted exchanges have been reopened.";
    if (message === "SessionLimit")
        return "Close another open title before resuming this conversation.";
    if (message === "NotFound")
        return "This title could not be opened in the local library.";
    return "The conversation could not be updated. Try again to recover the exchange.";
}
