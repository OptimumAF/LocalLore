import { castRoles } from "./creator-rules";
import { useId, useState, type ReactNode } from "react";
import type { CreatorSceneImage } from "./creator-library";
import {
    creatorEndingOperators,
    endingDecisions,
    emptyCreatorRules,
    type AdvancementRule,
    type CreatorAlternateOpening,
    type CreatorEnding,
    type CreatorEndingCondition,
    type CreatorEndingOperator,
    type CreatorKeeperLoan,
    type CreatorKeyword,
    type CreatorRules,
    type CreatorScene,
    type CreatorSpeakerAgenda,
    type CreatorSpeakerAgendas,
    type CreatorStat,
    type DuplicateStatNameError,
} from "./creator-rules";

export const invalidStatNameId = "studio-stat-name-invalid";
const statNameErrorId = "studio-stat-name-error";

const newId = () => crypto.randomUUID().replaceAll("-", "");

function TextField({
    label,
    value,
    limit,
    rows,
    onChange,
}: {
    label: string;
    value: string;
    limit: number;
    rows?: number;
    onChange: (value: string) => void;
}) {
    return (
        <label>
            {label}
            {rows ? (
                <textarea
                    rows={rows}
                    maxLength={limit}
                    value={value}
                    onChange={(event) => onChange(event.target.value)}
                />
            ) : (
                <input
                    maxLength={limit}
                    value={value}
                    onChange={(event) => onChange(event.target.value)}
                />
            )}
        </label>
    );
}

function NumberField({
    label,
    value,
    onChange,
}: {
    label: string;
    value: number;
    onChange: (value: number) => void;
}) {
    return (
        <label>
            {label}
            <input
                type="number"
                step={1}
                defaultValue={value}
                onBlur={(event) => {
                    if (!Number.isSafeInteger(event.target.valueAsNumber))
                        event.target.value = String(value);
                }}
                onChange={(event) => {
                    const number = event.target.valueAsNumber;
                    if (Number.isSafeInteger(number)) onChange(number);
                }}
            />
        </label>
    );
}

function remove<T>(entries: T[], index: number) {
    return entries.filter((_, current) => current !== index);
}

function update<T>(entries: T[], index: number, fields: Partial<T>) {
    return entries.map((item, current) =>
        current === index ? { ...item, ...fields } : item,
    );
}

function raise<T>(entries: T[], index: number) {
    const above = entries[index - 1];
    return entries.map((item, current) => {
        if (current === index - 1) return entries[index];
        if (current === index) return above;
        return item;
    });
}

function RuleCard({
    heading,
    onRemove,
    onRaise,
    removeHelp,
    children,
}: {
    heading: string;
    onRemove: () => void;
    onRaise?: () => void;
    removeHelp?: string;
    children: ReactNode;
}) {
    const id = useId();
    return (
        <div className="creator-rule-card" role="group" aria-labelledby={id}>
            <header className="creator-rule-line">
                <h3 id={id}>{heading}</h3>
                <div>
                    {onRaise && (
                        <button
                            type="button"
                            className="creator-button"
                            onClick={onRaise}
                            aria-label={`Move up: ${heading}`}
                        >
                            Move up
                        </button>
                    )}
                    <button
                        type="button"
                        className="creator-button"
                        disabled={!!removeHelp}
                        aria-describedby={
                            removeHelp ? id + "-remove" : undefined
                        }
                        onClick={onRemove}
                        aria-label={`Remove ${heading}`}
                    >
                        Remove
                    </button>
                </div>
            </header>
            {removeHelp && (
                <p id={id + "-remove"} className="creator-field-help">
                    {removeHelp}
                </p>
            )}
            {children}
        </div>
    );
}

function conditionText(
    condition: CreatorEndingCondition,
    stats: CreatorStat[],
) {
    const stat = stats.find(({ id }) => id === condition.stat);
    if (!stat) return "Choose a stat for this gate.";
    const comparison = creatorEndingOperators
        .find(([operator]) => condition.operator === operator)?.[1]
        .toLowerCase();
    const unit = stat.unit ? " " + stat.unit : "";
    return (
        (stat.name || "Unnamed stat") +
        " is " +
        comparison +
        " " +
        condition.value +
        unit
    );
}

function ConditionFields({
    condition,
    stats,
    required,
    onChange,
}: {
    condition?: CreatorEndingCondition;
    stats: CreatorStat[];
    required?: boolean;
    onChange: (value?: CreatorEndingCondition) => void;
}) {
    const selected = stats.find(({ id }) => id === condition?.stat);
    return (
        <>
            <div className="creator-rule-columns">
                <label>
                    Stat condition
                    <select
                        value={selected?.id ?? ""}
                        onChange={(event) => {
                            const stat = stats.find(
                                ({ id }) => id === event.target.value,
                            );
                            onChange(
                                stat && {
                                    stat: stat.id,
                                    operator: condition?.operator ?? "at_least",
                                    value: stat.initial,
                                },
                            );
                        }}
                    >
                        <option value="" disabled={required}>
                            {required ? "Choose a stat" : "None"}
                        </option>
                        {stats.map(({ id, name }) => (
                            <option key={id} value={id}>
                                {name || "Unnamed stat"}
                            </option>
                        ))}
                    </select>
                </label>
                {condition && selected && (
                    <>
                        <label>
                            Comparison
                            <select
                                value={condition.operator}
                                onChange={(event) =>
                                    onChange({
                                        ...condition,
                                        operator: event.target
                                            .value as CreatorEndingOperator,
                                    })
                                }
                            >
                                {creatorEndingOperators.map(
                                    ([operator, label]) => (
                                        <option key={operator} value={operator}>
                                            {label}
                                        </option>
                                    ),
                                )}
                            </select>
                        </label>
                        <NumberField
                            key={condition.stat}
                            label="Threshold"
                            value={condition.value}
                            onChange={(value) =>
                                onChange({ ...condition, value })
                            }
                        />
                    </>
                )}
            </div>
            {condition && (
                <p className="creator-gate">
                    {conditionText(condition, stats)}
                </p>
            )}
        </>
    );
}

function ImageField({
    selected,
    images,
    onChange,
    goToImages,
}: {
    selected?: string;
    images: CreatorSceneImage[];
    onChange: (value?: string) => void;
    goToImages: () => void;
}) {
    const image = images.find(({ id }) => id === selected);
    return (
        <div className="creator-rule-image">
            {images.length > 0 && (
                <label>
                    Scene image (optional)
                    <select
                        value={selected ?? ""}
                        onChange={(event) =>
                            onChange(event.target.value || undefined)
                        }
                    >
                        <option value="">No image</option>
                        {images.map(({ id, label }) => (
                            <option key={id} value={id}>
                                {label || "Unnamed image"}
                            </option>
                        ))}
                    </select>
                </label>
            )}
            {image && (
                <img
                    className="creator-scene-image"
                    src={image.src}
                    alt={image.label}
                />
            )}
            <button
                type="button"
                className="creator-button"
                onClick={goToImages}
            >
                Manage scene images
            </button>
        </div>
    );
}

function AgendaFields({
    name,
    agenda,
    onChange,
}: {
    name: string;
    agenda?: CreatorSpeakerAgenda;
    onChange: (agenda: CreatorSpeakerAgenda) => void;
}) {
    return (
        <div className="creator-rule-card">
            <h3>{name}</h3>
            <TextField
                label={`What ${name} wants`}
                value={agenda?.want ?? ""}
                limit={160}
                rows={2}
                onChange={(want) => onChange({ ...agenda, want })}
            />
            <TextField
                label={`What is at stake for ${name}`}
                value={agenda?.stakes ?? ""}
                limit={160}
                rows={2}
                onChange={(stakes) => onChange({ ...agenda, stakes })}
            />
        </div>
    );
}

