export type CreatorEndingValue = {
    id: string;
    title: string;
    epilogue: string;
    source: number;
};

export type CreatorStatValue = {
    id: string;
    name: string;
    min: number;
    max: number;
    value: number;
    unit: string;
    source?: number;
};

export type CreatorNoteValue = {
    id: string;
    title: string;
    note: string;
    source: number;
};

const agreementStatuses = [
    "proposed",
    "agreed",
    "declined",
    "fulfilled",
    "broken",
] as const;
const gameplayKinds = [
    ...agreementStatuses,
    "entrusted",
    "returned",
    "goal_started",
    "goal_completed",
    "goal_abandoned",
    "lead",
    "setback",
    "performed",
    "learned",
    "applied",
    "shared",
] as const;
const inputKinds = ["action", "dialogue", "mixed"] as const;
const goalStatuses = ["active", "completed"] as const;
const activityKinds = ["applied", "shared", "performed_by_companion"] as const;

export type CreatorGameplay = {
    division?: {
        source?: number;
        step: string;
        speaker: string;
        answer: string;
        helper: string;
        helper_task: string;
        player_task: string;
        recipient?: string | null;
        relay?: {
            issuer: string;
            recipient: string;
            subject: string;
            report: string;
            delivery?: number;
            inspection_part?: string;
            finding?: string;
            place_offer?: {
                group: string;
                capacity: number;
                individual?: boolean;
                holder: string;
                agreed: boolean;
                condition?: string | null;
                volunteer?: string | null;
                public_source?: number | null;
                member_reply?: string | null;
                assigned_to?: string | null;
                returned: boolean;
            };
        };
    };
    testimony?: { observer: string; place: string; evidence: string; listeners: string[]; reaction: string };
    kind: (typeof gameplayKinds)[number];
    title: string;
    detail: string;
    source: number;
    event_witnesses?: string[];
    event_witness_ids?: string[];
    heard_question_by?: string;
    custody_source?: number;
    agreement?: number;
    conduct?: {
        kind: string;
        observer: string;
        basis: number;
        account?: number;
    };
    handoff?: {
        supplier: string;
        recipient: string;
        job: string;
        work: number;
        signed: number;
        delivered: number;
        action?: string;
    };
    practical?: {
        tool: string;
        target: string;
        operation: string;
        limit: string;
    };
    trust?: {
        kind: string;
        observer: string;
        basis?: number;
        subject?: string;
    };
};

export type CreatorPracticeValue = {
    name: string;
    teacher: string;
    teacher_id: string;
    purpose?: string;
    source: number;
    activities: {
        kind: (typeof activityKinds)[number];
        actor: string;
        actor_id: string;
        purpose: string;
        source: number;
    }[];
};

export type CreatorSceneValue = {
    id: string;
    title: string;
    text: string;
    image_id?: string;
    source: number;
};

export type CharacterAdvancement = {
    level: number;
    xp: number;
    xp_per_level: number;
    assessment: string;
    ability: string;
    rank: number;
    instructor: string;
    effort_stat: string;
    assignment_place: string;
    invitation: string;
    assessment_source?: number;
    training_source?: number;
    performance_source?: number;
    invitation_source?: number;
    invitation_answer?: "accepted" | "declined";
    last_change?: string;
    last_source?: number;
};

export type CreatorState = {
    direction?: {
        source: number;
        decision: string;
        next: string;
        partners: Record<string, {
            terms: string; home: string; location: string;
            role: "companion" | "visiting" | "stationary" | "finished"; source: number;
        }>;
    };
    watch?: {
        name: string;
        stage: "offered" | "declined" | "assigned" | "proposed" | "approved" | "completed";
        authority: string;
        keeper: string;
        responsibility: string;
        prior_condition: string;
        responsibility_source: number;
        finding_source: number;
        offer_source: number;
        source: number;
        next: string;
        waiting: string;
        proposed?: string;
        proposal_source?: number;
        approval_source?: number;
        check_source?: number;
        required_reader?: string;
        checked_by?: string;
        terms?: string;
        terms_source?: number;
        worker?: string;
        outcome?: string;
    };
    advancement?: CharacterAdvancement;
    follow_on?: {
        name: string;
        object: string;
        keeper: string;
        holder: string;
        next: string;
        source: number;
        completed: boolean;
        obligation?: string;
        terms_source?: number;
        history_source?: number;
        approach?: string;
        finding?: string;
        finding_source?: number;
    };
    turns: number;
    notes: CreatorNoteValue[];
    stats: CreatorStatValue[];
    ending?: CreatorEndingValue;
    agreements?: {
        id: number;
        partner: string;
        partner_id?: string;
        promisor_id?: string;
        terms: string;
        status: (typeof agreementStatuses)[number];
        source: number;
    }[];
    goal?: {
        title: string;
        status: (typeof goalStatuses)[number];
        source: number;
    };
    custody?: {
        name: string;
        holder: string;
        allocation: string;
        source: number;
    }[];
    work?: { name: string; condition: string; source: number }[];
    practice?: CreatorPracticeValue[];
    scenes?: CreatorSceneValue[];
};

