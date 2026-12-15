export const castRoles = [
    "lead",
    "supporting",
    "third",
    "fourth",
    "fifth",
    "sixth",
] as const;
export type CreatorRole = (typeof castRoles)[number];
const validRole = (value: unknown): value is CreatorRole =>
    castRoles.some((role) => role === value);
export type CreatorKeyword = {
    opening_id?: string;
    id: string;
    title: string;
    phrases: string[];
    note: string;
};

export type PracticalObject = {
    name: string;
    affordances: string[];
    place?: string;
    keeper?: CreatorRole;
    cost_stat?: string;
};
export type FieldEquipment = {
    name: string;
    mode: "visual" | "sound" | "contact" | "count";
    limit: string;
    place?: string;
    cost_stat?: string;
    reads_stat?: string;
};
export type CreatorActionCheck = {
    required_credit?: string;
    trust_witness?: CreatorRole;
    required_comparison?: "any" | "inconclusive" | "difference" | "unchanged";
    required_finding?: string;
    field_study?: {
        observable: string;
        limit: string;
        finding: string;
        response_channel?: string;
    };
    promise?: string;
    speaker?: CreatorRole;
    condition?: CreatorEndingCondition;
    success: string;
    refusal: string;
};
export type CreatorStatChange = {
    id: string;
    phrase: string;
    delta: number;
    action?: CreatorActionCheck;
};

export type CreatorStat = {
    id: string;
    name: string;
    min: number;
    max: number;
    initial: number;
    unit: string;
    changes: CreatorStatChange[];
};

export type CreatorEndingOperator = "at_least" | "at_most" | "equals";
export type CreatorEndingCondition = {
    stat: string;
    operator: CreatorEndingOperator;
    value: number;
};

export const endingDecisions = {
    witness_signs: "A witness signs the account",
    witness_keeps_private: "A witness agrees to keep the account private",
} as const;

export type CreatorEnding = {
    decision?: keyof typeof endingDecisions;
    id: string;
    title: string;
    epilogue: string;
    min_turns: number;
    phrase: string;
    condition?: CreatorEndingCondition;
    hint?: string;
};

export type CreatorAlternateOpening = {
    id: string;
    title: string;
    opening: string;
    image_id?: string;
};

export type CreatorScene = {
    id: string;
    title: string;
    text: string;
    condition: CreatorEndingCondition;
    image_id?: string;
};

export type CreatorSpeakerAgenda = {
    want?: string;
    stakes?: string;
    voice_examples?: string[];
};
export type CreatorSpeakerAgendas = Partial<
    Record<CreatorRole, CreatorSpeakerAgenda>
>;

export type CreatorKeeperLoan = {
    keeper: CreatorRole;
    resource: string;
    repair: string;
    use_on: string;
};

export type AdvancementRule = {
    beneficiary?: CreatorRole;
    evidence_objects?: string[];
    assessment: string;
    evidence: string;
    instructor: CreatorRole;
    award_stat: string;
    marks: number;
    xp: number;
    xp_per_level: number;
    ability: string;
    effort_stat: string;
    assignment_place: string;
    result: string;
    invitation: string;
};

export type FollowOnRule = {
    name: string;
    keeper: CreatorRole;
    object: string;
    place: string;
    problem: string;
    evidence: string;
    limit: string;
    independent_result: string;
    supervised_result: string;
    xp: number;
};

export type LaterAssignmentRule = {
    name: string;
    crew: CreatorRole[];
    authority: CreatorRole;
    place: string;
    problem: string;
    evidence: string;
    limit: string;
    released_consequence: string;
    held_consequence: string;
    xp: number;
};

export type CreatorRules = {
    timed_arrival_v1?: { actor: CreatorRole; at: number; destination: string };
    timed_arrival_v2?: CreatorRules["timed_arrival_v1"];
    later_assignments?: LaterAssignmentRule[];
    follow_on?: FollowOnRule;
    advancement?: AdvancementRule;
    practical_objects?: PracticalObject[];
    field_equipment?: FieldEquipment[];
    keyword_book: CreatorKeyword[];
    stats: CreatorStat[];
    endings: CreatorEnding[];
    alternate_openings?: CreatorAlternateOpening[];
    scenes?: CreatorScene[];
    speaker_agendas?: CreatorSpeakerAgendas;
    keeper_loan?: CreatorKeeperLoan;
};

export const emptyCreatorRules: CreatorRules = {
    keyword_book: [],
    stats: [],
    endings: [],
};

