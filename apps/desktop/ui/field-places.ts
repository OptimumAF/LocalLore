import type { AdventureChoice, LanternAdventure } from "./lantern-adventure";
import type { Intent, PlayView } from "./model";

const landing = "bellwake-isle";
const found = "site-found:";
const maxSites = 8;
const siteName = /^[a-z0-9](?:[a-z0-9 '\-]{0,38}[a-z0-9])?$/i;

type Terrain = "reef" | "spring" | "headland";
type SiteAction = "found" | "visit" | "inspect" | "mark" | "use";
interface SiteTarget {
    kind: Terrain;
    name: string;
}

export interface FieldSite extends SiteTarget {
    id: string;
    establishedAt: number;
    inspectedAt?: number;
    markedAt?: number;
    usedAt?: number;
}

interface FieldPlaces {
    sites: FieldSite[];
    current?: FieldSite;
    scene?: string;
    objective?: string;
    lead?: string;
    choices: AdventureChoice[];
    journal: LanternAdventure["journal"];
}

type FieldTurn = { intent: Intent } | { message: string };

const terrainWords: Record<string, Terrain> = {
    inlet: "reef",
    cove: "reef",
    reef: "reef",
    spring: "spring",
    headland: "headland",
    ridge: "headland",
    bluff: "headland",
};

const terrain = {
    reef: {
        trail: "reef trail",
        arrival:
            "The trail drops to a narrow inlet. Foam disappears through gaps in the outer stones.",
        finding:
            "Between two runs of water you find a shelf of dry stone above the reef. Sand in the sheltered cut shows how the water drains on the ebb.",
        change: "Small cairns stand along the dry shelf, where you stacked them to mark the safe footing.",
        inspect: "Watch the wash and inspect the reef shelf",
        mark: "Stack cairns along the safe footing",
    },
    spring: {
        trail: "spring path",
        arrival:
            "The path climbs away from the tide. You can hear water under a mat of leaves at the foot of the slope.",
        finding:
            "You lift the leaves and trace the seep to a stone basin above the tideline. The water runs clear and fresh.",
        change: "The cleared basin holds fresh water. A stone beside the trail marks the turn down to the spring.",
        inspect: "Trace the seep to its source",
        mark: "Mark the trail and clear the spring basin",
    },
    headland: {
        trail: "headland path",
        arrival:
            "The wind combs the grass flat along the bluff. Downwind of the crest, pale stone shows through the turf.",
        finding:
            "You find a sheltered ledge with a clear bearing back to the landing. The bluff above it catches the worst of the wind.",
        change: "The white stone marker you set on the sheltered ledge stands out against the bluff. It gives anyone on the landing a point to steer by.",
        inspect: "Check the ledge and take a bearing",
        mark: "Set a white stone marker on the ledge",
    },
} satisfies Record<
    Terrain,
    {
        trail: string;
        arrival: string;
        finding: string;
        change: string;
        inspect: string;
        mark: string;
    }
>;

const terrainWord = Object.keys(terrainWords).join("|");
const namedExploration = new RegExp(
    `^(?:explore|survey|look for|find|walk to|head to|visit) (?:a |an |the )?(${terrainWord})(?: (?:called|named) (.+))?$`,
    "i",
);
const fieldworkAction =
    /\b(?:find|scout|look for|explore|survey|chart|map|locate|discover|name|visit|revisit|return to|inspect|clear|clean|improve|restore|mark|build|establish|make|check|set|place|stack|repair)\b/i;
const fieldworkObject = new RegExp(
    `\\b(?:a |an |the )?(${terrainWord}|place|site)\\b(?: (?:called|named) (.+))?`,
    "i",
);
const fieldworkClause = new RegExp(
    `[;\\n]+|,? (?:and|or) (?=(?:(?:a|an|the) (?:${terrainWord}|place|site)\\b|(?:find|explore|survey|chart|map|visit|revisit|clear|mark|inspect)\\b))`,
    "i",
);
const nameHelp =
    "Use up to 40 letters, numbers, spaces, hyphens, or apostrophes. Begin and end with a letter or number, and use single spaces.";
const siteReference =
    /^(revisit|return to|go back to|go to|visit|walk to|head to|explore|find|look for|chart) (.+)$/i;
const askNell =
    /^(?:(?:ask|talk to|speak (?:to|with)) nell (?:about |for )?(?:the )?(?:trails|field sites|places to explore|where to explore|what there is to explore)|nell[,!:] (?:where can (?:i|we) explore|what can (?:i|we) explore|where (?:should|could) (?:i|we) explore))$/i;
const returnToLanding =
    /^(?:(?:(?:go|walk|head|travel) (?:back )?to |return to )(?:the )?(?:bellwake(?: isle| landing)?|landing)|leave|(?:go|head) back|return)$/i;

export function isFieldPlaceLocation(location: string): boolean {
    return /^field-site-[1-9][0-9]*$/.test(location);
}

function validName(name: string): boolean {
    return siteName.test(name) && !name.includes("  ");
}

function parseSite(key: string): SiteTarget | undefined {
    const separator = key.indexOf(":");
    if (separator === -1) return undefined;
    const kind = key.slice(0, separator);
    const name = key.slice(separator + 1);
    if (
        (kind === "reef" || kind === "spring" || kind === "headland") &&
        validName(name)
    ) {
        return { kind, name };
    }
    return undefined;
}

function siteTarget(site: SiteTarget): string {
    return `${site.kind}:${site.name}`;
}

function commandId(action: SiteAction, site: SiteTarget): string {
    return `site-${action}:${siteTarget(site)}`;
}

function fieldSites(play: PlayView): FieldSite[] {
    const evidence = play.goal_evidence ?? {};
    const sites: FieldSite[] = [];
    for (const [key, establishedAt] of Object.entries(evidence)) {
        if (!key.startsWith(found)) continue;
        const site = parseSite(key.slice(found.length));
        if (!site) continue;
        sites.push({
            ...site,
            id: `field-site-${establishedAt}`,
            establishedAt,
            inspectedAt: evidence[commandId("inspect", site)],
            markedAt: evidence[commandId("mark", site)],
            usedAt: evidence[commandId("use", site)],
        });
    }
    return sites.sort((a, b) => a.establishedAt - b.establishedAt);
}

function selectedSite(play: PlayView): SiteTarget | undefined {
    return play.goal?.family === "fieldwork" && play.goal.status === "active"
        ? parseSite(play.goal.target)
        : undefined;
}

function nameKey(name: string): string {
    return readName(name).toLowerCase();
}

function siteByName(sites: FieldSite[], name: string): FieldSite | undefined {
    return sites.find((site) => nameKey(site.name) === nameKey(name));
}

export function mentionsFieldSite(play: PlayView, text: string): boolean {
    const focus = selectedSite(play);
    return Boolean(focus && nameIn(text, focus.name));
}

function nameIn(text: string, name: string): boolean {
    return new RegExp(`(?:^|[^a-z0-9'-])${name}(?=$|[^a-z0-9'-])`, "i").test(
        nameKey(text),
    );
}

function terrainKind(word: string): Terrain | undefined {
    const key = word.toLowerCase();
    return Object.hasOwn(terrainWords, key) ? terrainWords[key] : undefined;
}

function goalName(words: string): string {
    const quoted = /^["\u201c]([^"\u201d]+)["\u201d]/.exec(words);
    return readName(
        quoted?.[1] ??
            words.replace(
                /(?:,? please| (?:on|at) Bellwake(?: Isle| Island)?|,? (?:and|to) (?:keep|make|leave|drink|set|place|use)\b.*)+$/i,
                "",
            ),
    );
}

type FieldAmbition =
    | { target: string }
    | {
          kind: "clarification";
          message: string;
          options?: { target: string; label: string }[];
          answerLabel?: string;
      };

export function resolveFieldAmbition(
    words: string,
    play: PlayView,
    answer?: string,
): FieldAmbition | undefined {
    const text = words.trim().replace(/[.!?]+$/, "");
    if (!fieldworkAction.test(text)) return undefined;
    const sites = fieldSites(play);
    const candidates = new Map<string, SiteTarget>();
    const add = (site: SiteTarget) => candidates.set(siteTarget(site), site);
    const unresolved: { kind?: Terrain; name?: string }[] = [];
    let conflict: FieldSite | undefined;
    for (const clause of text.split(fieldworkClause)) {
        const place = fieldworkObject.exec(clause);
        const kind = place ? terrainKind(place[1]) : undefined;
        if (place?.[2]) {
            const name = goalName(place[2]);
            const existing = siteByName(sites, name);
            if (existing && kind && existing.kind !== kind) {
                conflict = existing;
                add(existing);
                unresolved.push({ kind });
            } else if (existing) {
                add(existing);
            } else if (kind && validName(name)) {
                add({ kind, name });
            } else {
                unresolved.push({ kind, name });
            }
            continue;
        }
        const mentioned = sites.filter((site) => nameIn(clause, site.name));
        if (mentioned.length) {
            mentioned.forEach(add);
        } else if (kind) {
            sites.filter((site) => site.kind === kind).forEach(add);
            unresolved.push({ kind });
        }
    }
    const resolve = (site: SiteTarget): FieldAmbition =>
        sites.length >= maxSites && !siteByName(sites, site.name)
            ? {
                  kind: "clarification",
                  message:
                      "Your Bellwake notes already hold eight places. You can revisit any of them.",
              }
            : { target: siteTarget(site) };
    const selected = answer && candidates.get(answer);
    if (selected) return resolve(selected);
    const only = unresolved.length === 1 ? unresolved[0] : undefined;
    const options = [...candidates.values()].map((site) => ({
        target: siteTarget(site),
        label: `${site.name} (${site.kind})`,
    }));
    if (only && answer) {
        const name = only.kind
            ? goalName(answer.trim().replace(/[.!?]+$/, ""))
            : only.name;
        const kind = only.kind ?? terrainKind(answer);
        if (name && kind && validName(name)) {
            const existing = siteByName(sites, name);
            if (!existing || existing.kind === kind)
                return resolve(existing ?? { kind, name });
            return {
                kind: "clarification",
                message: `${existing.name} is already charted as a ${existing.kind}. Give the new place a different name.`,
                options,
                answerLabel: "Name of the new place",
            };
        }
    }
    if (unresolved.length > 1 && answer) {
        const place = fieldworkObject.exec(answer);
        const kind = place ? terrainKind(place[1]) : undefined;
        const name = place?.[2] && goalName(place[2]);
        if (kind && name && validName(name)) {
            const existing = siteByName(sites, name);
            if (!existing || existing.kind === kind)
                return resolve(existing ?? { kind, name });
        }
    }
    if (candidates.size === 1 && !unresolved.length) {
        const [site] = candidates.values();
        return resolve(site);
    }
    if (conflict) {
        return {
            kind: "clarification",
            message: `${conflict.name} is already charted as a ${conflict.kind}. Choose that place or give the new one a different name.`,
            options,
            answerLabel: "Name of the new place",
        };
    }
    if (candidates.size > 1 && !unresolved.length) {
        return {
            kind: "clarification",
            message: "Which place will you work on first?",
            options,
        };
    }
    if (only?.kind) {
        return {
            kind: "clarification",
            message:
                only.name || answer
                    ? nameHelp
                    : options.length
                      ? `Which ${only.kind} will you work on? Choose a charted place or give a new one a name.`
                      : `What will you call the ${only.kind}?`,
            options,
            answerLabel: "Name of the place",
        };
    }
    if (only?.name && validName(only.name)) {
        return {
            kind: "clarification",
            message: `Is ${only.name} a reef, a spring, or a headland?`,
            options: [
                ...options,
                ...Object.keys(terrain).map((kind) => ({
                    target: kind,
                    label: kind,
                })),
            ],
        };
    }
    if (unresolved.length) {
        return {
            kind: "clarification",
            message:
                "Which place will you work on first? Give its terrain and name, for example “spring called Saltfern Well”.",
            options,
            answerLabel: "Terrain and name",
        };
    }
    return undefined;
}

function intentFor(id: string): Intent {
    return { kind: "actions", value: [{ op: "goal_interaction", id }] };
}

function choice(id: string, label: string, detail?: string): AdventureChoice {
    return { id, label, detail, intent: intentFor(id) };
}

export function fieldworkResult(play: PlayView): string | undefined {
    const goal = play.goal;
    if (goal?.family !== "fieldwork" || goal.status !== "completed") return;
    const site = parseSite(goal.target);
    if (site && play.goal_evidence?.[commandId("mark", site)]) {
        return `Your work at ${site.name} is recorded. ${terrain[site.kind].change}`;
    }
}

export function fieldworkFinishedBy(
    target: string,
    id: string,
    sequence: number,
    evidence: PlayView["goal_evidence"],
): boolean {
    const site = parseSite(target);
    if (!site) return false;
    const mark = commandId("mark", site);
    const markedAt = evidence?.[mark];
    return (
        id === mark ||
        (id === commandId("visit", site) &&
            markedAt !== undefined &&
            markedAt < sequence)
    );
}

function fieldBeat(id: string): { scene: string; note: string } | undefined {
    if (id === "site-lead") {
        return {
            scene: 'Nell follows the shoreline with the end of her stick. "The reef trail drops to the inlets. The spring paths climb above the tide. Follow the grass for the headlands. If you find something worth coming back to, give it a name."',
            note: "Nell showed you where to start looking for inlets, springs, and headlands.",
        };
    }
    if (id === "site-return") {
        return {
            scene: "The shore path brings you back to Nell and the Bellwake landing.",
            note: "Returned to the Bellwake landing.",
        };
    }
    const separator = id.indexOf(":");
    if (separator === -1) return undefined;
    const site = parseSite(id.slice(separator + 1));
    if (!site) return undefined;
    const place = terrain[site.kind];
    switch (id.slice(0, separator)) {
        case "site-found":
            return {
                scene: `${place.arrival} You record the place as ${site.name}.`,
                note: `Named and charted ${site.name}.`,
            };
        case "site-visit":
            return {
                scene: `Your notes lead you back to ${site.name}.`,
                note: `Revisited ${site.name}.`,
            };
        case "site-inspect":
            return {
                scene: place.finding,
                note: `Survey at ${site.name}. ${place.finding}`,
            };
        case "site-mark":
            return {
                scene: place.change,
                note: `Work at ${site.name}. ${place.change}`,
            };
        case "site-use":
            return {
                scene: "You rest in the shade and drink from the fresh spring.",
                note: `Drank fresh water at ${site.name}.`,
            };
    }
}

export function projectFieldPlaces(play: PlayView): FieldPlaces {
    const sites = fieldSites(play);
    const location = play.player.self_state.location;
    const current = sites.find(({ id }) => id === location);
    const focus = selectedSite(play);
    const objective = focus ? `Survey and improve ${focus.name}.` : undefined;
    const choices: AdventureChoice[] = [];
    const journal: FieldPlaces["journal"] = [];
    let latest: string | undefined;
    for (const receipt of play.receipts) {
        for (const { sequence, outcome } of receipt.events) {
            if (
                !outcome ||
                typeof outcome !== "object" ||
                Array.isArray(outcome) ||
                outcome.effect !== "goal_interacted" ||
                typeof outcome.id !== "string"
            )
                continue;
            const beat = fieldBeat(outcome.id);
            if (!beat) continue;
            journal.push({ sequence, text: beat.note });
            if (sequence === play.revision) latest = beat.scene;
        }
    }

    if (current) {
        const place = terrain[current.kind];
        const elsewhere = focus && siteTarget(focus) !== siteTarget(current);
        if (!elsewhere) {
            if (!current.inspectedAt) {
                choices.push(
                    choice(commandId("inspect", current), place.inspect),
                );
            } else if (!current.markedAt) {
                choices.push(choice(commandId("mark", current), place.mark));
            } else if (current.kind === "spring" && !current.usedAt) {
                choices.push(
                    choice(
                        commandId("use", current),
                        "Rest and drink from the spring",
                        "Restore a pulse if you've spent one. You can do this once at this spring.",
                    ),
                );
            }
        }
        choices.push(choice("site-return", "Return to the Bellwake landing"));
        const whatRemains = current.markedAt
            ? place.change
            : current.inspectedAt
              ? place.finding
              : place.arrival;
        return {
            sites,
            current,
            choices,
            journal,
            scene:
                latest &&
                latest !== whatRemains &&
                play.revision !== current.establishedAt
                    ? `${latest} ${whatRemains}`
                    : (latest ?? whatRemains),
            objective:
                objective ??
                (current.markedAt
                    ? `${current.name} is in your field notes.`
                    : `Survey ${current.name}.`),
            lead: elsewhere
                ? `Return to the Bellwake landing to follow the trail to ${focus.name}.`
                : current.markedAt
                  ? `Return to the Bellwake landing whenever you're ready. Your notes will lead you back to ${current.name}.`
                  : current.inspectedAt
                    ? "You can leave a visible mark for the next person who takes this path."
                    : "Take a closer look before marking the route.",
        };
    }

    if (location !== landing || !play.goal_evidence?.["frontier-sail"]) {
        return { sites, choices, journal, objective };
    }
    const heard = Boolean(play.goal_evidence["site-lead"]);
    if (!heard) {
        choices.push(choice("site-lead", "Ask Nell about places to explore"));
    }
    const inFocus = focus
        ? sites.filter((site) => siteTarget(site) === siteTarget(focus))
        : sites;
    for (const site of inFocus) {
        choices.push(
            choice(
                commandId("visit", site),
                `Revisit ${site.name}`,
                site.markedAt
                    ? terrain[site.kind].change
                    : "Follow your notes from the landing.",
            ),
        );
    }
    if (focus && heard && !inFocus.length && sites.length < maxSites) {
        choices.push(
            choice(
                commandId("found", focus),
                `Follow the ${terrain[focus.kind].trail} to ${focus.name}`,
            ),
        );
    }
    return {
        sites,
        choices,
        journal,
        scene: latest,
        objective,
        lead: focus
            ? inFocus.length
                ? `Your field notes show the way back to ${focus.name}.`
                : heard
                  ? `Follow the ${terrain[focus.kind].trail} from here and record what you find as ${focus.name}.`
                  : `Ask Nell which trail leads to a ${focus.kind}. Then you can look for ${focus.name}.`
            : heard && sites.length < maxSites
              ? "To chart a place, say whether you want to explore an inlet, a spring, or a headland and give it a name."
              : undefined,
    };
}

function readName(text: string): string {
    return text
        .trim()
        .replace(/^["“](.+)["”]$/, "$1")
        .replace(/[‘’]/g, "'");
}

export function recognizeFieldPlace(
    text: string,
    play: PlayView,
    kind: "action" | "dialogue" = "action",
): FieldTurn | null {
    const seed = play.player.seed_source;
    if (seed && seed !== "lantern-quay-adventure-v1") return null;
    const phrase = text
        .trim()
        .replace(/[.!?]+$/, "")
        .replace(
            /^(?:please )?(?:i (?:want to |would like to |will |need to )?|let me )/i,
            "",
        )
        .replace(/,? please$/i, "")
        .trim();
    const location = play.player.self_state.location;
    const atLanding = location === landing;
    const leadHeard = play.goal_evidence?.["site-lead"];
    const focus = selectedSite(play);
    const wrongPlace = (place: SiteTarget): FieldTurn => ({
        message: `Your goal is at ${place.name}. Follow its trail from the Bellwake landing.`,
    });
    const act = (id: string): FieldTurn => {
        const mark = id.indexOf(":");
        if (focus && mark >= 0 && siteTarget(focus) !== id.slice(mark + 1))
            return wrongPlace(focus);
        return { intent: intentFor(id) };
    };

    if (
        askNell.test(phrase) ||
        (kind === "dialogue" &&
            focus &&
            nameIn(phrase, focus.name) &&
            /^(?:ask|talk to|speak (?:to|with)) nell\b|^nell[,!:?]/i.test(
                phrase,
            ))
    ) {
        if (!atLanding || !play.goal_evidence?.["frontier-sail"]) {
            return {
                message:
                    "Nell can show you the trails once you've landed and met her on Bellwake Isle.",
            };
        }
        if (leadHeard) {
            return {
                message: focus
                    ? `Nell points out the ${terrain[focus.kind].trail} again. Follow it to ${focus.name}.`
                    : "Nell has shown you the trails. Choose an inlet, a spring, or a headland to explore and give it a name.",
            };
        }
        return act("site-lead");
    }
    if (kind !== "action") return null;

    const match = namedExploration.exec(phrase);
    const sites = fieldSites(play);
    const current = sites.find(({ id }) => id === location);
    const byName = (name: string) => siteByName(sites, name);
    if (match && (match[2] || !current)) {
        if (!atLanding) {
            return {
                message:
                    "The field trails start at the Bellwake landing. Go there to chart another place.",
            };
        }
        if (!leadHeard) {
            return {
                message:
                    "Ask Nell about places to explore before choosing a trail.",
            };
        }
        const placeKind = terrainWords[match[1].toLowerCase()];
        const name = match[2]
            ? readName(match[2])
            : focus?.kind === placeKind
              ? focus.name
              : undefined;
        if (!name) {
            return {
                message: `Give the ${match[1].toLowerCase()} a name so you can find it again.`,
            };
        }
        if (!validName(name)) {
            return { message: nameHelp };
        }
        const existing = byName(name);
        const target =
            focus?.kind === placeKind && nameKey(name) === nameKey(focus.name)
                ? focus
                : { kind: placeKind, name };
        if (existing) {
            return existing.kind === placeKind
                ? act(commandId("visit", existing))
                : {
                      message: `You've already charted a different place as ${existing.name}. Give this place its own name.`,
                  };
        }
        if (sites.length >= maxSites) {
            return {
                message:
                    "Your Bellwake chart holds eight places. You can still revisit each of them.",
            };
        }
        return act(commandId("found", target));
    }

    if (current && returnToLanding.test(phrase)) return act("site-return");
    const reference = siteReference.exec(phrase);
    if (reference) {
        const name = readName(reference[2]);
        const site = byName(name) ?? byName(name.replace(/^the /i, ""));
        if (site) {
            if (current?.id === site.id)
                return { message: `You're already at ${site.name}.` };
            return atLanding
                ? act(commandId("visit", site))
                : {
                      message: `Follow your notes to ${site.name} from the Bellwake landing.`,
                  };
        }
        if (focus && nameKey(name) === nameKey(focus.name)) {
            if (!atLanding) return wrongPlace(focus);
            if (!leadHeard) {
                return {
                    message: "Ask Nell which trail to take before setting out.",
                };
            }
            return act(commandId("found", focus));
        }
        if (/^revisit$/i.test(reference[1]) && (atLanding || current)) {
            return { message: `Your field notes have no place named ${name}.` };
        }
    }
    if (!current) return null;

    const otherFocus =
        focus && siteTarget(focus) !== siteTarget(current) ? focus : undefined;

    const examine =
        /^(?:inspect|examine|survey|study|explore|look at|look around)(?: (.+))?$/i.exec(
            phrase,
        );
    const examineTarget = examine?.[1]?.replace(/^the /i, "").toLowerCase();
    if (
        examine &&
        (!examineTarget ||
            /^(?:place|site|path|reef|inlet|cove|spring|seep|ledge|headland|ridge|bluff|footing|shelf)$/.test(
                examineTarget,
            ) ||
            byName(readName(examine[1]))?.id === current.id)
    ) {
        if (otherFocus) return wrongPlace(otherFocus);
        return current.inspectedAt
            ? { message: terrain[current.kind].finding }
            : act(commandId("inspect", current));
    }
    if (
        /^(?:mark(?: (?:the |this )?(?:path|trail|route|site))?|(?:set|place|build|stack) (?:a |the )?(?:marker|cairns?|beacon marker)|clear (?:the )?(?:spring|basin))$/i.test(
            phrase,
        ) ||
        (/^(?:mark|improve|clear|clean|set|place|stack)\b/i.test(phrase) &&
            nameIn(phrase, current.name))
    ) {
        if (otherFocus) return wrongPlace(otherFocus);
        if (!current.inspectedAt)
            return {
                message:
                    "Inspect this place before deciding where to mark the trail.",
            };
        return current.markedAt
            ? { message: terrain[current.kind].change }
            : act(commandId("mark", current));
    }
    if (
        /^(?:rest and )?drink(?: (?:water|from (?:the )?spring))?$/i.test(
            phrase,
        ) &&
        current.kind === "spring"
    ) {
        if (otherFocus) return wrongPlace(otherFocus);
        if (!current.markedAt)
            return {
                message:
                    "Find the source and clear the basin before you drink.",
            };
        if (current.usedAt)
            return {
                message: "You already rested and drank from this spring.",
            };
        return act(commandId("use", current));
    }
    return null;
}