export type CreatorDialogueEffects = {
    source: number;
    continuation_prompt?: true;
    notes: { id: string; title: string; phrase: string }[];
    stats: {
        id: string;
        name: string;
        previous: number;
        value: number;
        phrase: string;
    }[];
    ending?: CreatorEndingValue;
    input_kind?: (typeof inputKinds)[number];
    gameplay?: CreatorGameplay[];
    scenes?: CreatorSceneValue[];
};

function object(value: unknown): value is Record<string, unknown> {
    return typeof value === "object" && value !== null && !Array.isArray(value);
}
function source(value: unknown): value is number {
    return (
        typeof value === "number" && Number.isSafeInteger(value) && value > 0
    );
}
function strings(value: Record<string, unknown>, keys: string[]) {
    return keys.every((key) => typeof value[key] === "string");
}
function integers(value: Record<string, unknown>, keys: string[]) {
    return keys.every((key) => Number.isSafeInteger(value[key]));
}
function validPlaceOffer(value: unknown) {
    return object(value) && strings(value, ["group", "holder"]) &&
        Number.isSafeInteger(value.capacity) && typeof value.agreed === "boolean" &&
        (value.individual === undefined || typeof value.individual === "boolean") &&
        typeof value.returned === "boolean" &&
        (value.public_source == null || source(value.public_source)) &&
        ["condition", "volunteer", "member_reply", "assigned_to"].every(
            key => value[key] == null || typeof value[key] === "string");
}
function validEnding(value: unknown): value is CreatorEndingValue {
    return (
        object(value) &&
        strings(value, ["id", "title", "epilogue"]) &&
        source(value.source)
    );
}
function validScene(value: unknown): value is CreatorSceneValue {
    return (
        object(value) &&
        strings(value, ["id", "title", "text"]) &&
        (value.image_id === undefined || typeof value.image_id === "string") &&
        source(value.source)
    );
}

function optionalList(
    value: unknown,
    valid: (row: unknown) => boolean,
): boolean {
    return value === undefined || (Array.isArray(value) && value.every(valid));
}

function validGoal(value: unknown): boolean {
    return (
        object(value) &&
        strings(value, ["title"]) &&
        goalStatuses.some((status) => status === value.status) &&
        source(value.source)
    );
}

function validPractice(value: unknown): boolean {
    return (
        object(value) &&
        strings(value, ["name", "teacher", "teacher_id"]) &&
        (value.purpose === undefined || typeof value.purpose === "string") &&
        source(value.source) &&
        Array.isArray(value.activities) &&
        value.activities.every(
            (activity) =>
                object(activity) &&
                activityKinds.some((kind) => kind === activity.kind) &&
                strings(activity, ["actor", "actor_id", "purpose"]) &&
                source(activity.source),
        )
    );
}

function validAdvancement(value: unknown): boolean {
    if (!object(value)) return false;
    return (
        ["level", "xp_per_level"].every(
            (key) => Number.isSafeInteger(value[key]) && Number(value[key]) > 0,
        ) &&
        ["xp", "rank"].every(
            (key) =>
                Number.isSafeInteger(value[key]) && Number(value[key]) >= 0,
        ) &&
        strings(value, [
            "assessment",
            "ability",
            "instructor",
            "effort_stat",
            "assignment_place",
            "invitation",
        ]) &&
        [
            "assessment_source",
            "training_source",
            "performance_source",
            "invitation_source",
            "last_source",
        ].every((key) => value[key] === undefined || source(value[key])) &&
        (value.last_change === undefined ||
            typeof value.last_change === "string") &&
        (value.invitation_answer === undefined ||
            value.invitation_answer === "accepted" ||
            value.invitation_answer === "declined")
    );
}