function SpeakerAgendasEditor({
    fieldId,
    value,
    leadName,
    supportingName,
    onChange,
}: {
    fieldId: string;
    value?: CreatorSpeakerAgendas;
    leadName: string;
    supportingName?: string;
    onChange: (value: CreatorSpeakerAgendas) => void;
}) {
    return (
        <details id={fieldId}>
            <summary>Character wants and stakes</summary>
            <div className="creator-rule-section">
                <p>
                    Write each answer as the character would say it when asked.
                </p>
                <AgendaFields
                    name={leadName}
                    agenda={value?.lead}
                    onChange={(lead) => onChange({ ...value, lead })}
                />
                {(supportingName || value?.supporting) && (
                    <AgendaFields
                        name={supportingName || "the supporting character"}
                        agenda={value?.supporting}
                        onChange={(supporting) =>
                            onChange({ ...value, supporting })
                        }
                    />
                )}
            </div>
        </details>
    );
}

function KeeperLoanEditor({
    value,
    leadName,
    supportingName,
    onChange,
}: {
    value?: CreatorKeeperLoan;
    leadName: string;
    supportingName?: string;
    onChange: (value?: CreatorKeeperLoan) => void;
}) {
    return (
        <details>
            <summary>Keeper loan</summary>
            <div className="creator-rule-section">
                <p>
                    The keeper lends an item after witnessing a repair at their
                    place.
                </p>
                {value ? (
                    <div className="creator-rule-card">
                        <label>
                            Keeper
                            <select
                                value={value.keeper}
                                onChange={(event) =>
                                    onChange({
                                        ...value,
                                        keeper:
                                            event.target.value === "supporting"
                                                ? "supporting"
                                                : "lead",
                                    })
                                }
                            >
                                <option value="lead">{leadName}</option>
                                {(supportingName ||
                                    value.keeper === "supporting") && (
                                    <option value="supporting">
                                        {supportingName ||
                                            "Supporting character"}
                                    </option>
                                )}
                            </select>
                        </label>
                        <TextField
                            label="Loaned support"
                            value={value.resource}
                            limit={48}
                            onChange={(resource) =>
                                onChange({ ...value, resource })
                            }
                        />
                        <TextField
                            label="Object to repair first"
                            value={value.repair}
                            limit={48}
                            onChange={(repair) =>
                                onChange({ ...value, repair })
                            }
                        />
                        <TextField
                            label="Object that needs the support"
                            value={value.use_on}
                            limit={48}
                            onChange={(use_on) =>
                                onChange({ ...value, use_on })
                            }
                        />
                        <button
                            type="button"
                            className="creator-button creator-rule-add"
                            onClick={() => onChange(undefined)}
                        >
                            Remove keeper loan
                        </button>
                    </div>
                ) : (
                    <button
                        type="button"
                        className="creator-button creator-rule-add"
                        onClick={() =>
                            onChange({
                                keeper: "lead",
                                resource: "",
                                repair: "",
                                use_on: "",
                            })
                        }
                    >
                        Add keeper loan
                    </button>
                )}
            </div>
        </details>
    );
}

function AlternateOpeningsEditor({
    fieldId,
    openings,
    images,
    onChange,
    goToImages,
}: {
    fieldId: string;
    openings: CreatorAlternateOpening[];
    images: CreatorSceneImage[];
    onChange: (openings: CreatorAlternateOpening[]) => void;
    goToImages: () => void;
}) {
    return (
        <details id={fieldId}>
            <summary>
                Alternate openings <small>{openings.length}</small>
            </summary>
            <div className="creator-rule-section">
                <p>
                    Offer another opening message when a player starts a new
                    session.
                </p>
                {openings.map((opening, index) => {
                    const edit = (fields: Partial<CreatorAlternateOpening>) =>
                        onChange(update(openings, index, fields));
                    return (
                        <RuleCard
                            key={opening.id}
                            heading={
                                opening.title ||
                                "Alternate opening " + (index + 1)
                            }
                            onRemove={() => onChange(remove(openings, index))}
                        >
                            <TextField
                                label="Opening title"
                                value={opening.title}
                                limit={40}
                                onChange={(title) => edit({ title })}
                            />
                            <TextField
                                label="Alternate opening message"
                                value={opening.opening}
                                limit={400}
                                rows={3}
                                onChange={(opening) => edit({ opening })}
                            />
                            <ImageField
                                selected={opening.image_id}
                                images={images}
                                onChange={(image_id) => edit({ image_id })}
                                goToImages={goToImages}
                            />
                        </RuleCard>
                    );
                })}
                <button
                    type="button"
                    className="creator-button creator-rule-add"
                    disabled={openings.length >= 4}
                    onClick={() =>
                        onChange([
                            ...openings,
                            { id: newId(), title: "", opening: "" },
                        ])
                    }
                >
                    Add alternate opening
                </button>
            </div>
        </details>
    );
}

function ScenesEditor({
    fieldId,
    scenes,
    stats,
    images,
    onChange,
    goToImages,
    goToStats,
}: {
    fieldId: string;
    scenes: CreatorScene[];
    stats: CreatorStat[];
    images: CreatorSceneImage[];
    onChange: (scenes: CreatorScene[]) => void;
    goToImages: () => void;
    goToStats: () => void;
}) {
    const first = stats[0];
    return (
        <details id={fieldId}>
            <summary>
                Stat-gated scenes <small>{scenes.length}</small>
            </summary>
            <div className="creator-rule-section">
                <p>
                    Reveal a scene when its stat condition is met during play.
                </p>
                {scenes.map((scene, index) => {
                    const edit = (fields: Partial<CreatorScene>) =>
                        onChange(update(scenes, index, fields));
                    return (
                        <RuleCard
                            key={scene.id}
                            heading={scene.title || "Scene " + (index + 1)}
                            onRemove={() => onChange(remove(scenes, index))}
                        >
                            <TextField
                                label="Scene title"
                                value={scene.title}
                                limit={40}
                                onChange={(title) => edit({ title })}
                            />
                            <ConditionFields
                                condition={scene.condition}
                                stats={stats}
                                required
                                onChange={(condition) => {
                                    if (condition) edit({ condition });
                                }}
                            />
                            <TextField
                                label="Scene text"
                                value={scene.text}
                                limit={400}
                                rows={3}
                                onChange={(text) => edit({ text })}
                            />
                            <ImageField
                                selected={scene.image_id}
                                images={images}
                                onChange={(image_id) => edit({ image_id })}
                                goToImages={goToImages}
                            />
                        </RuleCard>
                    );
                })}
                {!first && (
                    <button
                        type="button"
                        className="creator-button creator-rule-add"
                        onClick={goToStats}
                    >
                        Set up a stat first
                    </button>
                )}
                <button
                    type="button"
                    className="creator-button creator-rule-add"
                    disabled={!first || scenes.length >= 6}
                    onClick={() => {
                        if (!first) return;
                        onChange([
                            ...scenes,
                            {
                                id: newId(),
                                title: "",
                                text: "",
                                condition: {
                                    stat: first.id,
                                    operator: "at_least",
                                    value: first.initial,
                                },
                            },
                        ]);
                    }}
                >
                    Add stat-gated scene
                </button>
            </div>
        </details>
    );
}

