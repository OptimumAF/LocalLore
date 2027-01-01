import { useEffect, useRef, useState } from "react";
import type { CreatorActor, CreatorSession } from "./creator-play";

export const correctionSpeakerProblem = "Name one speaker here before the comma";
type Parties = {
    speaker: string;
    listeners: string[];
    accepted: string;
    label: string;
    profile?: string;
};

// A player who explicitly names a confidant overrides the group for this
// turn only. Resolve against the cast before checking presence, so a missing
// or ambiguous name cannot quietly fall back to the current group.
export function privateAddress(draft: string, cast: CreatorActor[], present: CreatorActor[], speaker: CreatorActor) {
    const match = /^\s*(?:i\s+)?(?:whisper\s+to|(?:privately|confidentially)\s+(?:tell|ask|speak\s+to))\s+(.+)/iu.exec(draft);
    if (!match) return;
    const tail = match[1].trim().toLocaleLowerCase();
    const matches = (name: string) => tail.startsWith(name.toLocaleLowerCase()) &&
        /^(?:$|[\s,:.!?—])/u.test(tail.slice(name.length));
    const full = cast.filter(person => matches(person.name) && /\s/u.test(person.name));
    const named = matches("you") ? [speaker] : full.length ? full
        : cast.filter(person => matches(person.name.split(/\s+/u)[0]));
    if (named.length !== 1)
        return { problem: "Who's the private message for? Use their name so only they hear." };
    const target = named[0];
    const rest = tail.slice(matches("you") ? 3 : (full.length ? target.name : target.name.split(/\s+/u)[0]).length);
    if (/^\s+(?:and|or)\b/iu.test(rest))
        return { problem: "For a private aside, choose one listener or address the group together." };
    if (!present.some(person => person.id === target.id))
        return { problem: target.name + " isn’t here. Visit them to speak privately." };
    return { target };
}