export function parseCreatorState(value: unknown): CreatorState | undefined {
    if (value === undefined) return undefined;
    if (
        !object(value) ||
        typeof value.turns !== "number" ||
        !Number.isSafeInteger(value.turns) ||
        value.turns < 0 ||
        value.turns > 65535 ||
        !Array.isArray(value.notes) ||
        value.notes.length > 12 ||
        !value.notes.every(
            (note) =>
                object(note) &&
                strings(note, ["id", "title", "note"]) &&
                source(note.source),
        ) ||
        !Array.isArray(value.stats) ||
        value.stats.length > 7 ||
        !value.stats.every(
            (stat) =>
                object(stat) &&
                strings(stat, ["id", "name", "unit"]) &&
                integers(stat, ["min", "max", "value"]) &&
                (stat.source === undefined || source(stat.source)),
        ) ||
        (value.ending !== undefined && !validEnding(value.ending)) ||
        (value.advancement !== undefined &&
            !validAdvancement(value.advancement)) ||
        (value.follow_on !== undefined && !validFollowOn(value.follow_on)) ||
        (value.watch !== undefined && !validWatch(value.watch)) ||
        !optionalList(
            value.agreements,
            (agreement) =>
                object(agreement) &&
                source(agreement.id) &&
                strings(agreement, ["partner", "terms"]) &&
                [agreement.partner_id, agreement.promisor_id].every(
                    (id) => id === undefined || (typeof id === "string" && id.length > 0),
                ) &&
                agreementStatuses.some(
                    (status) => status === agreement.status,
                ) &&
                source(agreement.source),
        ) ||
        (value.direction !== undefined && !validDirection(value.direction)) ||
        (value.goal !== undefined && !validGoal(value.goal)) ||
        !optionalList(
            value.custody,
            (item) =>
                object(item) &&
                strings(item, ["name", "holder", "allocation"]) &&
                source(item.source),
        ) ||
        !optionalList(
            value.work,
            (item) =>
                object(item) &&
                strings(item, ["name", "condition"]) &&
                source(item.source),
        ) ||
        !optionalList(value.scenes, validScene) ||
        !optionalList(value.practice, validPractice)
    )
        throw new Error("The accepted play rules state could not be read.");
    return value as CreatorState;
}

function validDirection(value: unknown): boolean {
    return object(value) && strings(value, ["decision", "next"]) &&
        (value.source === 0 || source(value.source)) && object(value.partners) &&
        Object.values(value.partners).every(p => object(p) &&
            strings(p, ["terms", "location", "home"]) && source(p.source) &&
            ["companion", "visiting", "stationary", "finished"].includes(String(p.role)));
}

function validFollowOn(value: unknown): boolean {
    return object(value) &&
        strings(value, ["name", "object", "keeper", "holder", "next"]) &&
        source(value.source) && typeof value.completed === "boolean" &&
        ["obligation", "approach", "finding"].every(
            (key) => value[key] === undefined || typeof value[key] === "string",
        ) &&
        ["terms_source", "history_source", "finding_source"].every(
            (key) => value[key] === undefined || source(value[key]),
        );
}

function validWatch(value: unknown): boolean {
    return object(value) &&
        strings(value, ["name", "authority", "keeper", "responsibility", "prior_condition", "next", "waiting"]) &&
        ["offered", "declined", "assigned", "proposed", "approved", "completed"].some((s) => value.stage === s) &&
        ["source", "offer_source", "responsibility_source", "finding_source"].every((k) => source(value[k])) &&
        ["proposed", "worker", "outcome", "terms", "required_reader", "checked_by"].every((k) => value[k] === undefined || typeof value[k] === "string") &&
        ["proposal_source", "approval_source", "check_source", "terms_source"].every((k) => value[k] === undefined || source(value[k]));
}