function AdvancementEditor({
    rule,
    objects,
    stats,
    names,
    onChange,
}: {
    rule?: AdvancementRule;
    objects: string[];
    stats: CreatorStat[];
    names: string[];
    onChange: (next?: AdvancementRule) => void;
}) {
    if (!rule)
        return (
            <button
                type="button"
                className="creator-button"
                onClick={() =>
                    onChange({
                        assessment: "",
                        evidence: "",
                        instructor: "lead",
                        award_stat: stats[0]?.id ?? "",
                        marks: 1,
                        xp: 10,
                        xp_per_level: 10,
                        ability: "",
                        effort_stat: stats[1]?.id ?? "",
                        assignment_place: "",
                        result: "",
                        invitation: "",
                    })
                }
            >
                Add advancement rule
            </button>
        );
    const set = (patch: Partial<AdvancementRule>) =>
        onChange({ ...rule, ...patch });
    return (
        <RuleCard heading="Assessment and training" onRemove={() => onChange()}>
            <p className="creator-field-help">
                The instructor can sign a settled agreement they authorize, a
                practical tool use, or a completed comparison they witness.
                Passing unlocks a lesson. The later assignment spends one effort
                and raises the learned skill from rank 1 to rank 2.
            </p>
            <TextField
                label="Assessment name"
                value={rule.assessment}
                limit={60}
                onChange={(assessment) => set({ assessment })}
            />
            <TextField
                label="Evidence standard"
                value={rule.evidence}
                limit={200}
                rows={2}
                onChange={(evidence) => set({ evidence })}
            />
            <label>
                Instructor
                <select
                    value={rule.instructor}
                    onChange={(e) =>
                        set({
                            instructor: e.target
                                .value as AdvancementRule["instructor"],
                        })
                    }
                >
                    {castRoles.map(
                        (role, i) =>
                            names[i]?.trim() && (
                                <option key={role} value={role}>
                                    {names[i]}
                                </option>
                            ),
                    )}
                </select>
            </label>
            <label>
                Decision beneficiary
                <select
                    value={rule.beneficiary ?? ""}
                    onChange={(e) =>
                        set({
                            beneficiary: (e.target.value ||
                                undefined) as AdvancementRule["beneficiary"],
                        })
                    }
                >
                    <option value="">Anyone</option>
                    {castRoles.map(
                        (role, i) =>
                            role !== rule.instructor &&
                            names[i]?.trim() && (
                                <option key={role} value={role}>
                                    {names[i]}
                                </option>
                            ),
                    )}
                </select>
            </label>
            {(objects.length > 0 || !!rule.evidence_objects?.length) && (
                <fieldset>
                    <legend>Eligible evidence objects</legend>
                    <p>
                        Leave all unselected to allow any completed practical
                        method.
                    </p>
                    {Array.from(
                        new Set([...objects, ...(rule.evidence_objects ?? [])]),
                    ).map((name) => (
                        <label key={name}>
                            <input
                                type="checkbox"
                                checked={
                                    rule.evidence_objects?.includes(name) ??
                                    false
                                }
                                onChange={(e) =>
                                    set({
                                        evidence_objects: e.target.checked
                                            ? [
                                                  ...(rule.evidence_objects ??
                                                      []),
                                                  name,
                                              ]
                                            : rule.evidence_objects?.filter(
                                                  (n) => n !== name,
                                              ),
                                    })
                                }
                            />
                            {name}
                        </label>
                    ))}
                </fieldset>
            )}
            <div className="creator-rule-columns">
                {(
                    [
                        ["award_stat", "Award stat"],
                        ["effort_stat", "Effort stat"],
                    ] as const
                ).map(([key, label]) => (
                    <label key={key}>
                        {label}
                        <select
                            value={rule[key]}
                            onChange={(e) => set({ [key]: e.target.value })}
                        >
                            <option value="">Choose stat</option>
                            {stats.map((s) => (
                                <option key={s.id} value={s.id}>
                                    {s.name || "Untitled stat"}
                                </option>
                            ))}
                        </select>
                    </label>
                ))}
                <NumberField
                    label="Marks awarded"
                    value={rule.marks}
                    onChange={(marks) => set({ marks })}
                />
                <NumberField
                    label="XP awarded"
                    value={rule.xp}
                    onChange={(xp) => set({ xp })}
                />
                <NumberField
                    label="XP per character level"
                    value={rule.xp_per_level}
                    onChange={(xp_per_level) => set({ xp_per_level })}
                />
            </div>
            <TextField
                label="Ability name"
                value={rule.ability}
                limit={60}
                onChange={(ability) => set({ ability })}
            />
            <TextField
                label="Assignment location"
                value={rule.assignment_place}
                limit={60}
                onChange={(assignment_place) => set({ assignment_place })}
            />
            <TextField
                label="Assignment result"
                value={rule.result}
                limit={200}
                rows={2}
                onChange={(result) => set({ result })}
            />
            <TextField
                label="Invitation"
                value={rule.invitation}
                limit={200}
                rows={2}
                onChange={(invitation) => set({ invitation })}
            />
        </RuleCard>
    );
}