function object(value: unknown): value is Record<string, unknown> {
    return typeof value === "object" && value !== null && !Array.isArray(value);
}

function textFields(value: Record<string, unknown>, names: string[]) {
    return names.every((name) => typeof value[name] === "string");
}

function integers(value: Record<string, unknown>, names: string[]) {
    return names.every((name) => Number.isSafeInteger(value[name]));
}

export const creatorEndingOperators = [
    ["at_least", "At least"],
    ["at_most", "At most"],
    ["equals", "Exactly"],
] as const;

function isCondition(value: unknown): value is CreatorEndingCondition {
    return (
        object(value) &&
        typeof value.stat === "string" &&
        Number.isSafeInteger(value.value) &&
        creatorEndingOperators.some(([operator]) => operator === value.operator)
    );
}

function optionalString(value: unknown) {
    return value === undefined || typeof value === "string";
}

function optionalAgenda(value: unknown) {
    return (
        value === undefined ||
        (object(value) &&
            optionalString(value.want) &&
            optionalString(value.stakes) &&
            (value.voice_examples === undefined ||
                (Array.isArray(value.voice_examples) &&
                    value.voice_examples.length <= 3 &&
                    value.voice_examples.every(
                        (example) => typeof example === "string",
                    ))))
    );
}

export function isCreatorRulesShape(value: unknown): value is CreatorRules {
    return (
        object(value) &&
        (value.later_assignments === undefined ||
            (Array.isArray(value.later_assignments) && value.later_assignments.length <= 8 &&
            value.later_assignments.every(job => object(job) && validRole(job.authority) &&
                Array.isArray(job.crew) && job.crew.every(validRole) && integers(job, ["xp"]) &&
                textFields(job, ["name", "place", "problem", "evidence", "limit", "released_consequence", "held_consequence"])))) &&
        (value.follow_on === undefined ||
            (object(value.follow_on) && validRole(value.follow_on.keeper) &&
                textFields(value.follow_on, ["name", "object", "place", "problem", "evidence", "limit", "independent_result", "supervised_result"]) &&
                integers(value.follow_on, ["xp"]))) &&
        (value.advancement === undefined ||
            (object(value.advancement) &&
                validRole(value.advancement.instructor) &&
                (value.advancement.beneficiary === undefined ||
                    validRole(value.advancement.beneficiary)) &&
                (value.advancement.evidence_objects === undefined ||
                    (Array.isArray(value.advancement.evidence_objects) &&
                        value.advancement.evidence_objects.every(
                            (name) => typeof name === "string",
                        ))) &&
                textFields(value.advancement, [
                    "assessment",
                    "evidence",
                    "award_stat",
                    "ability",
                    "effort_stat",
                    "assignment_place",
                    "result",
                    "invitation",
                ]) &&
                integers(value.advancement, [
                    "marks",
                    "xp",
                    "xp_per_level",
                ]))) &&
        (value.practical_objects === undefined ||
            (Array.isArray(value.practical_objects) &&
                value.practical_objects.every(
                    (tool) =>
                        object(tool) &&
                        typeof tool.name === "string" &&
                        Array.isArray(tool.affordances) &&
                        tool.affordances.every(
                            (item) => typeof item === "string",
                        ) &&
                        optionalString(tool.place) &&
                        optionalString(tool.cost_stat) &&
                        (tool.keeper === undefined || validRole(tool.keeper)),
                ))) &&
        (value.field_equipment === undefined ||
            (Array.isArray(value.field_equipment) &&
                value.field_equipment.every(
                    (item) =>
                        object(item) &&
                        textFields(item, ["name", "mode", "limit"]) &&
                        ["visual", "sound", "contact", "count"].includes(
                            String(item.mode),
                        ) &&
                        optionalString(item.place) &&
                        optionalString(item.cost_stat) &&
                        optionalString(item.reads_stat),
                ))) &&
        Array.isArray(value.keyword_book) &&
        value.keyword_book.every(
            (note) =>
                object(note) &&
                textFields(note, ["id", "title", "note"]) &&
                optionalString(note.opening_id) &&
                Array.isArray(note.phrases) &&
                note.phrases.every((phrase) => typeof phrase === "string"),
        ) &&
        Array.isArray(value.stats) &&
        value.stats.every(
            (stat) =>
                object(stat) &&
                textFields(stat, ["id", "name", "unit"]) &&
                integers(stat, ["min", "max", "initial"]) &&
                Array.isArray(stat.changes) &&
                stat.changes.every(
                    (change) =>
                        object(change) &&
                        textFields(change, ["id", "phrase"]) &&
                        integers(change, ["delta"]) &&
                        (change.action === undefined ||
                            (object(change.action) &&
                                textFields(change.action, [
                                    "success",
                                    "refusal",
                                ]) &&
                                (change.action.speaker === undefined ||
                                    validRole(change.action.speaker)) &&
                                optionalString(change.action.required_credit) &&
                                (change.action.trust_witness === undefined ||
                                    validRole(change.action.trust_witness)) &&
                                (change.action.field_study === undefined ||
                                    (object(change.action.field_study) &&
                                        textFields(change.action.field_study, [
                                            "observable",
                                            "limit",
                                            "finding",
                                        ]))) &&
                                (change.action.required_finding === undefined ||
                                    typeof change.action.required_finding ===
                                        "string") &&
                                (change.action.required_comparison ===
                                    undefined ||
                                    [
                                        "any",
                                        "inconclusive",
                                        "difference",
                                        "unchanged",
                                    ].includes(
                                        String(
                                            change.action.required_comparison,
                                        ),
                                    )) &&
                                (change.action.condition === undefined ||
                                    isCondition(change.action.condition)))),
                ),
        ) &&
        Array.isArray(value.endings) &&
        value.endings.every(
            (ending) =>
                object(ending) &&
                textFields(ending, ["id", "title", "epilogue", "phrase"]) &&
                integers(ending, ["min_turns"]) &&
                optionalString(ending.hint) &&
                (ending.decision === undefined || ending.decision === "witness_signs" ||
                    ending.decision === "witness_keeps_private") &&
                (ending.condition === undefined ||
                    isCondition(ending.condition)),
        ) &&
        (value.alternate_openings === undefined ||
            (Array.isArray(value.alternate_openings) &&
                value.alternate_openings.every(
                    (opening) =>
                        object(opening) &&
                        textFields(opening, ["id", "title", "opening"]) &&
                        optionalString(opening.image_id),
                ))) &&
        (value.scenes === undefined ||
            (Array.isArray(value.scenes) &&
                value.scenes.every(
                    (scene) =>
                        object(scene) &&
                        textFields(scene, ["id", "title", "text"]) &&
                        isCondition(scene.condition) &&
                        optionalString(scene.image_id),
                ))) &&
        (value.speaker_agendas === undefined ||
            (object(value.speaker_agendas) &&
                castRoles.every((role) =>
                    optionalAgenda(
                        (value.speaker_agendas as Record<string, unknown>)[
                            role
                        ],
                    ),
                ))) &&
        (value.timed_arrival_v1 === undefined ||
            (object(value.timed_arrival_v1) &&
                validRole(value.timed_arrival_v1.actor) &&
                integers(value.timed_arrival_v1, ["at"]) &&
                textFields(value.timed_arrival_v1, ["destination"]))) &&
        (value.timed_arrival_v2 === undefined ||
            (value.timed_arrival_v1 === undefined &&
                object(value.timed_arrival_v2) &&
                validRole(value.timed_arrival_v2.actor) &&
                integers(value.timed_arrival_v2, ["at"]) &&
                textFields(value.timed_arrival_v2, ["destination"]))) &&
        (value.keeper_loan === undefined ||
            (object(value.keeper_loan) &&
                validRole(value.keeper_loan.keeper) &&
                textFields(value.keeper_loan, [
                    "resource",
                    "repair",
                    "use_on",
                ])))
    );
}

