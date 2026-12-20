import { useState } from "react";
import {
    historyWords,
    creatorTurnVoiceKey,
    parseSavedCreatorTurnVoice,
    voicesDecision,
} from "./creator-play";
import { getPlayerPreferenceEdit } from "./desktop-preferences";
import type { Scope } from "./model";
import type { CreatorActor, CreatorHistory } from "./creator-play";
import {
    activePartnerCommitment,
    AgreementResponsibility,
    AgreementSources,
    CreatorSource,
    PartnerCommitmentRow,
} from "./AuthoredStoryRecord";

type Props = {
    history: CreatorHistory | null;
    onOpen: (boundary: number) => void;
};

export function ReaderInventory({ history, onOpen }: Props) {
    const custody = history?.creator?.custody ?? [];
    const work = history?.creator?.work ?? [];
    return (
        <>
            <section className="sheet-section">
                <h3>Items and holders</h3>
                {custody.length ? (
                    <ul className="sheet-records">
                        {custody.map((item) => (
                            <li key={item.name + item.source}>
                                <span>
                                    <strong>{item.name}</strong>
                                    <br />
                                    {item.holder} · {item.allocation}
                                </span>
                                <CreatorSource
                                    history={history}
                                    source={item.source}
                                    context={`${item.name} · Held by ${item.holder}`}
                                    onOpen={onOpen}
                                />
                            </li>
                        ))}
                    </ul>
                ) : (
                    <p className="sheet-dim">
                        No items have changed hands yet.
                    </p>
                )}
            </section>
            {Boolean(work.length) && (
                <section className="sheet-section">
                    <h3>Equipment and objects</h3>
                    <ul className="sheet-records">
                        {work.map((item) => (
                            <li key={item.name + item.source}>
                                <span>
                                    <strong>{item.name}</strong>
                                    <br />
                                    {item.condition}
                                </span>
                                <CreatorSource
                                    history={history}
                                    source={item.source}
                                    context={`${item.name} · Condition: ${item.condition}`}
                                    onOpen={onOpen}
                                />
                            </li>
                        ))}
                    </ul>
                </section>
            )}
            {Boolean(history?.creator?.stats?.length) && (
                <section className="sheet-section">
                    <h3>Tracked resources and stats</h3>
                    <ul className="sheet-records">
                        {history?.creator?.stats.map((stat) => (
                            <li key={stat.id}>
                                <span>
                                    <strong>{stat.name}</strong> · {stat.value}{" "}
                                    {stat.unit}
                                </span>
                                <CreatorSource
                                    history={history}
                                    source={stat.source}
                                    context={`Tracked stat: ${stat.name}`}
                                    onOpen={onOpen}
                                />
                            </li>
                        ))}
                    </ul>
                </section>
            )}
        </>
    );
}

const standing = {
    agreed: "Open commitment",
    broken: "Broken commitment",
    proposed: "Proposed agreement",
    declined: "Declined proposal",
    fulfilled: "Kept agreement",
} as const;

function recentContact(history: CreatorHistory | null, actor: CreatorActor) {
    const turns = history?.exchanges ?? [];
    for (let index = turns.length - 1; index >= 0; index--) {
        const turn = turns[index];
        if (turn.arrival) {
            // The destination's default resident need not have spoken.
            if (turn.arrivalVoice?.actor.id === actor.id ||
                turn.earlierArrivalVoices?.some(voice => voice.actor.id === actor.id))
                return { turn, text: actor.name + " spoke on arrival" };
            continue;
        }
        const events = turn.creator?.gameplay;
        // Receiving a helper's question does not imply hearing the private request.
        const question = events?.find(event => event.heard_question_by === actor.id);
        if (question)
            return { turn, source: question.source, text: actor.name + " heard a question from " + turn.actor.name };
        if (turn.creator?.input_kind === "action") {
            const observation = events?.find(event => event.event_witness_ids?.includes(actor.id));
            if (observation)
                return { turn, source: observation.source, text: actor.name + " witnessed the action" };
            continue;
        }
        if (turn.actor.id === actor.id)
            return { turn, text: "You addressed " + actor.name };
        if (turn.listenerIds?.includes(actor.id))
            return { turn, text: actor.name + " was present for your exchange with " + turn.actor.name };
    }
}

