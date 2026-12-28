import {
    useCallback,
    useEffect,
    useLayoutEffect,
    useMemo,
    useRef,
    useState,
    type RefObject,
} from "react";
import type { PlayView } from "./model";
import { PlayerNotes } from "./PlayerNotes";
import {
    characterIds,
    characterName,
    projectReaderMemory,
    type CharacterId,
    type MemoryEntry,
    type TurnSource,
} from "./reader-memory";

interface MemorySheetProps {
    play: PlayView;
    currentGoal?: string;
    onOpenTurn?: (sequence: number) => void;
    sheetRef?: RefObject<MemorySheetHandle | null>;
}

export interface MemorySheetHandle {
    openPlayer(opener: HTMLButtonElement): void;
    openCharacters(opener: HTMLButtonElement): void;
    openCharacter(id: CharacterId, opener: HTMLButtonElement): void;
}

export const memorySheetId = "lantern-memory-sheet";

function Portrait({ id, name }: { id: CharacterId | "rowan"; name: string }) {
    const [missing, setMissing] = useState(false);
    if (missing) {
        return (
            <span
                className="sheet-portrait sheet-portrait-placeholder"
                aria-hidden
            >
                {name.charAt(0)}
            </span>
        );
    }
    return (
        <img
            className="sheet-portrait"
            src={`/media/${id}.webp`}
            alt=""
            decoding="async"
            onError={() => setMissing(true)}
        />
    );
}

function RecordList({
    title,
    entries,
    empty,
    openTurn,
}: {
    title: string;
    entries: MemoryEntry[];
    empty: string;
    openTurn?: (source: TurnSource) => void;
}) {
    return (
        <section className="sheet-section" aria-label={title}>
            <h3>{title}</h3>
            {entries.length ? (
                <ul className="sheet-records">
                    {entries.map(({ id, source, text }) => (
                        <li key={id}>
                            <span>{text}</span>
                            {source &&
                                (openTurn ? (
                                    <button
                                        type="button"
                                        className="sheet-source"
                                        onClick={() => openTurn(source)}
                                    >
                                        View turn {source.turn}
                                    </button>
                                ) : (
                                    <span className="sheet-dim">
                                        Turn {source.turn}
                                    </span>
                                ))}
                        </li>
                    ))}
                </ul>
            ) : (
                <p className="sheet-dim">{empty}</p>
            )}
        </section>
    );
}

