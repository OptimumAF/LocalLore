import { useEffect, useRef, useState } from "react";
import type { CreatorActor, CreatorSession } from "./creator-play";

type Parties = {
    speaker: string;
    listeners: string[];
    accepted: string;
    label: string;
    profile?: string;
};

// The audience printed over the composer and the Send request share one
// resolution for this revision and exact draft. A late answer for an older
// draft cannot change the current audience, even when typing or traveling.
export function useNamedAudience(session: CreatorSession | undefined | null,
    speaker: CreatorActor, present: CreatorActor[], listeners: string[], draft: string, ready: boolean,
    loading: boolean) {
    const words: string[] = draft.toLocaleLowerCase().match(/[\p{L}\p{N}]+/gu) ?? [];
    const named = present.length > 1 && present.some(person => words.includes(person.name.split(/\s+/u)[0].toLocaleLowerCase()));
    const args = session && named && ready ? JSON.stringify({
        session: session.session, scope: session.scope, revision: session.revision,
        speaker: speaker.id, listeners, people: present.map(({id,name}) => ({id,name})), draft,
    }) : "";
    const active = useRef<{args:string; result:Promise<Parties | null>} | null>(null);
    const [shown, setShown] = useState<{args:string; parties:Parties | null}>();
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
            }).catch(() => { /* Send can retry a transient host failure. */ });
        }, 450);
        return () => { current = false; window.clearTimeout(timer); };
    }, [args]);
    if (named && loading) return {resolve, label: "Checking who will hear this when local dialogue is ready…"};
    if (args && shown?.args !== args) return { resolve, label: "Checking the names in your draft…" };
    const parties = args && shown?.args === args && shown.parties;
    if (!parties) return {resolve, label: undefined};
    const addressed = present.find(person => person.id === parties.speaker);
    const hearing = present.filter(person => parties.listeners.includes(person.id)).map(person => person.name);
    return {resolve, label: addressed && `To ${addressed.name}${hearing.length ? " · heard by " + hearing.join(", ") : " · private"}`};
}