export function ReaderRelationships({
    cast,
    history,
    onOpen,
    onEarlier,
}: Props & { cast: CreatorActor[]; onEarlier?: () => void }) {
    const older = history?.earlier ?? 0;
    const commitments = (history?.creator?.agreements ?? []).map((item) => {
        // Older stories can have name-only records. Never assign a promise
        // to two people, or replace an unknown identity with a namesake.
        const matches = cast.filter((actor) => item.partner_id === undefined
            ? actor.name === item.partner : actor.id === item.partner_id);
        return { item, owner: matches.length === 1 ? matches[0] : undefined };
    });
    const agreementRow = ({ item, owner }: (typeof commitments)[number]) => (
        <li key={"agreement-" + item.id}>
            <span>
                <strong>{!owner && `${item.partner} · `}{standing[item.status]}</strong>
                <AgreementResponsibility agreement={item} history={history} />
                <br />
                {item.terms}
            </span>
            <AgreementSources agreement={item} history={history} onOpen={onOpen} />
        </li>
    );
    const unmatched = commitments.filter(({ owner }) => !owner);
    return (
        <>
            {older > 0 && (
                <section className="sheet-section">
                    <p className="sheet-dim">
                        Current commitments and recent exchanges. The story record includes{" "}
                        {older === 1 ? "one earlier turn" : `${older} earlier turns`}.
                    </p>
                    {onEarlier && (
                        <button type="button" onClick={onEarlier}>
                            See earlier turns in Timeline
                        </button>
                    )}
                </section>
            )}
            {cast.map((actor) => {
                const partner = activePartnerCommitment(history, actor.id);
                const agreements = commitments.filter(({ owner }) => owner === actor);
                const namesakes = cast.filter((person) => person.name === actor.name);
                // Custody provides a display name only. Inventory still lists
                // the item and its source when that name is ambiguous.
                const custody = namesakes.length === 1 && actor.name !== history?.playerName
                    ? (history?.creator?.custody ?? []).filter((item) => item.holder === actor.name)
                    : [];
                const last = recentContact(history, actor);
                // A player's promise can be broken out of the other party's
                // earshot. This sheet explains the player's record. The
                // affected party is not necessarily a witness to that turn.
                const decisions = (history?.exchanges ?? [])
                    .flatMap((turn) =>
                        (turn.creator?.gameplay ?? [])
                            .filter((effect) => effect.trust?.observer === actor.id)
                            .map((item) => ({
                                item,
                                turn,
                                present: item.testimony
                                    ? item.testimony.observer === actor.id || item.testimony.listeners.includes(actor.id)
                                    : item.event_witness_ids
                                        ? item.event_witness_ids.includes(actor.id)
                                        : turn.creator?.input_kind === "action"
                                            ? undefined
                                            : turn.actor.id === actor.id || !!turn.listenerIds?.includes(actor.id),
                            })),
                    )
                    .reverse();
                const practice = (history?.creator?.practice ?? []).filter(
                    (skill) => skill.teacher_id === actor.id,
                );
                return (
                    <section className="sheet-section" key={actor.id}>
                        <h3>
                            {actor.name}
                            {namesakes.length > 1 && ` · ${actor.place}`}
                            {namesakes.some(other => other !== actor && other.place === actor.place) &&
                                ` (${namesakes.indexOf(actor) + 1})`}
                        </h3>
                        {last && (
                            <p>
                                {last.text}.{" "}
                                <CreatorSource
                                    history={history}
                                    source={last.source ?? last.turn.after}
                                    originalScope={last.turn.originalScope}
                                    context={last.text}
                                    onOpen={onOpen}
                                />
                            </p>
                        )}
                        {partner ||
                        agreements.length +
                        custody.length +
                        practice.length +
                        decisions.length ? (
                            <ul className="sheet-records">
                                {partner && (
                                    <PartnerCommitmentRow
                                        actorName={actor.name}
                                        partner={partner}
                                        history={history}
                                        onOpen={onOpen}
                                    />
                                )}
                                {decisions.map(({ item, turn, present }, i) => (
                                    <li key={`trust-${item.source}-${i}`}>
                                        <span>
                                            <strong>{item.title}</strong>
                                            <br />
                                            {item.trust?.kind === "confidence_given" && item.trust.subject
                                                ? "You agreed to keep " + item.trust.subject + " private."
                                                : item.detail}
                                            {present !== true && (
                                                <small className="sheet-dim">
                                                    <br />
                                                    {present === false
                                                        ? actor.name + " was not among the recorded participants for this change."
                                                        : "The record does not establish whether " + actor.name + " witnessed this change."}
                                                </small>
                                            )}
                                        </span>
                                        <CreatorSource
                                            history={history}
                                            source={item.source}
                                            originalScope={turn.originalScope}
                                            context={actor.name + " · " + item.title}
                                            onOpen={onOpen}
                                        />
                                        {item.trust?.basis !== undefined && item.trust.basis !== item.source && (
                                            <span>
                                                Earlier exchange{" "}
                                                <CreatorSource
                                                    history={history}
                                                    source={item.trust.basis}
                                                    context={actor.name + " · Before " + item.title}
                                                    onOpen={onOpen}
                                                />
                                            </span>
                                        )}
                                    </li>
                                ))}
                                {agreements.map(agreementRow)}
                                {custody.map((item) => (
                                    <li key={"held-" + item.name}>
                                        <span>
                                            <strong>Current custody</strong>
                                            <br />
                                            {item.name} · {item.allocation}
                                        </span>
                                        <CreatorSource
                                            history={history}
                                            source={item.source}
                                            context={`Current custody · ${item.name} · ${actor.name}`}
                                            onOpen={onOpen}
                                        />
                                    </li>
                                ))}
                                {practice.map((skill) => (
                                    <li key={"practice-" + skill.source}>
                                        <span>
                                            <strong>Practiced together</strong>
                                            <br />
                                            {skill.name}
                                        </span>
                                        <CreatorSource
                                            history={history}
                                            source={skill.source}
                                            context={`Practiced with ${actor.name} · ${skill.name}`}
                                            onOpen={onOpen}
                                        />
                                    </li>
                                ))}
                            </ul>
                        ) : last ? null : (
                            <p className="sheet-dim">
                                {older ? "No current commitments or recent exchanges shown." : "No shared commitments or exchanges recorded yet."}
                            </p>
                        )}
                    </section>
                );
            })}
            {unmatched.length > 0 && (
                <section className="sheet-section">
                    <h3>Unmatched agreements</h3>
                    <p className="sheet-dim">The record does not identify a unique partner in this cast.</p>
                    <ul className="sheet-records">
                        {unmatched.map(agreementRow)}
                    </ul>
                </section>
            )}
        </>
    );
}