function ScopedMemorySheet({
    play,
    currentGoal,
    onOpenTurn,
    sheetRef,
}: MemorySheetProps) {
    const titleId = `${memorySheetId}-title`;
    const dialog = useRef<HTMLDialogElement>(null);
    const closeButton = useRef<HTMLButtonElement>(null);
    const opener = useRef<HTMLButtonElement | null>(null);
    const [tab, setTab] = useState<"player" | "characters">("player");
    const [selected, setSelected] = useState<CharacterId>("mira");
    const [open, setOpen] = useState(false);
    const player = play.player.self_state;
    const memory = useMemo(() => projectReaderMemory(play), [play]);
    const character = tab === "characters" ? memory.character(selected) : null;
    const name = characterName(selected, play);

    useLayoutEffect(() => {
        const sheet = dialog.current;
        if (open && sheet && !sheet.open) {
            sheet.showModal();
            closeButton.current?.focus();
        }
    }, [open]);

    const show = useCallback(
        (
            which: "player" | "characters",
            from: HTMLButtonElement,
            characterId?: CharacterId,
        ) => {
            const sheet = dialog.current;
            if (!sheet || sheet.open) return;
            opener.current = from;
            if (characterId) setSelected(characterId);
            setTab(which);
            setOpen(true);
        },
        [],
    );

    useEffect(() => {
        if (!sheetRef) return;
        sheetRef.current = {
            openPlayer(from) {
                show("player", from);
            },
            openCharacters(from) {
                show("characters", from);
            },
            openCharacter(id, from) {
                show("characters", from, id);
            },
        };
        return () => {
            sheetRef.current = null;
        };
    }, [sheetRef, show]);

    const openSource = onOpenTurn
        ? (source: TurnSource) => {
              opener.current = null;
              dialog.current?.close();
              onOpenTurn(source.sequence);
          }
        : undefined;

    return (
        <dialog
            id={memorySheetId}
            ref={dialog}
            className="memory-sheet"
            closedby={tab === "characters" ? "any" : "closerequest"}
            aria-labelledby={titleId}
            onClose={() => {
                setOpen(false);
                opener.current?.focus({ preventScroll: true });
                opener.current = null;
            }}
        >
            <header className="sheet-header">
                <h2 id={titleId}>
                    {tab === "player" ? "Player sheet" : "Characters"}
                </h2>
                <button
                    ref={closeButton}
                    type="button"
                    onClick={() => dialog.current?.close()}
                >
                    Close
                </button>
            </header>
            <div className="sheet-body">
                <div hidden={tab !== "player"} className="sheet-content">
                    <div className="sheet-person">
                        <Portrait id="rowan" name={player.name} />
                        <div>
                            <h3>{player.name}</h3>
                            <dl className="sheet-vitals">
                                <div>
                                    <dt>Energy</dt>
                                    <dd>{player.energy}</dd>
                                </div>
                                <div>
                                    <dt>Injuries</dt>
                                    <dd>
                                        {memory.injuries.join(", ") || "None"}
                                    </dd>
                                </div>
                            </dl>
                        </div>
                    </div>
                    <section className="sheet-section">
                        <h3>Current goal</h3>
                        <p>
                            {play.goal?.status === "active"
                                ? play.goal.text
                                : currentGoal || "No active goal."}
                        </p>
                    </section>
                    {memory.goalSources.length > 0 && (
                        <RecordList
                            title="Goal history"
                            entries={memory.goalSources}
                            empty=""
                            openTurn={openSource}
                        />
                    )}
                    <RecordList
                        title="Skills"
                        entries={memory.skills}
                        empty="No skills recorded."
                        openTurn={openSource}
                    />
                    <RecordList
                        title="Inventory"
                        entries={memory.inventory}
                        empty="You are carrying nothing."
                        openTurn={openSource}
                    />
                    <RecordList
                        title="Relationship changes"
                        entries={memory.relationships}
                        empty="No relationship changes recorded."
                        openTurn={openSource}
                    />
                    {memory.discoveries.length > 0 && (
                        <RecordList
                            title="What you discovered"
                            entries={memory.discoveries}
                            empty=""
                            openTurn={openSource}
                        />
                    )}
                    {memory.replies.length > 0 && (
                        <RecordList
                            title="What they told you"
                            entries={memory.replies}
                            empty=""
                            openTurn={openSource}
                        />
                    )}
                    <PlayerNotes
                        storyId={play.scope.story}
                        sharedTitle={{
                            id: "lantern-quay",
                            name: "Lantern Quay",
                        }}
                    />
                </div>
                {character && (
                    <div className="sheet-content">
                        <div
                            className="sheet-cast"
                            role="group"
                            aria-label="Choose a character"
                        >
                            {characterIds.map((id) => {
                                const person = characterName(id, play);
                                return (
                                    <button
                                        key={id}
                                        type="button"
                                        aria-pressed={selected === id}
                                        onClick={() => setSelected(id)}
                                    >
                                        <Portrait id={id} name={person} />
                                        {person}
                                    </button>
                                );
                            })}
                        </div>
                        <div className="sheet-character" key={selected}>
                            <div className="sheet-character-name">
                                <h3>{name}</h3>
                                <p className="sheet-dim">
                                    Your shared history on this branch.
                                </p>
                            </div>
                            <RecordList
                                title="What they know"
                                entries={character.facts}
                                empty="No shared facts recorded."
                                openTurn={openSource}
                            />
                            <RecordList
                                title="What they heard"
                                entries={character.statements}
                                empty="No statements heard."
                                openTurn={openSource}
                            />
                            <RecordList
                                title="What they witnessed"
                                entries={character.experiences}
                                empty="No shared experiences recorded."
                                openTurn={openSource}
                            />
                            <RecordList
                                title="Skills earned"
                                entries={character.skills}
                                empty="No skills earned in your shared history."
                                openTurn={openSource}
                            />
                            <RecordList
                                title="Relationship changes"
                                entries={character.relationships}
                                empty="No relationship changes recorded."
                                openTurn={openSource}
                            />
                        </div>
                    </div>
                )}
            </div>
        </dialog>
    );
}

export function MemorySheet(props: MemorySheetProps) {
    const { story, branch } = props.play.scope;
    return <ScopedMemorySheet key={`${story}:${branch}`} {...props} />;
}