export function parseCreatorEffects(
    value: unknown,
): CreatorDialogueEffects | undefined {
    if (value === undefined) return undefined;
    if (
        !object(value) ||
        !source(value.source) ||
        (value.continuation_prompt !== undefined &&
            (value.continuation_prompt !== true ||
                value.ending === undefined)) ||
        !Array.isArray(value.notes) ||
        value.notes.length > 3 ||
        !value.notes.every(
            (note) => object(note) && strings(note, ["id", "title", "phrase"]),
        ) ||
        !Array.isArray(value.stats) ||
        value.stats.length > 7 ||
        !value.stats.every(
            (stat) =>
                object(stat) &&
                strings(stat, ["id", "name", "phrase"]) &&
                integers(stat, ["previous", "value"]),
        ) ||
        (value.ending !== undefined &&
            (!validEnding(value.ending) ||
                value.ending.source !== value.source)) ||
        (value.input_kind !== undefined &&
            !inputKinds.some((kind) => kind === value.input_kind)) ||
        !optionalList(
            value.gameplay,
            (entry) =>
                object(entry) &&
                gameplayKinds.some((kind) => kind === entry.kind) &&
                strings(entry, ["title", "detail"]) &&
                source(entry.source) &&
                optionalList(
                    entry.event_witnesses,
                    (name) => typeof name === "string" && name.length > 0,
                ) &&
                optionalList(entry.event_witness_ids, (id) => typeof id === "string" && id.length > 0) &&
                (entry.custody_source === undefined ||
                    (entry.title === "Known custody" && source(entry.custody_source) &&
                        source(entry.source) && entry.custody_source < entry.source)) &&
                (entry.heard_question_by === undefined ||
                    (typeof entry.heard_question_by === "string" && entry.heard_question_by.length > 0 &&
                        object(entry.division) && entry.division.step === "carry")) &&
                (entry.agreement === undefined || source(entry.agreement)) &&
                (entry.division === undefined || (object(entry.division) &&
                    strings(entry.division, ["step","speaker","answer","helper","helper_task","player_task"]) &&
                    (entry.division.source === undefined || source(entry.division.source)) &&
                    (entry.division.recipient == null || typeof entry.division.recipient === "string") &&
                    (entry.division.relay === undefined || (object(entry.division.relay) &&
                        strings(entry.division.relay, ["issuer", "recipient", "subject", "report"]) &&
                        (entry.division.relay.delivery === undefined || source(entry.division.relay.delivery)) &&
                        (entry.division.relay.inspection_part === undefined || typeof entry.division.relay.inspection_part === "string") &&
                        (entry.division.relay.finding === undefined || typeof entry.division.relay.finding === "string") &&
                        (entry.division.relay.place_offer == null || validPlaceOffer(entry.division.relay.place_offer)))))) &&
                (entry.testimony === undefined || (object(entry.testimony) &&
                    strings(entry.testimony, ["observer","place","evidence","reaction"]) &&
                    Array.isArray(entry.testimony.listeners) && entry.testimony.listeners.every(id => typeof id === "string"))) &&
                (entry.conduct === undefined ||
                    (object(entry.conduct) &&
                        strings(entry.conduct, ["observer", "kind"]) &&
                        source(entry.conduct.basis) &&
                        (entry.conduct.account === undefined ||
                            source(entry.conduct.account)))) &&
                (entry.handoff === undefined ||
                    (object(entry.handoff) &&
                        strings(entry.handoff, [
                            "supplier",
                            "recipient",
                            "job",
                        ]) &&
                        source(entry.handoff.work) &&
                        source(entry.handoff.signed) &&
                        source(entry.handoff.delivered) &&
                        (entry.handoff.action === undefined ||
                            typeof entry.handoff.action === "string"))) &&
                (entry.practical === undefined ||
                    (object(entry.practical) &&
                        strings(entry.practical, [
                            "tool",
                            "target",
                            "operation",
                            "limit",
                        ]))) &&
                (entry.trust === undefined ||
                    (object(entry.trust) &&
                        strings(entry.trust, ["kind", "observer"]) &&
                        (entry.trust.basis === undefined ||
                            source(entry.trust.basis)))),
        ) ||
        !optionalList(value.scenes, validScene)
    )
        throw new Error("The accepted play rules effects could not be read.");
    return value as CreatorDialogueEffects;
}