const singleLine = /^[^\p{Cc}\u2028\u2029\u202a-\u202e\u2066-\u2069]*$/u;
const bytes = (text: string) => new TextEncoder().encode(text).length;
const words = (text: string) =>
    text.match(/[\p{L}\p{N}]+/gu)?.map((word) => word.toLowerCase()) ?? [];
const line = (text: string) => text.replace(/\s+/gu, " ").trim();
const ruleId = /^[a-zA-Z0-9_-]{1,32}$/;

export function creatorRuleImageIds(rules: CreatorRules | undefined) {
    return [
        ...(rules?.alternate_openings ?? []),
        ...(rules?.scenes ?? []),
    ].flatMap(({ image_id }) => (image_id === undefined ? [] : [image_id]));
}

export function requiredCastSize(rules?: CreatorRules) {
    const roles = [
        ...castRoles.filter((role) => rules?.speaker_agendas?.[role]),
        rules?.keeper_loan?.keeper,
        (rules?.timed_arrival_v2 ?? rules?.timed_arrival_v1)?.actor,
        rules?.follow_on?.keeper,
        ...(rules?.later_assignments ?? []).flatMap(job => job.crew),
        rules?.advancement?.instructor,
        rules?.advancement?.beneficiary,
        ...(rules?.practical_objects ?? []).map((tool) => tool.keeper),
        ...(rules?.stats.flatMap((stat) =>
            stat.changes.flatMap((change) => [
                change.action?.speaker,
                change.action?.trust_witness,
            ]),
        ) ?? []),
    ];
    return Math.max(
        1,
        ...roles.map((role) => (role ? castRoles.indexOf(role) + 1 : 1)),
    );
}