export function ReaderTimeline({
    history,
    onOpen,
    scope,
}: Props & { scope: Scope }) {
    const [query, setQuery] = useState("");
    const [listener, setListener] = useState("");
    const [addressed, setAddressed] = useState("");
    const terms = query.trim().toLowerCase().split(/\s+/).filter(Boolean);
    const participants = history?.participants ?? [];
    const personLabels = new Map(participants.map((person) => {
        const namesakes = participants.filter(other => other.name === person.name);
        if (namesakes.length === 1) return [person.id, person.name] as const;
        const sameHome = namesakes.filter(other => other.home === person.home);
        const home = person.home ? ` · ${person.home}` : "";
        const suffix = sameHome.length > 1 ? ` (${sameHome.indexOf(person) + 1})` : "";
        return [person.id, person.name + home + suffix] as const;
    }));
    const actorLabel = (actor: CreatorActor) => personLabels.get(actor.id) ?? actor.name;
    const player = history?.playerId ?? "";
    const entries = (history?.exchanges ?? [])
        .slice()
        .reverse()
        .filter(turn => !listener || turn.listenerIds?.includes(listener))
        .filter(turn => !addressed || (turn.listenerIds && turn.actor.id === addressed))
        .map((turn) => {
            // Travel records point to the destination's default resident.
            // Only the voices shown at arrival identify who actually spoke.
            if (turn.arrival) {
                const lines = (turn.earlierArrivalVoices ?? []).map(
                    ({ actor, text }) => ({ label: actorLabel(actor), text }),
                );
                if (turn.arrivalVoice) {
                    const { actor, text } = turn.arrivalVoice;
                    lines.push({ label: actorLabel(actor), text });
                } else if (turn.firstMeeting && turn.actor.opening) {
                    lines.push({
                        label: actorLabel(turn.actor) + " · Opening",
                        text: turn.actor.opening,
                    });
                }
                return { turn, words: "Arrived at " + turn.actor.place, lines, witnesses: undefined };
            }
            const words = historyWords(scope, player, turn);
            // Search the original reply. Regeneration does not create a witnessed
            // turn. Prefer the accepted line and never substitute a sibling's.
            const voice = (terms.length || listener || addressed) && turn.reply
                ? parseSavedCreatorTurnVoice(
                      getPlayerPreferenceEdit(
                          creatorTurnVoiceKey(scope, player, turn),
                      ).value,
                  )
                : undefined;
            const reply = voicesDecision(voice, turn) ? voice?.text : turn.witnessedAnswer ?? voice?.text;
            const lines = reply ? [{ label: "Saved reply", text: reply }] : [];
            const witnesses = turn.listenerIds && participants.length
                ? participants.filter(person => person.id !== turn.actor.id && turn.listenerIds?.includes(person.id))
                    .map(person => personLabels.get(person.id) ?? person.name)
                : turn.witnesses;
            return { turn, words, lines, witnesses };
        })
        .map((entry) => {
            // Match the player's receipt. A practical check displays its
            // operation and limit in place of the underlying detail string.
            const effects = entry.turn.creator?.gameplay?.map(
                ({ title, detail, practical, source }) => ({
                    title,
                    source,
                    detail: practical
                        ? [practical.tool, practical.operation, practical.target, practical.limit].join(" · ")
                        : detail,
                }),
            );
            return { ...entry, effects };
        })
        .filter(({ turn, words, lines, effects, witnesses }) => {
            if (!terms.length) return true;
            const text = [
                turn.arrival ? turn.input : actorLabel(turn.actor),
                turn.exchangePlace,
                words,
                turn.interpretation?.label,
                ...(witnesses ?? []),
                ...lines.map(({ label, text }) => turn.arrival ? label + " " + text : text),
                turn.response,
                ...(effects ?? []).map(
                    (effect) => effect.title + " " + effect.detail,
                ),
            ]
                .join(" ")
                .toLowerCase();
            return terms.every((term) =>
                /^#\d+$/.test(term)
                    ? turn.eventIds.includes(Number(term.slice(1)))
                    : text.includes(term),
            );
        });
    return (
        <section className="sheet-section">
            <label className="timeline-find">
                Find an exchange
                <input
                    type="search"
                    value={query}
                    placeholder="Words, name, place or #event"
                    onChange={(event) => setQuery(event.currentTarget.value)}
                />
            </label>
            {(history?.participants?.length ?? 0) > 1 && (
                <div className="timeline-people">
                    {[
                        { label: "Addressed to", value: addressed, set: setAddressed },
                        { label: "Heard by", value: listener, set: setListener },
                    ].map(({ label, value, set }) => (
                        <label key={label} className="timeline-find">
                            {label}
                            <select
                                aria-label={label}
                                value={value}
                                onChange={event => set(event.currentTarget.value)}
                            >
                                <option value="">Anyone</option>
                                {history?.participants?.map(person => (
                                    <option key={person.id} value={person.id}>
                                        {personLabels.get(person.id)}
                                    </option>
                                ))}
                            </select>
                        </label>
                    ))}
                </div>
            )}
            {Boolean(history?.earlier) && (
                <p className="sheet-dim">
                    Showing the most recent exchanges. {history?.earlier}{" "}
                    earlier turns are in the saved adventure.
                </p>
            )}
            {entries.length ? (
                <ol className="sheet-records reader-timeline-list">
                    {entries.map(({ turn, words, lines, effects, witnesses }) => (
                        <li key={turn.id}>
                            <button
                                className="timeline-exchange"
                                aria-describedby={lines.length
                                    ? lines.map((_, i) => `recorded-${turn.id}-${i}`).join(" ")
                                    : undefined}
                                type="button"
                                onClick={() => onOpen(turn.after)}
                            >
                                <strong>
                                    {turn.arrival ? "Travel" : actorLabel(turn.actor)}{" "}
                                    {!turn.arrival && turn.exchangePlace && <span>· {actorLabel(turn.actor) !== turn.actor.name && "at "}{turn.exchangePlace}</span>}
                                </strong>
                                <span>{words}</span>
                                <small>
                                    {turn.eventIds
                                        .map((id) => "#" + id)
                                        .join(" · ")}
                                    {witnesses?.length
                                        ? " · Also heard by " +
                                          witnesses.join(", ")
                                        : null}
                                </small>
                                {effects?.map(({ title, source, detail }, i) => (
                                    <small key={i}>
                                        {title} · #{source}
                                        {detail && terms.some((term) =>
                                            /^#\d+$/.test(term)
                                                ? source === Number(term.slice(1))
                                                : detail.toLowerCase().includes(term),
                                        ) && ` · ${detail}`}
                                    </small>
                                ))}
                            </button>
                            {lines.map(({ label, text }, i) => (
                                <p className="timeline-reply" key={i} id={`recorded-${turn.id}-${i}`}>
                                    <strong>{label}</strong> {text}
                                </p>
                            ))}
                        </li>
                    ))}
                </ol>
            ) : (
                <p className="sheet-dim">
                    {listener
                        ? "No matching conversations with this listener."
                        : addressed
                        ? "No matching conversations addressed to this person."
                        : query
                        ? "No exchanges match this search."
                        : "Your exchanges will appear here."}
                </p>
            )}
        </section>
    );
}
