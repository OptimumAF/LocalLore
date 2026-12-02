import { useEffect, useState } from "react";
import type { LibraryItem } from "./shell-catalog";
import type { TimelineCatalog } from "./timeline-model";
import type { Scope } from "./model";

export type EpisodeRecap = {
    scope: Scope;
    revision: number;
    location: string;
    speaker: string | null;
    goal: string | null;
    completed: boolean;
    waiting: string | null;
    other_business?: string[];
    last_change?: string;
    lead: string | null;
    lead_speaker?: string;
    lead_source: number | null;
};

const headKey = (scope: Scope, revision: number) =>
    JSON.stringify([scope.story, scope.branch, revision]);
function valid(value: unknown): value is EpisodeRecap {
    const v = value as EpisodeRecap | null;
    return (
        !!v &&
        typeof v.scope?.story === "string" &&
        typeof v.scope.branch === "string" &&
        Number.isSafeInteger(v.revision) &&
        v.revision > 0 &&
        typeof v.location === "string" &&
        typeof v.completed === "boolean" &&
        [v.speaker, v.goal, v.waiting, v.lead].every(
            (t) => t === null || typeof t === "string",
        ) &&
        (v.lead_speaker === undefined || typeof v.lead_speaker === "string") &&
        (v.last_change === undefined || typeof v.last_change === "string") &&
        (v.other_business === undefined ||
            (Array.isArray(v.other_business) &&
                v.other_business.every((t) => typeof t === "string"))) &&
        (v.lead === null
            ? v.lead_source === null
            : Number.isSafeInteger(v.lead_source) &&
              v.lead_source! > 0 &&
              v.lead_source! <= v.revision)
    );
}

type EpisodeHead = { scope: Scope; revision: number };

export async function readEpisodeRecaps(heads: EpisodeHead[]) {
    const expected = new Set(heads.map((h) => headKey(h.scope, h.revision)));
    const raw = await window.__TAURI__.core.invoke("episode_recaps", { heads });
    return Array.isArray(raw)
        ? raw
              .filter(valid)
              .filter((r) => expected.has(headKey(r.scope, r.revision)))
        : [];
}

function possibleHead(
    catalogs: ReadonlyMap<string, TimelineCatalog>,
    scope: Scope,
    revision: number,
) {
    const catalog = catalogs.get(scope.story);
    // Recent entries can supply candidate heads while a catalogue is unavailable.
    // The native endpoint independently validates retention, ancestry and revision.
    return (
        !catalog ||
        catalog.branches.some(
            (b) =>
                !b.retired &&
                b.scope.branch === scope.branch &&
                b.revision === revision,
        )
    );
}

export function useEpisodeRecaps(
    items: readonly LibraryItem[],
    catalogs: ReadonlyMap<string, TimelineCatalog>,
    browsing: boolean,
) {
    const heads = browsing
        ? items.flatMap((item) => {
              if (!item.title || !item.revision) return [];
              const scope = {
                  story: item.title.scope.story,
                  branch: item.branch,
              };
              return possibleHead(catalogs, scope, item.revision)
                  ? [{ scope, revision: item.revision }]
                  : [];
          })
        : [];
    const key = JSON.stringify(heads);
    const [cards, setCards] = useState(new Map<string, EpisodeRecap>());
    useEffect(() => {
        let active = true;
        const batch = JSON.parse(key) as typeof heads;
        void (async () => {
            for (let i = 0; active && i < batch.length; i += 8) {
                const request = batch.slice(i, i + 8);
                try {
                    const rows = await readEpisodeRecaps(request);
                    if (!active) return;
                    setCards((prior) => {
                        const result = new Map(prior);
                        for (const head of request)
                            result.delete(headKey(head.scope, head.revision));
                        for (const r of rows)
                            result.set(headKey(r.scope, r.revision), r);
                        return result;
                    });
                } catch {
                    /* Older hosts can still open their saved episodes. */
                }
            }
        })();
        return () => {
            active = false;
        };
    }, [key]);
    return items.map((item) => {
        if (!item.title) return item;
        const scope = { story: item.title.scope.story, branch: item.branch };
        const recap = possibleHead(catalogs, scope, item.revision)
            ? cards.get(headKey(scope, item.revision))
            : undefined;
        return recap ? { ...item, recap } : item;
    });
}