export function rulesRequireSupportingCharacter(rules?: CreatorRules) {
    return requiredCastSize(rules) > 1;
}

function checkText(
    text: string,
    label: string,
    length: number,
    maxBytes: number,
    optional = false,
) {
    if (
        (!optional && !text) ||
        !singleLine.test(text) ||
        [...text].length > length ||
        bytes(text) > maxBytes
    ) {
        throw new Error(`Enter ${label} within its ${length}-character limit.`);
    }
    return text;
}

function checkPhrase(text: string) {
    if (words(text).length === 0)
        throw new Error("Enter a trigger with at least one word or number.");
    return checkText(text, "a trigger phrase", 48, 100);
}

function normalizeAgenda(
    agenda?: CreatorSpeakerAgenda,
): CreatorSpeakerAgenda | undefined {
    const want = line(agenda?.want ?? "");
    const stakes = line(agenda?.stakes ?? "");
    const voice_examples = (agenda?.voice_examples ?? [])
        .map(line)
        .filter(Boolean)
        .map((example) => checkText(example, "an example line", 120, 320));
    if (!want && !stakes && !voice_examples.length) return undefined;
    return {
        ...(voice_examples.length ? { voice_examples } : {}),
        ...(want
            ? { want: checkText(want, "what the character wants", 160, 320) }
            : {}),
        ...(stakes
            ? { stakes: checkText(stakes, "what is at stake", 160, 320) }
            : {}),
    };
}

function checkLoanLabel(value: string, label: string) {
    const name = checkText(line(value), label, 48, 100);
    if (!words(name).length)
        throw new Error(
            `Use a name with at least one word or number for ${label}.`,
        );
    return name;
}

function loanObjectKey(label: string) {
    const word = words(label).at(-1) ?? "";
    return bytes(word) > 4 && !word.endsWith("ss")
        ? word.replace(/s$/, "")
        : word;
}

export class DuplicateStatNameError extends Error {
    constructor(readonly statId: string) {
        super("Give each stat a different name.");
    }
}