export function CreatorRulesEditor({
    value = emptyCreatorRules,
    sceneImages,
    leadName,
    supportingName,
    ensembleNames,
    onChange,
    fieldId,
    goToImages,
    goToStats,
    statNameError,
}: {
    value?: CreatorRules;
    sceneImages: CreatorSceneImage[];
    leadName: string;
    supportingName?: string;
    ensembleNames?: string[];
    onChange: (rules: CreatorRules) => void;
    fieldId: (name: string) => string;
    goToImages: () => void;
    goToStats: () => void;
    statNameError?: DuplicateStatNameError;
}) {
    const {
        keyword_book,
        stats,
        endings,
        alternate_openings = [],
        scenes = [],
        speaker_agendas,
        keeper_loan,
    } = value;
    const whileAway = value.timed_arrival_v2 !== undefined;
    const arrival = value.timed_arrival_v2 ?? value.timed_arrival_v1;
    function change(fields: Partial<CreatorRules>) {
        onChange({ ...value, ...fields });
    }
    function changeArrival(next: typeof arrival, whileUnseen = whileAway) {
        change({
            timed_arrival_v1: whileUnseen ? undefined : next,
            timed_arrival_v2: whileUnseen ? next : undefined,
        });
    }
    return (
        <section
            className="creator-panel creator-fields creator-rules"
            aria-label="Play rules"
        >
            <h2>Play rules</h2>
            <SpeakerAgendasEditor
                fieldId={fieldId("agendas")}
                value={speaker_agendas}
                leadName={leadName}
                supportingName={supportingName}
                onChange={(speaker_agendas) => change({ speaker_agendas })}
            />
            {(supportingName || arrival) && (
                <details>
                    <summary>Timed cast arrival</summary>
                    <div className="creator-rule-section">
                        <p>
                            Choose who arrives when the player advances story
                            time across the selected tick.
                        </p>
                        {arrival ? (
                            <RuleCard
                                heading="Cast arrival"
                                onRemove={() =>
                                    changeArrival(undefined)
                                }
                            >
                                <label>
                                    Who arrives?
                                    <select
                                        value={arrival.actor}
                                        onChange={(event) => {
                                            const actor = castRoles.find(
                                                (role) =>
                                                    role === event.target.value,
                                            );
                                            if (actor)
                                                changeArrival({ ...arrival, actor });
                                        }}
                                    >
                                        {[
                                            leadName,
                                            supportingName,
                                            ...(ensembleNames ?? []),
                                        ].map(
                                            (name, index) =>
                                                name && (
                                                    <option
                                                        key={castRoles[index]}
                                                        value={castRoles[index]}
                                                    >
                                                        {name}
                                                    </option>
                                                ),
                                        )}
                                    </select>
                                </label>
                                <NumberField
                                    label="Story tick"
                                    value={arrival.at}
                                    onChange={(at) =>
                                        changeArrival({ ...arrival, at })
                                    }
                                />
                                <TextField
                                    label="Destination with a route from this character's starting place"
                                    value={arrival.destination}
                                    limit={64}
                                    onChange={(destination) =>
                                        changeArrival({ ...arrival, destination })
                                    }
                                />
                                <label>
                                    <input
                                        type="checkbox"
                                        checked={whileAway}
                                        onChange={(event) => changeArrival(arrival, event.target.checked)}
                                    />
                                    Also arrive when the player is away from both places
                                </label>
                            </RuleCard>
                        ) : (
                            <button
                                type="button"
                                className="creator-button"
                                onClick={() =>
                                    changeArrival({
                                        actor: supportingName ? "supporting" : "lead",
                                        at: 1,
                                        destination: "",
                                    })
                                }
                            >
                                Add timed arrival
                            </button>
                        )}
                    </div>
                </details>
            )}
            <details>
                <summary>
                    Practical objects{" "}
                    <small>{value.practical_objects?.length ?? 0}</small>
                </summary>
                <div className="creator-rule-section">
                    {(value.practical_objects ?? []).map((tool, i) => {
                        const set = (patch: Partial<typeof tool>) =>
                            change({
                                practical_objects: update(
                                    value.practical_objects!,
                                    i,
                                    patch,
                                ),
                            });
                        return (
                            <RuleCard
                                key={i}
                                heading={tool.name || "Practical object"}
                                onRemove={() =>
                                    change({
                                        practical_objects: remove(
                                            value.practical_objects!,
                                            i,
                                        ),
                                    })
                                }
                            >
                                <TextField
                                    label="Object name"
                                    value={tool.name}
                                    limit={48}
                                    onChange={(name) => set({ name })}
                                />
                                <TextField
                                    label="Physical uses (one to four words each, one per line)"
                                    rows={3}
                                    limit={200}
                                    value={tool.affordances.join("\n")}
                                    onChange={(text) =>
                                        set({ affordances: text.split("\n") })
                                    }
                                />
                                <TextField
                                    label="Where it starts (optional)"
                                    value={tool.place ?? ""}
                                    limit={64}
                                    onChange={(place) => set({ place })}
                                />
                                <label>
                                    Whose permission is needed?
                                    <select
                                        value={tool.keeper ?? ""}
                                        onChange={(e) =>
                                            set({
                                                keeper: (e.target.value ||
                                                    undefined) as typeof tool.keeper,
                                            })
                                        }
                                    >
                                        <option value="">No keeper</option>
                                        {[
                                            leadName,
                                            supportingName,
                                            ...(ensembleNames ?? []),
                                        ].map(
                                            (name, n) =>
                                                name && (
                                                    <option
                                                        key={castRoles[n]}
                                                        value={castRoles[n]}
                                                    >
                                                        {name}
                                                    </option>
                                                ),
                                        )}
                                    </select>
                                </label>
                                <label>
                                    Supply spent on use
                                    <select
                                        value={tool.cost_stat ?? ""}
                                        onChange={(e) =>
                                            set({
                                                cost_stat:
                                                    e.target.value || undefined,
                                            })
                                        }
                                    >
                                        <option value="">No cost</option>
                                        {stats.map((stat) => (
                                            <option
                                                key={stat.id}
                                                value={stat.id}
                                            >
                                                {stat.name || "Unnamed stat"} (1
                                                per use)
                                            </option>
                                        ))}
                                    </select>
                                </label>
                            </RuleCard>
                        );
                    })}
                    <button
                        type="button"
                        className="creator-button"
                        disabled={(value.practical_objects?.length ?? 0) >= 8}
                        onClick={() =>
                            change({
                                practical_objects: [
                                    ...(value.practical_objects ?? []),
                                    { name: "", affordances: [] },
                                ],
                            })
                        }
                    >
                        Add object
                    </button>
                </div>
            </details>
            <details>
                <summary>
                    Field equipment{" "}
                    <small>{value.field_equipment?.length ?? 0}</small>
                </summary>
                <div className="creator-rule-section">
                    {(value.field_equipment ?? []).map((tool, i) => {
                        const setTool = (patch: Partial<typeof tool>) =>
                            change({
                                field_equipment: update(
                                    value.field_equipment!,
                                    i,
                                    patch,
                                ),
                            });
                        return (
                            <div className="creator-rule-entry" key={i}>
                                <TextField
                                    label="Instrument in the scene"
                                    value={tool.name}
                                    limit={48}
                                    onChange={(name) => setTool({ name })}
                                />
                                <label>
                                    Observation type
                                    <select
                                        value={tool.mode}
                                        onChange={(e) =>
                                            setTool({
                                                mode: e.target
                                                    .value as typeof tool.mode,
                                            })
                                        }
                                    >
                                        <option value="visual">Visual</option>
                                        <option value="sound">Sound</option>
                                        <option value="contact">Contact</option>
                                        <option value="count">Count</option>
                                    </select>
                                </label>
                                <TextField
                                    label="Physical limit of the instrument"
                                    value={tool.limit}
                                    limit={160}
                                    onChange={(limit) => setTool({ limit })}
                                />
                                <TextField
                                    label="Installed location (optional)"
                                    value={tool.place ?? ""}
                                    limit={64}
                                    onChange={(place) => setTool({ place })}
                                />
                                {tool.mode === "count" && (
                                    <label>
                                        Stat shown on readout
                                        <select
                                            value={tool.reads_stat ?? ""}
                                            onChange={(e) =>
                                                setTool({
                                                    reads_stat:
                                                        e.target.value ||
                                                        undefined,
                                                })
                                            }
                                        >
                                            <option value="">
                                                No numeric readout
                                            </option>
                                            {stats.map((s) => (
                                                <option key={s.id} value={s.id}>
                                                    {s.name}
                                                </option>
                                            ))}
                                        </select>
                                    </label>
                                )}
                                <label>
                                    Supply spent per reading
                                    <select
                                        value={tool.cost_stat ?? ""}
                                        onChange={(e) =>
                                            setTool({
                                                cost_stat:
                                                    e.target.value || undefined,
                                            })
                                        }
                                    >
                                        <option value="">Reusable</option>
                                        {stats.map((s) => (
                                            <option key={s.id} value={s.id}>
                                                1 {s.name}
                                            </option>
                                        ))}
                                    </select>
                                </label>
                                <button
                                    type="button"
                                    onClick={() =>
                                        change({
                                            field_equipment: remove(
                                                value.field_equipment!,
                                                i,
                                            ),
                                        })
                                    }
                                >
                                    Remove instrument
                                </button>
                            </div>
                        );
                    })}
                    <button
                        type="button"
                        disabled={(value.field_equipment?.length ?? 0) >= 6}
                        onClick={() =>
                            change({
                                field_equipment: [
                                    ...(value.field_equipment ?? []),
                                    { name: "", mode: "visual", limit: "" },
                                ],
                            })
                        }
                    >
                        Add instrument
                    </button>
                </div>
            </details>
            <KeeperLoanEditor
                value={keeper_loan}
                leadName={leadName}
                supportingName={supportingName}
                onChange={(keeper_loan) => change({ keeper_loan })}
            />
            <AlternateOpeningsEditor
                fieldId={fieldId("openings")}
                openings={alternate_openings}
                images={sceneImages}
                goToImages={goToImages}
                onChange={(alternate_openings) =>
                    change({ alternate_openings })
                }
            />
            <details id={fieldId("keywords")}>
                <summary>
                    Keyword book <small>{keyword_book.length}</small>
                </summary>
                <div className="creator-rule-section">
                    <p>
                        The character answers with up to three matching notes in
                        list order. Match whole words and phrases, ignoring
                        capitalization and punctuation.
                    </p>
                    {keyword_book.map((note, index) => {
                        const edit = (fields: Partial<CreatorKeyword>) =>
                            change({
                                keyword_book: update(
                                    keyword_book,
                                    index,
                                    fields,
                                ),
                            });
                        return (
                            <RuleCard
                                key={note.id}
                                heading={
                                    note.title || `Keyword note ${index + 1}`
                                }
                                onRemove={() =>
                                    change({
                                        keyword_book: remove(
                                            keyword_book,
                                            index,
                                        ),
                                    })
                                }
                                onRaise={
                                    index > 0
                                        ? () =>
                                              change({
                                                  keyword_book: raise(
                                                      keyword_book,
                                                      index,
                                                  ),
                                              })
                                        : undefined
                                }
                            >
                                <TextField
                                    label="Note title"
                                    value={note.title}
                                    limit={40}
                                    onChange={(title) => edit({ title })}
                                />
                                <TextField
                                    label="Trigger phrases (separate with commas)"
                                    value={note.phrases.join(",")}
                                    limit={195}
                                    onChange={(phrases) =>
                                        edit({ phrases: phrases.split(",") })
                                    }
                                />
                                <label>
                                    Applies in
                                    <select
                                        value={note.opening_id ?? "*"}
                                        onChange={(event) =>
                                            edit({
                                                opening_id:
                                                    event.target.value === "*"
                                                        ? undefined
                                                        : event.target.value,
                                            })
                                        }
                                    >
                                        <option value="*">All openings</option>
                                        <option value="">
                                            Default opening
                                        </option>
                                        {alternate_openings.map((opening) => (
                                            <option
                                                key={opening.id}
                                                value={opening.id}
                                            >
                                                {opening.title ||
                                                    "Untitled opening"}
                                            </option>
                                        ))}
                                        {note.opening_id &&
                                            !alternate_openings.some(
                                                (opening) =>
                                                    opening.id ===
                                                    note.opening_id,
                                            ) && (
                                                <option value={note.opening_id}>
                                                    Opening removed · choose
                                                    another
                                                </option>
                                            )}
                                    </select>
                                </label>
                                <TextField
                                    label="Character response"
                                    value={note.note}
                                    limit={240}
                                    rows={2}
                                    onChange={(note) => edit({ note })}
                                />
                            </RuleCard>
                        );
                    })}
                    <button
                        type="button"
                        className="creator-button creator-rule-add"
                        disabled={keyword_book.length >= 12}
                        onClick={() =>
                            change({
                                keyword_book: [
                                    ...keyword_book,
                                    {
                                        id: newId(),
                                        title: "",
                                        phrases: [""],
                                        note: "",
                                    },
                                ],
                            })
                        }
                    >
                        Add keyword note
                    </button>
                </div>
            </details>
            <details id={fieldId("stats")}>
                <summary>
                    Stats <small>{stats.length}</small>
                </summary>
                <div className="creator-rule-section">
                    <p>
                        The first matching phrase for each stat changes its
                        value on an accepted turn. Values stay within their
                        minimum and maximum.
                    </p>
                    <AdvancementEditor
                        rule={value.advancement}
                        objects={Array.from(
                            new Set(
                                [
                                    ...(value.practical_objects ?? []),
                                    ...(value.field_equipment ?? []),
                                ]
                                    .map((t) => t.name.trim())
                                    .filter(Boolean),
                            ),
                        )}
                        stats={stats}
                        names={[
                            leadName,
                            supportingName ?? "",
                            ...(ensembleNames ?? []),
                        ]}
                        onChange={(advancement) => change({ advancement })}
                    />
                    {stats.map((stat, index) => {
                        const nameError = statNameError?.statId === stat.id
                            ? statNameError.message
                            : undefined;
                        const dependents = [
                            ...(value.advancement &&
                            [
                                value.advancement.award_stat,
                                value.advancement.effort_stat,
                            ].includes(stat.id)
                                ? ["the advancement rule"]
                                : []),
                            ...scenes
                                .filter(
                                    (scene) => scene.condition.stat === stat.id,
                                )
                                .map(
                                    (scene) => scene.title || "Untitled scene",
                                ),
                            ...endings
                                .filter(
                                    (ending) =>
                                        ending.condition?.stat === stat.id,
                                )
                                .map(
                                    (ending) =>
                                        ending.title || "Untitled ending",
                                ),
                        ];
                        const edit = (fields: Partial<CreatorStat>) =>
                            change({ stats: update(stats, index, fields) });
                        return (
                            <RuleCard
                                key={stat.id}
                                heading={stat.name || `Stat ${index + 1}`}
                                removeHelp={
                                    dependents.length
                                        ? "Reassign or remove the stat condition in " +
                                          dependents.join(", ") +
                                          " before removing this stat."
                                        : undefined
                                }
                                onRemove={() =>
                                    change({ stats: remove(stats, index) })
                                }
                            >
                                <div className="creator-rule-columns">
                                    <label>
                                        Stat name
                                        <input
                                            id={nameError ? invalidStatNameId : undefined}
                                            value={stat.name}
                                            maxLength={20}
                                            aria-invalid={nameError ? true : undefined}
                                            aria-describedby={nameError ? statNameErrorId : undefined}
                                            onChange={(event) => edit({ name: event.target.value })}
                                        />
                                    </label>
                                    <TextField
                                        label="Unit (optional)"
                                        value={stat.unit}
                                        limit={6}
                                        onChange={(unit) => edit({ unit })}
                                    />
                                    {nameError && (
                                        <p
                                            id={statNameErrorId}
                                            className="creator-message creator-error"
                                            role="alert"
                                            style={{ gridColumn: "1 / -1" }}
                                        >
                                            {nameError}
                                        </p>
                                    )}
                                    <NumberField
                                        label="Minimum"
                                        value={stat.min}
                                        onChange={(min) => edit({ min })}
                                    />
                                    <NumberField
                                        label="Maximum"
                                        value={stat.max}
                                        onChange={(max) => edit({ max })}
                                    />
                                    <NumberField
                                        label="Starting value"
                                        value={stat.initial}
                                        onChange={(initial) =>
                                            edit({ initial })
                                        }
                                    />
                                </div>
                                {stat.changes.map((rule, ruleIndex) => (
                                    <div
                                        className="creator-rule-columns creator-stat-change"
                                        key={rule.id}
                                    >
                                        <TextField
                                            label={`Trigger phrase ${ruleIndex + 1}`}
                                            value={rule.phrase}
                                            limit={48}
                                            onChange={(phrase) =>
                                                edit({
                                                    changes: update(
                                                        stat.changes,
                                                        ruleIndex,
                                                        { phrase },
                                                    ),
                                                })
                                            }
                                        />
                                        <NumberField
                                            label="Amount (+ / −)"
                                            value={rule.delta}
                                            onChange={(delta) =>
                                                edit({
                                                    changes: update(
                                                        stat.changes,
                                                        ruleIndex,
                                                        { delta },
                                                    ),
                                                })
                                            }
                                        />
                                        <label>
                                            <input
                                                type="checkbox"
                                                checked={!!rule.action}
                                                onChange={(event) =>
                                                    edit({
                                                        changes: update(
                                                            stat.changes,
                                                            ruleIndex,
                                                            {
                                                                action: event
                                                                    .target
                                                                    .checked
                                                                    ? {
                                                                          success:
                                                                              "",
                                                                          refusal:
                                                                              "",
                                                                      }
                                                                    : undefined,
                                                            },
                                                        ),
                                                    })
                                                }
                                            />
                                            Require a one-time performed action
                                        </label>
                                        {rule.action &&
                                            (() => {
                                                const action = rule.action;
                                                const updateAction = (
                                                    fields: Partial<
                                                        typeof action
                                                    >,
                                                ) =>
                                                    edit({
                                                        changes: update(
                                                            stat.changes,
                                                            ruleIndex,
                                                            {
                                                                action: {
                                                                    ...action,
                                                                    ...fields,
                                                                },
                                                            },
                                                        ),
                                                    });
                                                return (
                                                    <div className="creator-action-check">
                                                        <label>
                                                            Who decides
                                                            <select
                                                                value={
                                                                    action.speaker ??
                                                                    ""
                                                                }
                                                                onChange={(
                                                                    event,
                                                                ) =>
                                                                    updateAction(
                                                                        {
                                                                            speaker:
                                                                                (event
                                                                                    .target
                                                                                    .value ||
                                                                                    undefined) as typeof action.speaker,
                                                                        },
                                                                    )
                                                                }
                                                            >
                                                                <option value="">
                                                                    Either
                                                                    speaker
                                                                </option>
                                                                {(
                                                                    ensembleNames ??
                                                                    []
                                                                ).map(
                                                                    (
                                                                        name,
                                                                        i,
                                                                    ) => (
                                                                        <option
                                                                            key={
                                                                                i
                                                                            }
                                                                            value={
                                                                                castRoles[
                                                                                    i +
                                                                                        2
                                                                                ]
                                                                            }
                                                                        >
                                                                            {name ||
                                                                                castRoles[
                                                                                    i +
                                                                                        2
                                                                                ]}
                                                                        </option>
                                                                    ),
                                                                )}
                                                                <option value="lead">
                                                                    Lead
                                                                    character
                                                                </option>
                                                                <option value="supporting">
                                                                    Supporting
                                                                    character
                                                                </option>
                                                            </select>
                                                        </label>
                                                        <label>
                                                            Earlier work this
                                                            person must have
                                                            witnessed
                                                            <select
                                                                value={
                                                                    action.required_credit ??
                                                                    ""
                                                                }
                                                                onChange={(e) =>
                                                                    updateAction(
                                                                        {
                                                                            required_credit:
                                                                                e
                                                                                    .target
                                                                                    .value ||
                                                                                undefined,
                                                                        },
                                                                    )
                                                                }
                                                            >
                                                                <option value="">
                                                                    No prior
                                                                    credit
                                                                    required
                                                                </option>
                                                                <option value="work:any">
                                                                    Any
                                                                    witnessed
                                                                    practical
                                                                    work
                                                                </option>
                                                                {stats
                                                                    .flatMap(
                                                                        (s) =>
                                                                            s.changes,
                                                                    )
                                                                    .filter(
                                                                        (c) =>
                                                                            c.action &&
                                                                            c.id !==
                                                                                rule.id,
                                                                    )
                                                                    .flatMap(
                                                                        (c) => [
                                                                            <option
                                                                                key={
                                                                                    c.id
                                                                                }
                                                                                value={
                                                                                    c.id
                                                                                }
                                                                            >
                                                                                {c.phrase ||
                                                                                    "Unnamed checked action"}
                                                                            </option>,
                                                                            <option
                                                                                key={
                                                                                    "named:" +
                                                                                    c.id
                                                                                }
                                                                                value={
                                                                                    "named:" +
                                                                                    c.id
                                                                                }
                                                                            >
                                                                                Named
                                                                                credit
                                                                                for{" "}
                                                                                {c.phrase ||
                                                                                    "checked action"}
                                                                            </option>,
                                                                        ],
                                                                    )}
                                                                {(
                                                                    value.practical_objects ??
                                                                    []
                                                                )
                                                                    .filter(
                                                                        (t) =>
                                                                            t.name.trim(),
                                                                    )
                                                                    .map(
                                                                        (t) => (
                                                                            <option
                                                                                key={
                                                                                    t.name
                                                                                }
                                                                                value={
                                                                                    "object:" +
                                                                                    t.name.trim()
                                                                                }
                                                                            >
                                                                                Use
                                                                                of{" "}
                                                                                {
                                                                                    t.name
                                                                                }
                                                                            </option>
                                                                        ),
                                                                    )}
                                                                {keeper_loan && (
                                                                    <option value="loan:return">
                                                                        Honoring
                                                                        the
                                                                        keeper's
                                                                        loan
                                                                    </option>
                                                                )}
                                                            </select>
                                                        </label>
                                                        <label>
                                                            Witness needed until
                                                            trust is earned
                                                            <select
                                                                value={
                                                                    action.trust_witness ??
                                                                    ""
                                                                }
                                                                onChange={(e) =>
                                                                    updateAction(
                                                                        {
                                                                            trust_witness:
                                                                                (e
                                                                                    .target
                                                                                    .value ||
                                                                                    undefined) as typeof action.trust_witness,
                                                                        },
                                                                    )
                                                                }
                                                            >
                                                                <option value="">
                                                                    No
                                                                    additional
                                                                    witness
                                                                </option>
                                                                {[
                                                                    leadName,
                                                                    supportingName,
                                                                    ...(ensembleNames ??
                                                                        []),
                                                                ].map(
                                                                    (name, i) =>
                                                                        name &&
                                                                        castRoles[
                                                                            i
                                                                        ] !==
                                                                            action.speaker && (
                                                                            <option
                                                                                key={
                                                                                    castRoles[
                                                                                        i
                                                                                    ]
                                                                                }
                                                                                value={
                                                                                    castRoles[
                                                                                        i
                                                                                    ]
                                                                                }
                                                                            >
                                                                                {
                                                                                    name
                                                                                }
                                                                            </option>
                                                                        ),
                                                                )}
                                                            </select>
                                                        </label>
                                                        <ConditionFields
                                                            condition={
                                                                action.condition
                                                            }
                                                            stats={stats}
                                                            onChange={(
                                                                condition,
                                                            ) =>
                                                                updateAction({
                                                                    condition,
                                                                })
                                                            }
                                                        />
                                                        <TextField
                                                            label="Promise if asked to do this (optional)"
                                                            value={
                                                                action.promise ??
                                                                ""
                                                            }
                                                            limit={200}
                                                            onChange={(
                                                                promise,
                                                            ) =>
                                                                updateAction({
                                                                    promise,
                                                                })
                                                            }
                                                        />
                                                        <label>
                                                            <input
                                                                type="checkbox"
                                                                checked={
                                                                    !!action.field_study
                                                                }
                                                                onChange={(
                                                                    event,
                                                                ) =>
                                                                    updateAction(
                                                                        {
                                                                            field_study:
                                                                                event
                                                                                    .target
                                                                                    .checked
                                                                                    ? {
                                                                                          observable:
                                                                                              "",
                                                                                          limit: "",
                                                                                          finding:
                                                                                              "",
                                                                                      }
                                                                                    : undefined,
                                                                        },
                                                                    )
                                                                }
                                                            />
                                                            Allow
                                                            player-designed
                                                            field experiments
                                                        </label>
                                                        {action.field_study &&
                                                            (
                                                                [
                                                                    [
                                                                        "observable",
                                                                        "Observable object or signal",
                                                                        50,
                                                                    ],
                                                                    [
                                                                        "limit",
                                                                        "What this evidence cannot establish",
                                                                        180,
                                                                    ],
                                                                    [
                                                                        "finding",
                                                                        "What a witness can report afterward",
                                                                        180,
                                                                    ],
                                                                ] as const
                                                            ).map(
                                                                ([
                                                                    key,
                                                                    label,
                                                                    limit,
                                                                ]) => (
                                                                    <TextField
                                                                        key={
                                                                            key
                                                                        }
                                                                        label={
                                                                            label
                                                                        }
                                                                        value={
                                                                            action
                                                                                .field_study![
                                                                                key
                                                                            ]
                                                                        }
                                                                        limit={
                                                                            limit
                                                                        }
                                                                        onChange={(
                                                                            value,
                                                                        ) =>
                                                                            updateAction(
                                                                                {
                                                                                    field_study:
                                                                                        {
                                                                                            ...action.field_study!,
                                                                                            [key]: value,
                                                                                        },
                                                                                },
                                                                            )
                                                                        }
                                                                    />
                                                                ),
                                                            )}
                                                        {action.field_study && (
                                                            <TextField
                                                                label="Channel for voluntary replies (optional)"
                                                                value={
                                                                    action
                                                                        .field_study
                                                                        .response_channel ??
                                                                    ""
                                                                }
                                                                limit={50}
                                                                onChange={(
                                                                    value,
                                                                ) =>
                                                                    updateAction(
                                                                        {
                                                                            field_study:
                                                                                {
                                                                                    ...action.field_study!,
                                                                                    response_channel:
                                                                                        value,
                                                                                },
                                                                        },
                                                                    )
                                                                }
                                                            />
                                                        )}
                                                        <label>
                                                            Comparison this
                                                            witness must know
                                                            <select
                                                                value={
                                                                    action.required_comparison ??
                                                                    ""
                                                                }
                                                                onChange={(e) =>
                                                                    updateAction(
                                                                        {
                                                                            required_comparison:
                                                                                (e
                                                                                    .target
                                                                                    .value ||
                                                                                    undefined) as typeof action.required_comparison,
                                                                        },
                                                                    )
                                                                }
                                                            >
                                                                <option value="">
                                                                    None
                                                                    required
                                                                </option>
                                                                <option value="any">
                                                                    Any
                                                                    completed
                                                                    comparison
                                                                </option>
                                                                <option value="inconclusive">
                                                                    An
                                                                    inconclusive
                                                                    comparison
                                                                </option>
                                                                <option value="unchanged">
                                                                    Matching
                                                                    readings
                                                                </option>
                                                                <option value="difference">
                                                                    An observed
                                                                    difference
                                                                </option>
                                                            </select>
                                                        </label>
                                                        <label>
                                                            Finding this witness
                                                            must know
                                                            <select
                                                                value={
                                                                    action.required_finding ??
                                                                    ""
                                                                }
                                                                onChange={(
                                                                    event,
                                                                ) =>
                                                                    updateAction(
                                                                        {
                                                                            required_finding:
                                                                                event
                                                                                    .target
                                                                                    .value ||
                                                                                undefined,
                                                                        },
                                                                    )
                                                                }
                                                            >
                                                                <option value="">
                                                                    None
                                                                    required
                                                                </option>
                                                                {stats
                                                                    .flatMap(
                                                                        (s) =>
                                                                            s.changes,
                                                                    )
                                                                    .filter(
                                                                        (c) =>
                                                                            c.id !==
                                                                                rule.id &&
                                                                            c
                                                                                .action
                                                                                ?.field_study,
                                                                    )
                                                                    .map(
                                                                        (c) => (
                                                                            <option
                                                                                key={
                                                                                    c.id
                                                                                }
                                                                                value={
                                                                                    c.id
                                                                                }
                                                                            >
                                                                                {
                                                                                    c
                                                                                        .action
                                                                                        ?.field_study
                                                                                        ?.observable
                                                                                }
                                                                            </option>
                                                                        ),
                                                                    )}
                                                            </select>
                                                        </label>
                                                        <TextField
                                                            label="Response when performed"
                                                            value={
                                                                action.success
                                                            }
                                                            limit={240}
                                                            onChange={(
                                                                success,
                                                            ) =>
                                                                updateAction({
                                                                    success,
                                                                })
                                                            }
                                                        />
                                                        <TextField
                                                            label="Response when the condition is unmet"
                                                            value={
                                                                action.refusal
                                                            }
                                                            limit={240}
                                                            onChange={(
                                                                refusal,
                                                            ) =>
                                                                updateAction({
                                                                    refusal,
                                                                })
                                                            }
                                                        />
                                                    </div>
                                                );
                                            })()}
                                        <button
                                            type="button"
                                            className="creator-button"
                                            onClick={() =>
                                                edit({
                                                    changes: remove(
                                                        stat.changes,
                                                        ruleIndex,
                                                    ),
                                                })
                                            }
                                            aria-label={`Remove change ${ruleIndex + 1}`}
                                        >
                                            Remove
                                        </button>
                                    </div>
                                ))}
                                <button
                                    type="button"
                                    className="creator-button creator-rule-add"
                                    disabled={stat.changes.length >= 6}
                                    onClick={() =>
                                        edit({
                                            changes: [
                                                ...stat.changes,
                                                {
                                                    id: newId(),
                                                    phrase: "",
                                                    delta: 1,
                                                },
                                            ],
                                        })
                                    }
                                >
                                    Add change rule
                                </button>
                            </RuleCard>
                        );
                    })}
                    <button
                        type="button"
                        className="creator-button creator-rule-add"
                        disabled={stats.length >= 7}
                        onClick={() =>
                            change({
                                stats: [
                                    ...stats,
                                    {
                                        id: newId(),
                                        name: "",
                                        min: 0,
                                        max: 10,
                                        initial: 0,
                                        unit: "",
                                        changes: [],
                                    },
                                ],
                            })
                        }
                    >
                        Add stat
                    </button>
                </div>
            </details>
            <ScenesEditor
                fieldId={fieldId("scenes")}
                scenes={scenes}
                stats={stats}
                images={sceneImages}
                goToImages={goToImages}
                goToStats={goToStats}
                onChange={(scenes) => change({ scenes })}
            />
            <details id={fieldId("endings")}>
                <summary>
                    Endings <small>{endings.length}</small>
                </summary>
                <div className="creator-rule-section">
                    <p>
                        After the required number of accepted turns, the first
                        matching ending closes the session. A witnessed decision
                        requires an actual checked account and a choice about sharing it.
                    </p>
                    {endings.map((ending, index) => {
                        const edit = (fields: Partial<CreatorEnding>) =>
                            change({ endings: update(endings, index, fields) });
                        const condition = ending.condition;
                        return (
                            <RuleCard
                                key={ending.id}
                                heading={ending.title || `Ending ${index + 1}`}
                                onRemove={() =>
                                    change({ endings: remove(endings, index) })
                                }
                                onRaise={
                                    index > 0
                                        ? () =>
                                              change({
                                                  endings: raise(
                                                      endings,
                                                      index,
                                                  ),
                                              })
                                        : undefined
                                }
                            >
                                <TextField
                                    label="Ending title"
                                    value={ending.title}
                                    limit={40}
                                    onChange={(title) => edit({ title })}
                                />
                                <div className="creator-rule-columns">
                                    <NumberField
                                        label="Minimum accepted turns"
                                        value={ending.min_turns}
                                        onChange={(min_turns) =>
                                            edit({ min_turns })
                                        }
                                    />
                                    <label>
                                        <span>Ending trigger</span>
                                        <select
                                            value={ending.decision ?? ""}
                                            onChange={({ target: { value } }) => {
                                                const decision = value === "witness_signs" ||
                                                    value === "witness_keeps_private" ? value : undefined;
                                                edit({ decision, phrase: "" });
                                            }}
                                        >
                                            <option value="">Phrase or stat</option>
                                            {Object.entries(endingDecisions).map(([value, label]) => (
                                                <option key={value} value={value}>{label}</option>
                                            ))}
                                        </select>
                                    </label>
                                    {!ending.decision && (
                                        <TextField
                                            label="Trigger phrase (optional with a stat condition)"
                                            value={ending.phrase}
                                            limit={48}
                                            onChange={(phrase) => edit({ phrase })}
                                        />
                                    )}
                                </div>
                                {stats.length > 0 && (
                                    <ConditionFields
                                        condition={condition}
                                        stats={stats}
                                        onChange={(condition) =>
                                            edit({ condition })
                                        }
                                    />
                                )}
                                <TextField
                                    label="Player hint (optional)"
                                    value={ending.hint ?? ""}
                                    limit={160}
                                    rows={2}
                                    onChange={(hint) => edit({ hint })}
                                />
                                <TextField
                                    label="Epilogue"
                                    value={ending.epilogue}
                                    limit={400}
                                    rows={3}
                                    onChange={(epilogue) => edit({ epilogue })}
                                />
                            </RuleCard>
                        );
                    })}
                    <button
                        type="button"
                        className="creator-button creator-rule-add"
                        disabled={endings.length >= 6}
                        onClick={() =>
                            change({
                                endings: [
                                    ...endings,
                                    {
                                        id: newId(),
                                        title: "",
                                        epilogue: "",
                                        min_turns: 1,
                                        phrase: "",
                                    },
                                ],
                            })
                        }
                    >
                        Add ending
                    </button>
                </div>
            </details>
        </section>
    );
}