// A performed handoff names an actor independently of the conversation
// selector. Resolve the recipient against the entire cast before checking
// presence. Do not route a hypothetical, an invitation or a quoted line.
export function handoffAddress(draft: string, cast: CreatorActor[], present: CreatorActor[]) {
    const match = /^\s*i\s+(?:hand|give|lend|entrust|offer)\s+([^.!?;“”"\n]+)/iu.exec(draft);
    if (!match || draft[match[0].length] === "?") return;
    const object = match[1].trim().toLocaleLowerCase();
    // Match both “give Alex the note” and “give the note to Alex”.
    // A second clause can ask the recipient a question. It cannot change
    // who gets the first action or bring another listener in silently.
    const tail = object.split(/\s+to\s+/u)[1];
    const at = (text: string, name: string) => text.startsWith(name) &&
        /^(?:$|[\s,:!?.—])/u.test(text.slice(name.length));
    const matches = (name: string) => {
        const who = name.toLocaleLowerCase();
        return at(object, who) || (!!tail && at(tail, who));
    };
    const full = cast.filter(person => /\s/u.test(person.name) && matches(person.name));
    const named = full.length ? full : cast.filter(person => matches(person.name.split(/\s+/u)[0]));
    if (!named.length) return;
    if (named.length > 1)
        return { problem: "Who should receive it? Use their full name to distinguish them." };
    const target = named[0];
    if (!present.some(person => person.id === target.id))
        return { problem: target.name + " isn’t here. Visit them before handing anything over." };
    return { target };
}

export function needsAudienceCheck(draft: string, present: CreatorActor[], visiting = false) {
    const words: string[] = draft.toLowerCase().match(/[\p{L}\p{N}]+/gu) ?? [];
    // The requested recipient might be away. Let the engine route even a
    // failed delivery privately before Send can fall back to an invited group.
    const amendment = words.some(word => [
        "correction", "corrected", "withdrawal", "withdrew", "retraction", "retracted",
        "reinstatement", "reinstated", "reinstate",
    ].includes(word)) ||
        /\btook\s+(?:it|that)\s+back\b/iu.test(draft) ||
        /\bwhat\s+i\s+(?:just\s+)?changed\b/iu.test(draft) ||
        /\b(?:told\s+you|heard\s+from)\b/iu.test(draft);
    const timeline = /\b(?:timeline|(?:the|correct|right|real)\s+order|(?:came|happened)\s+(?:first|last))\b/iu.test(draft);
    const relay = (amendment || timeline) &&
        /\b(?:tell|told|let|pass|passed|share|shared|relay|relayed|repeat|repeated|explain|explained|give|gave|given|forward|forwarded|send|sent|show|showed|shown|describe|described|report|reported|recount|recounted)\b/iu.test(draft);
    if (present.length < 2) return relay && draft.includes(",");
    return relay ||
        (visiting && /\bask\s+(him|her|them)\b/iu.test(draft)) ||
        present.some(person => words.includes(person.name.split(/\s+/u)[0].toLowerCase()));
}

// The audience printed over the composer and the Send request share one
// resolution for this revision and exact draft. A late answer for an older
// draft cannot change the current audience, even when typing or traveling.
export function useNamedAudience(session: CreatorSession | undefined | null,
    speaker: CreatorActor, present: CreatorActor[], listeners: string[], draft: string, ready: boolean,
    loading: boolean, visiting = false, cast = present) {
    const named = needsAudienceCheck(draft, present, visiting);
    const args = session && named && ready ? JSON.stringify({
        session: session.session, scope: session.scope, revision: session.revision,
        speaker: speaker.id, listeners, people: present.map(({id,name}) => ({
            id, name, ambiguousFirst: cast.some(other => other.id !== id &&
                other.name.split(/\s+/u)[0].toLowerCase() === name.split(/\s+/u)[0].toLowerCase()),
        })), draft,
    }) : "";
    const active = useRef<{args:string; result:Promise<Parties | null>} | null>(null);
    const [shown, setShown] = useState<{args:string; parties:Parties | null; failed?:boolean}>();
    const [attempt, setAttempt] = useState(0);
    function resolve() {
        if (!args) return Promise.resolve(null);
        if (active.current?.args === args) return active.current.result;
        const result = window.__TAURI__.core.invoke("creator_named_parties", JSON.parse(args)) as Promise<Parties | null>;
        active.current = {args, result};
        void result.catch(() => { if (active.current?.result === result) active.current = null; });
        return result;
    }
    useEffect(() => {
        if (!args) return;
        let current = true;
        const timer = window.setTimeout(() => {
            void resolve().then(parties => {
                if (current) setShown({args, parties});
            }).catch(() => {
                if (current) setShown({args, parties:null, failed:true});
            });
        }, 450);
        return () => { current = false; window.clearTimeout(timer); };
    }, [args, attempt]);
    if (named && loading) return {resolve, label: "Checking who will hear this when local dialogue is ready…"};
    if (args && shown?.args !== args) return { resolve, label: "Checking names…" };
    if (args && shown?.args === args && shown.failed) return {
        resolve,
        label: "Couldn’t check who will hear this.",
        retry: () => {
            setShown(undefined);
            setAttempt(n => n + 1);
        },
    };
    const parties = args && shown?.args === args && shown.parties;
    // Keep the same scaled audience row after a named draft resolves
    // to the selected defaults. A result for an older draft never applies.
    if (!parties) return {resolve, label: undefined, checked: !!args && shown?.args === args};
    if (parties.label === correctionSpeakerProblem) return {resolve, label: correctionSpeakerProblem};
    const addressed = present.find(person => person.id === parties.speaker);
    const hearing = present.filter(person => parties.listeners.includes(person.id)).map(person => person.name);
    return {resolve, checked: !!addressed, label: addressed && `To ${addressed.name}${hearing.length ? " · heard by " + hearing.join(", ") : " · private"}`};
}