export function normalizeCreatorRules(
    rules: CreatorRules | undefined,
): CreatorRules | undefined {
    if (rules === undefined) return undefined;
    if (!isCreatorRulesShape(rules))
        throw new Error("The play rules could not be read.");
    const alternateOpenings = rules.alternate_openings ?? [];
    const statScenes = rules.scenes ?? [];
    const roles = castRoles.map(
        (role) =>
            [role, normalizeAgenda(rules.speaker_agendas?.[role])] as const,
    );
    const active = roles.filter(([, value]) => value);
    const speaker_agendas = active.length
        ? Object.fromEntries(active)
        : undefined;
    const arrival = rules.timed_arrival_v2 ?? rules.timed_arrival_v1;
    if (arrival && (arrival.at < 1 || arrival.at > 65_535))
        throw new Error("Choose a story tick from 1 to 65,535 for the arrival.");
    const timedArrival = arrival && {
        actor: arrival.actor,
        at: arrival.at,
        destination: checkText(
            line(arrival.destination),
            "the arrival place",
            64,
            256,
        ),
    };
    const loan = rules.keeper_loan;
    const keeper_loan = loan && {
        keeper: loan.keeper,
        resource: checkLoanLabel(loan.resource, "the loaned support"),
        repair: checkLoanLabel(loan.repair, "the required repair"),
        use_on: checkLoanLabel(loan.use_on, "the object that needs support"),
    };
    if (keeper_loan) {
        const resource = loanObjectKey(keeper_loan.resource);
        if (
            resource === loanObjectKey(keeper_loan.repair) ||
            resource === loanObjectKey(keeper_loan.use_on)
        )
            throw new Error(
                "End the loaned support's name with a different noun from the repair and target.",
            );
    }
    if (
        rules.keyword_book.length > 12 ||
        rules.stats.length > 7 ||
        rules.endings.length > 6
    )
        throw new Error("Use up to 12 keyword notes, 7 stats, and 6 endings.");
    if (alternateOpenings.length > 4 || statScenes.length > 6)
        throw new Error(
            "Use up to four alternate openings and six stat scenes.",
        );
    if (
        !rules.keyword_book.length &&
        !rules.stats.length &&
        !rules.endings.length &&
        !alternateOpenings.length &&
        !statScenes.length &&
        !speaker_agendas &&
        !keeper_loan &&
        !timedArrival &&
        !rules.practical_objects?.length &&
        !rules.field_equipment?.length &&
        !rules.advancement &&
        !rules.follow_on && !rules.later_assignments?.length
    )
        return undefined;

    const ids = new Set<string>();
    function checkId(id: string) {
        if (!ruleId.test(id) || ids.has(id))
            throw new Error("Two play rules share the same ID.");
        ids.add(id);
        return id;
    }
    const keyword_book = rules.keyword_book.map((note) => {
        if (
            note.opening_id &&
            !alternateOpenings.some((opening) => opening.id === note.opening_id)
        )
            throw new Error(
                `Choose an existing opening for the keyword note “${note.title}”.`,
            );
        const phrases = note.phrases.map(line).filter(Boolean).map(checkPhrase);
        if (phrases.length < 1 || phrases.length > 4)
            throw new Error(
                "Give each keyword note one to four trigger phrases.",
            );
        return {
            id: checkId(note.id),
            ...(note.opening_id === undefined
                ? {}
                : { opening_id: note.opening_id }),
            title: checkText(line(note.title), "a note title", 40, 120),
            phrases,
            note: checkText(line(note.note), "the keyword response", 240, 240),
        };
    });
    const names = new Set<string>();
    const checkedPhrases = new Set<string>();
    const stats = rules.stats.map((stat) => {
        const name = checkText(line(stat.name), "a stat name", 20, 80);
        if (names.has(name.toLowerCase()))
            throw new DuplicateStatNameError(stat.id);
        names.add(name.toLowerCase());
        if (
            stat.min < -99_999 ||
            stat.max > 99_999 ||
            stat.min >= stat.max ||
            stat.initial < stat.min ||
            stat.initial > stat.max
        )
            throw new Error(
                `Choose bounds and a starting value within those bounds for ${name}.`,
            );
        if (stat.changes.length > 6)
            throw new Error(`Use up to six change rules for ${name}.`);
        const triggers = new Set<string>();
        const changes = stat.changes.map((change) => {
            const phrase = checkPhrase(line(change.phrase));
            const key = words(phrase).join(" ");
            if (triggers.has(key))
                throw new Error(
                    `Use a different trigger phrase for each ${name} change.`,
                );
            triggers.add(key);
            if (
                (!change.action?.field_study && change.delta === 0) ||
                Math.abs(change.delta) > 99_999
            )
                throw new Error(
                    `Use an amount between -99,999 and 99,999 for ${name}. A field experiment can leave the stat unchanged.`,
                );
            let action: CreatorActionCheck | undefined;
            if (change.action) {
                const key = words(phrase)
                    .filter((word) => !["a", "an", "the"].includes(word))
                    .join(" ");
                if (!key || checkedPhrases.has(key))
                    throw new Error(
                        "Give each checked action a different phrase.",
                    );
                checkedPhrases.add(key);
                if (
                    change.action.required_finding &&
                    !rules.stats.some((s) =>
                        s.changes.some(
                            (c) =>
                                c.id !== change.id &&
                                c.id === change.action?.required_finding &&
                                c.action?.field_study,
                        ),
                    )
                ) {
                    throw new Error(
                        "Choose a different field experiment as the witness's required finding.",
                    );
                }
                if (
                    change.action.trust_witness &&
                    (!change.action.speaker ||
                        change.action.trust_witness === change.action.speaker)
                )
                    throw Error(
                        "Choose a decision maker and a different person to stand witness.",
                    );
                const credit = change.action.required_credit;
                if (
                    credit &&
                    credit !== "work:any" &&
                    (!change.action.speaker ||
                        !(
                            rules.stats.some((s) =>
                                s.changes.some(
                                    (c) =>
                                        c.id !== change.id &&
                                        (c.id === credit ||
                                            "named:" + c.id === credit) &&
                                        c.action,
                                ),
                            ) ||
                            (rules.practical_objects ?? []).some(
                                (tool) =>
                                    credit === "object:" + line(tool.name),
                            ) ||
                            (credit === "loan:return" && rules.keeper_loan)
                        ))
                )
                    throw Error(
                        "Choose a decision maker and prior work they can witness.",
                    );
                const condition = change.action.condition;
                if (
                    condition &&
                    !rules.stats.some(
                        (stat) =>
                            stat.id === condition.stat &&
                            stat.min <= condition.value &&
                            stat.max >= condition.value,
                    )
                )
                    throw new Error(
                        "Choose an existing stat and threshold for the action.",
                    );
                action = {
                    ...(credit && { required_credit: credit }),
                    ...(change.action.required_comparison && {
                        required_comparison: change.action.required_comparison,
                    }),
                    ...(change.action.required_finding && {
                        required_finding: change.action.required_finding,
                    }),
                    ...(change.action.field_study && {
                        field_study: {
                            ...(change.action.field_study.response_channel?.trim() && {
                                response_channel: checkText(
                                    line(
                                        change.action.field_study
                                            .response_channel,
                                    ),
                                    "the response channel",
                                    50,
                                    80,
                                ),
                            }),
                            observable: checkText(
                                line(change.action.field_study.observable),
                                "the observable",
                                50,
                                80,
                            ),
                            limit: checkText(
                                line(change.action.field_study.limit),
                                "the limit of the evidence",
                                180,
                                320,
                            ),
                            finding: checkText(
                                line(change.action.field_study.finding),
                                "the witnessed finding",
                                180,
                                320,
                            ),
                        },
                    }),
                    ...(change.action.promise?.trim() && {
                        promise: checkText(
                            line(change.action.promise),
                            "the character’s promise",
                            200,
                            320,
                        ),
                    }),
                    ...(change.action.trust_witness && {
                        trust_witness: change.action.trust_witness,
                    }),
                    ...(change.action.speaker && {
                        speaker: change.action.speaker,
                    }),
                    ...(condition && { condition }),
                    success: checkText(
                        line(change.action.success),
                        "the successful response",
                        240,
                        360,
                    ),
                    refusal: checkText(
                        line(change.action.refusal),
                        "the blocked response",
                        240,
                        360,
                    ),
                };
            }
            return {
                id: checkId(change.id),
                phrase,
                delta: change.delta,
                ...(action && { action }),
            };
        });
        return {
            id: checkId(stat.id),
            name,
            min: stat.min,
            max: stat.max,
            initial: stat.initial,
            unit: checkText(line(stat.unit), "a stat unit", 6, 24, true),
            changes,
        };
    });
    function checkCondition(
        { stat, operator, value }: CreatorEndingCondition,
        title: string,
    ): CreatorEndingCondition {
        const definition = stats.find(({ id }) => id === stat);
        if (!definition || value < definition.min || value > definition.max)
            throw new Error(
                `Choose a stat and a threshold within its bounds for ${title}.`,
            );
        return { stat, operator, value };
    }
    function imageReference(imageId: string | undefined) {
        if (imageId === undefined) return {};
        if (!ruleId.test(imageId))
            throw new Error("Choose an image from this title.");
        return { image_id: imageId };
    }
    const endings = rules.endings.map((ending) => {
        const title = checkText(line(ending.title), "an ending title", 40, 120);
        const phrase = line(ending.phrase);
        if (ending.decision && phrase)
            throw new Error(`Use either a witnessed decision or a trigger phrase for ${title}.`);
        if (!phrase && !ending.condition && !ending.decision)
            throw new Error(
                `Give ${title} a witnessed decision, trigger phrase or stat condition.`,
            );
        if (ending.min_turns < 1 || ending.min_turns > 100)
            throw new Error(
                `Set ${title} to start checking after 1 to 100 accepted turns.`,
            );
        const hint = line(ending.hint ?? "");
        return {
            id: checkId(ending.id),
            title,
            epilogue: checkText(
                line(ending.epilogue),
                "the epilogue",
                400,
                512,
            ),
            min_turns: ending.min_turns,
            phrase: phrase ? checkPhrase(phrase) : phrase,
            ...(ending.decision ? { decision: ending.decision } : {}),
            ...(ending.condition
                ? { condition: checkCondition(ending.condition, title) }
                : {}),
            ...(hint
                ? { hint: checkText(hint, "an ending hint", 160, 320) }
                : {}),
        };
    });
    const alternate_openings = alternateOpenings.map((opening) => ({
        id: checkId(opening.id),
        title: checkText(line(opening.title), "an opening title", 40, 120),
        opening: checkText(
            line(opening.opening),
            "an alternate opening",
            400,
            512,
        ),
        ...imageReference(opening.image_id),
    }));
    const scenes = statScenes.map((scene) => {
        const title = checkText(line(scene.title), "a scene title", 40, 120);
        return {
            id: checkId(scene.id),
            title,
            text: checkText(line(scene.text), "the scene text", 400, 512),
            condition: checkCondition(scene.condition, title),
            ...imageReference(scene.image_id),
        };
    });
    const objectNames = new Set<string>();
    const practical_objects = (rules.practical_objects ?? []).map((tool) => {
        const name = checkText(line(tool.name), "an object name", 48, 80);
        const key = words(name).join(" ");
        if (!key || words(name).length > 6 || objectNames.has(key))
            throw Error(
                "Give each practical object a distinct name of up to six words.",
            );
        objectNames.add(key);
        const affordances = tool.affordances
            .map((a) => line(a))
            .filter(Boolean);
        const unique = new Set(affordances.map((a) => words(a).join(" ")));
        if (
            !affordances.length ||
            affordances.length > 6 ||
            unique.size !== affordances.length ||
            affordances.some((a) => !words(a).length || words(a).length > 4)
        )
            throw Error(
                "Give each practical object one to six distinct uses, with one to four words per use.",
            );
        affordances.forEach((a) => checkText(a, "a physical use", 32, 80));
        if (tool.cost_stat && !stats.some((s) => s.id === tool.cost_stat))
            throw Error("Choose an existing supply stat for the object.");
        return {
            name,
            affordances,
            ...(tool.place?.trim() && {
                place: checkText(
                    line(tool.place),
                    "the object location",
                    64,
                    256,
                ),
            }),
            ...(tool.keeper && { keeper: tool.keeper }),
            ...(tool.cost_stat && { cost_stat: tool.cost_stat }),
        };
    });
    if (practical_objects.length > 8)
        throw Error("Use up to eight practical objects.");
    const equipmentNames = new Set<string>();
    const field_equipment = (rules.field_equipment ?? []).map((tool) => {
        const name = checkText(line(tool.name), "an instrument name", 48, 80);
        const key = words(name).join(" ");
        if (!key || key.split(" ").length > 6 || equipmentNames.has(key))
            throw new Error(
                "Give each instrument a distinct name of up to six words.",
            );
        equipmentNames.add(key);
        if (
            tool.reads_stat &&
            (tool.mode !== "count" ||
                !stats.some((s) => s.id === tool.reads_stat))
        )
            throw new Error(
                "Choose a count-mode instrument and an existing readout stat.",
            );
        if (tool.cost_stat && !stats.some((s) => s.id === tool.cost_stat))
            throw new Error(
                "Choose an existing supply stat for the instrument.",
            );
        return {
            name,
            mode: tool.mode,
            limit: checkText(line(tool.limit), "the physical limit", 160, 280),
            ...(tool.place?.trim() && {
                place: checkText(
                    line(tool.place),
                    "the instrument location",
                    64,
                    256,
                ),
            }),
            ...(tool.reads_stat && { reads_stat: tool.reads_stat }),
            ...(tool.cost_stat && { cost_stat: tool.cost_stat }),
        };
    });
    if (field_equipment.length > 6)
        throw new Error("Use up to six field instruments.");
    const follow_on = rules.follow_on && { ...rules.follow_on };
    if (follow_on) {
        if (!rules.advancement) throw Error("Choose a course before adding a later assignment.");
        for (const key of ["name", "object", "place"] as const) {
            follow_on[key] = checkText(line(follow_on[key]), key, 60, 240);
        }
        for (const key of ["problem", "evidence", "limit", "independent_result", "supervised_result"] as const) {
            follow_on[key] = checkText(line(follow_on[key]), key.replaceAll("_", " "), 200, 640);
        }
        if (follow_on.xp < 1 || follow_on.xp > 1000) throw Error("Enter an award of 1–1000 XP.");
    }
    const later_assignments = (rules.later_assignments ?? []).map(job => ({...job, crew: [...job.crew]}));
    if (later_assignments.length > 8 || (later_assignments.length && !follow_on)) {
        throw Error("Publish the first assignment before adding up to eight later assignments.");
    }
    const assignmentNames = new Set(follow_on ? [follow_on.name.toLowerCase()] : []);
    for (const job of later_assignments) {
        for (const key of ["name", "place"] as const) job[key] = checkText(line(job[key]), "Assignment name or location", 60, 240);
        for (const key of ["problem", "evidence", "limit", "released_consequence", "held_consequence"] as const)
            job[key] = checkText(line(job[key]), "Assignment details", 200, 640);
        if (new Set(job.crew).size !== job.crew.length || !job.crew.includes(job.authority)) throw Error("Include the deciding authority in the assignment crew.");
        if (assignmentNames.has(job.name.toLowerCase())) throw Error("Give each assignment a different name.");
        assignmentNames.add(job.name.toLowerCase());
        if (!Number.isInteger(job.xp) || job.xp < 1 || job.xp > 1000) throw Error("Enter an award of 1–1000 XP.");
    }
    const advancement = rules.advancement && { ...rules.advancement };
    if (advancement) {
        for (const field of [
            "ability",
            "assessment",
            "assignment_place",
        ] as const) {
            advancement[field] = checkText(
                line(advancement[field]),
                field.replace("_", " "),
                60,
                240,
            );
        }
        for (const field of ["evidence", "result", "invitation"] as const) {
            advancement[field] = checkText(
                line(advancement[field]),
                field,
                200,
                600,
            );
        }
        const objects = new Set(
            [...practical_objects, ...field_equipment].map((tool) => tool.name),
        );
        if (advancement.beneficiary === advancement.instructor)
            throw new Error(
                "Choose a decision beneficiary other than the instructor.",
            );
        if (
            advancement.evidence_objects?.some((name) => !objects.has(name)) ||
            new Set(advancement.evidence_objects ?? []).size !==
                (advancement.evidence_objects?.length ?? 0)
        )
            throw new Error(
                "Choose assessment objects from the practical objects and field instruments in this title.",
            );
        if (!advancement.evidence_objects?.length)
            delete advancement.evidence_objects;
        const award = stats.find((s) => s.id === advancement.award_stat);
        const effort = stats.find((s) => s.id === advancement.effort_stat);
        if (
            !award ||
            !effort ||
            award.id === effort.id ||
            effort.initial <= effort.min
        )
            throw new Error(
                "Choose separate award and effort stats. Start with at least one effort to spend.",
            );
        if (
            advancement.marks < 1 ||
            advancement.marks > 100 ||
            award.initial + advancement.marks > award.max
        )
            throw new Error(
                "The assessment must award 1–100 marks within the stat's range.",
            );
        if (
            [advancement.xp, advancement.xp_per_level].some(
                (n) => n < 1 || n > 1000,
            )
        )
            throw new Error(
                "Choose 1–1000 XP for the award and level interval.",
            );
    }
    const result = {
        ...(follow_on ? { follow_on } : {}),
        ...(later_assignments.length ? { later_assignments } : {}),
        ...(advancement ? { advancement } : {}),
        ...(field_equipment.length ? { field_equipment } : {}),
        ...(practical_objects.length ? { practical_objects } : {}),
        keyword_book,
        stats,
        endings,
        ...(alternate_openings.length ? { alternate_openings } : {}),
        ...(scenes.length ? { scenes } : {}),
        ...(speaker_agendas ? { speaker_agendas } : {}),
        ...(keeper_loan ? { keeper_loan } : {}),
        ...(timedArrival ? (rules.timed_arrival_v2 ? { timed_arrival_v2: timedArrival } : { timed_arrival_v1: timedArrival }) : {}),
    };
    const extra = roles
        .map(([, role]) => role)
        .reduce((size, role) => {
            return (
                size +
                (role?.voice_examples?.length
                    ? bytes(JSON.stringify(role.voice_examples)) + 18
                    : 0)
            );
        }, 0);
    const studies = stats
        .flatMap((stat) => stat.changes)
        .filter((change) => change.action?.field_study).length;
    if (studies > 6)
        throw new Error("Use up to six field experiments across this title.");
    if (
        bytes(JSON.stringify(result)) >
        8192 +
            (follow_on ? 4096 : 0) + later_assignments.length * 4096 +
            extra +
            768 * studies +
            720 * field_equipment.length +
            680 * practical_objects.length
    )
        throw new Error("Shorten the play rules to fit within the title.");
    return result;
}

export function validateCreatorRules(value: unknown): value is CreatorRules {
    if (!isCreatorRulesShape(value)) return false;
    try {
        normalizeCreatorRules(value);
        return true;
    } catch {
        return false;
    }
}