function StatPreview({
    stat,
    scenes,
    endings,
}: {
    stat: CreatorStat;
    scenes: CreatorScene[];
    endings: CreatorEnding[];
}) {
    const [value, setValue] = useState(stat.initial);
    const label = (number: number) =>
        number + (stat.unit ? " " + stat.unit : "");
    const outcomes = [
        ...scenes
            .filter((scene) => scene.condition.stat === stat.id)
            .map((scene) => ({
                id: scene.id,
                name: scene.title,
                condition: scene.condition,
                detail: "Scene",
            })),
        ...endings.flatMap((ending) =>
            ending.condition?.stat === stat.id
                ? [
                      {
                          id: ending.id,
                          name: ending.title,
                          condition: ending.condition,
                          detail:
                              "Ending from turn " +
                              ending.min_turns +
                              (ending.phrase
                                  ? " · “" + ending.phrase + "”"
                                  : ""),
                      },
                  ]
                : [],
        ),
    ];
    return (
        <article className="creator-stat-preview">
            <div className="creator-rule-line">
                <strong>{stat.name}</strong>
                <output aria-label={stat.name + " preview value"}>
                    {label(value)}
                </output>
            </div>
            <p>
                Starts at {label(stat.initial)}. Range {stat.min} to {stat.max}.
            </p>
            <input
                type="range"
                aria-label={"Preview " + stat.name}
                min={stat.min}
                max={stat.max}
                value={value}
                onChange={(event) =>
                    setValue(event.currentTarget.valueAsNumber)
                }
            />
            {stat.changes.length > 0 && (
                <div className="creator-stat-actions">
                    {stat.changes.map((change) => (
                        <button
                            type="button"
                            key={change.id}
                            className="creator-button"
                            onClick={() =>
                                setValue((current) =>
                                    Math.min(
                                        stat.max,
                                        Math.max(
                                            stat.min,
                                            current + change.delta,
                                        ),
                                    ),
                                )
                            }
                        >
                            {change.phrase} ({change.delta > 0 ? "+" : ""}
                            {change.delta})
                        </button>
                    ))}
                </div>
            )}
            {outcomes.length > 0 && (
                <ul aria-live="polite">
                    {outcomes.map(({ id, name, condition, detail }) => {
                        const met =
                            condition.operator === "at_least"
                                ? value >= condition.value
                                : condition.operator === "at_most"
                                  ? value <= condition.value
                                  : value === condition.value;
                        return (
                            <li key={id}>
                                <b>{name}</b>
                                <span data-met={met}>
                                    {met
                                        ? "Stat condition met"
                                        : "Stat condition unmet"}
                                </span>
                                <small>
                                    {detail} ·{" "}
                                    {conditionText(condition, [stat])}
                                </small>
                            </li>
                        );
                    })}
                </ul>
            )}
            {value !== stat.initial && (
                <button
                    type="button"
                    className="creator-button"
                    onClick={() => setValue(stat.initial)}
                >
                    Reset {stat.name}
                </button>
            )}
        </article>
    );
}

export function CreatorRulesPreview({
    rules,
    sceneImages,
    speakerNames,
}: {
    rules: CreatorRules;
    sceneImages?: CreatorSceneImage[];
    speakerNames: readonly string[];
}) {
    const {
        keyword_book,
        stats,
        endings,
        scenes = [],
        speaker_agendas,
        keeper_loan,
    } = rules;
    if (
        !keyword_book.length &&
        !stats.length &&
        !endings.length &&
        !scenes.length &&
        !speaker_agendas &&
        !keeper_loan
    )
        return null;
    return (
        <div className="creator-preview-body creator-rule-preview">
            {speaker_agendas && (
                <div>
                    <h3>Character wants and stakes</h3>
                    {castRoles.map((role, index) => {
                        const agenda = speaker_agendas[role];
                        if (!agenda) return null;
                        return (
                            <article key={role}>
                                <strong>{speakerNames[index]}</strong>
                                {agenda.want && (
                                    <p>
                                        <b>Want</b> {agenda.want}
                                    </p>
                                )}
                                {agenda.stakes && (
                                    <p>
                                        <b>Stakes</b> {agenda.stakes}
                                    </p>
                                )}
                                {!!agenda.voice_examples?.length && (
                                    <details>
                                        <summary>
                                            Example dialogue for{" "}
                                            {speakerNames[index]}
                                        </summary>
                                        {agenda.voice_examples.map(
                                            (line, i) => (
                                                <p key={i}>{line}</p>
                                            ),
                                        )}
                                    </details>
                                )}
                            </article>
                        );
                    })}
                </div>
            )}
            {keeper_loan && (
                <div>
                    <h3>Keeper loan</h3>
                    <p>
                        {speakerNames[castRoles.indexOf(keeper_loan.keeper)]}{" "}
                        lends {keeper_loan.resource} after witnessing a repair
                        of {keeper_loan.repair}. Use it on {keeper_loan.use_on}.
                    </p>
                </div>
            )}
            {keyword_book.length > 0 && (
                <div>
                    <h3>Keyword book</h3>
                    {keyword_book.map(({ id, title, phrases, note }) => (
                        <article key={id}>
                            <strong>{title}</strong>
                            <small>{phrases.join(" / ")}</small>
                            <p>{note}</p>
                        </article>
                    ))}
                </div>
            )}
            {stats.length > 0 && (
                <div>
                    <h3>Stats</h3>
                    <p>
                        Try a change to see which scene and ending conditions it
                        meets. Preview values stay here.
                    </p>
                    {stats.map((stat) => (
                        <StatPreview
                            key={stat.id}
                            stat={stat}
                            scenes={scenes}
                            endings={endings}
                        />
                    ))}
                </div>
            )}
            {scenes.length > 0 && (
                <div>
                    <h3>Stat-gated scenes</h3>
                    {scenes.map(({ id, title, text, condition, image_id }) => {
                        const image = sceneImages?.find(
                            ({ id }) => id === image_id,
                        );
                        return (
                            <article key={id}>
                                <strong>{title}</strong>
                                <small>
                                    Appears when{" "}
                                    {conditionText(condition, stats)}.
                                </small>
                                {image && (
                                    <img
                                        className="creator-scene-image"
                                        src={image.src}
                                        alt={image.label}
                                    />
                                )}
                                <p>{text}</p>
                            </article>
                        );
                    })}
                </div>
            )}
            {endings.length > 0 && (
                <div>
                    <h3>Endings</h3>
                    {endings.map(
                        ({
                            id,
                            title,
                            min_turns,
                            decision,
                            phrase,
                            epilogue,
                            condition,
                            hint,
                        }) => (
                            <article key={id}>
                                <strong>{title}</strong>
                                <small>
                                    From turn {min_turns}
                                    {decision && " · " + endingDecisions[decision]}
                                    {phrase &&
                                        " · Trigger phrase “" + phrase + "”"}
                                </small>
                                {condition && (
                                    <small>
                                        Requires{" "}
                                        {conditionText(condition, stats)}.
                                    </small>
                                )}
                                {hint && (
                                    <p>
                                        <b>Player hint</b> {hint}
                                    </p>
                                )}
                                <p>{epilogue}</p>
                            </article>
                        ),
                    )}
                </div>
            )}
        </div>
    );
}
