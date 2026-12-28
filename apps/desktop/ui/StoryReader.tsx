import {
    useEffect,
    useId,
    useRef,
    useState,
    type KeyboardEventHandler,
    type ReactNode,
    type Ref,
    type UIEventHandler,
} from "react";

export function StoryReader({
    header,
    headerArt,
    children,
    composer,
    historyRef,
    onHistoryScroll,
    onHistoryKeyDown,
    historyLabel = "Story and accepted turns",
    className,
}: {
    header: ReactNode;
    headerArt?: { src: string; position?: string };
    children: ReactNode;
    composer: ReactNode;
    historyRef?: Ref<HTMLDivElement>;
    onHistoryScroll?: UIEventHandler<HTMLDivElement>;
    onHistoryKeyDown?: KeyboardEventHandler<HTMLDivElement>;
    historyLabel?: string;
    className?: string;
}) {
    const composerId = useId();
    const footer = useRef<HTMLElement>(null);
    return (
        <section
            id="composer"
            className={["reader-shell", className].filter(Boolean).join(" ")}
            tabIndex={-1}
        >
            <a
                className="skip"
                href={`#${composerId}`}
                onClick={(event) => {
                    event.preventDefault();
                    const field =
                        footer.current?.querySelector<HTMLTextAreaElement>(
                            "textarea:enabled",
                        );
                    const destination = field ?? footer.current;
                    destination?.focus({ preventScroll: true });
                }}
            >
                Skip to reply
            </a>
            <header className="reader-header">
                {headerArt && (
                    <div aria-hidden="true" className="reader-header-art">
                        <img
                            src={headerArt.src}
                            alt=""
                            style={{ objectPosition: headerArt.position }}
                        />
                    </div>
                )}
                <div className="reader-column reader-header-inner">
                    {header}
                </div>
            </header>
            <div
                className="reader-history"
                role="region"
                tabIndex={0}
                aria-label={historyLabel}
                ref={historyRef}
                onScroll={onHistoryScroll}
                onKeyDown={onHistoryKeyDown}
            >
                <div className="reader-column reader-story">{children}</div>
            </div>
            <footer
                className="reader-composer"
                aria-label="Turn composer"
                ref={footer}
                id={composerId}
                tabIndex={-1}
            >
                <div className="reader-column reader-composer-inner">
                    {composer}
                </div>
            </footer>
        </section>
    );
}

export function ReaderTurnOptions({
    children,
    onOpen,
}: {
    children: ReactNode;
    onOpen?: () => void;
}) {
    const trigger = useRef<HTMLElement>(null);
    return (
        <details
            className="reader-turn-options"
            onToggle={(event) => {
                if (event.currentTarget.open) onOpen?.();
            }}
            onKeyDown={(event) => {
                if (
                    event.key !== "Escape" ||
                    event.defaultPrevented ||
                    !event.currentTarget.open
                )
                    return;
                event.preventDefault();
                event.stopPropagation();
                event.currentTarget.open = false;
                trigger.current?.focus();
            }}
        >
            <summary ref={trigger} title="Turn options">
                <span aria-hidden="true" className="reader-turn-options-icon" />
                <span className="sr-only">Turn options</span>
            </summary>
            <div className="reader-turn-options-panel">{children}</div>
        </details>
    );
}

export function StoryComposer({
    draft,
    onDraftChange,
    onDraftSelection,
    onSend,
    onEscape,
    disabled = false,
    draftDisabled = disabled,
    sendDisabled = false,
    invalid = false,
    tools,
    suggestions,
    floatingTools = false,
    status,
    clarification,
    context,
    placeholder = "What do you do or say?",
    label = "Your turn",
    sendLabel = "Send",
    hideDraft = false,
    toolsOpen,
    onToolsOpenChange,
    draftRef,
    id,
    maxLength,
}: {
    draft: string;
    onDraftChange: (value: string) => void;
    onDraftSelection?: (field: HTMLTextAreaElement) => void;
    onSend: () => void;
    onEscape?: () => void;
    disabled?: boolean;
    draftDisabled?: boolean;
    sendDisabled?: boolean;
    invalid?: boolean;
    tools?: ReactNode;
    suggestions?: {
        choices: { text: string; disabled: boolean }[];
        onUse: (text: string) => void;
    };
    floatingTools?: boolean;
    status?: ReactNode;
    clarification?: ReactNode;
    context?: string;
    placeholder?: string;
    label?: string;
    sendLabel?: string;
    hideDraft?: boolean;
    draftRef?: Ref<HTMLTextAreaElement>;
    id?: string;
    maxLength?: number;
    toolsOpen?: boolean;
    onToolsOpenChange?: (open: boolean) => void;
}) {
    const draftId = useId();
    const toolsId = useId();
    const suggestionsId = useId();
    const helpId = useId();
    const compose = useRef<HTMLDivElement>(null);
    const toolButton = useRef<HTMLButtonElement>(null);
    const suggestionsButton = useRef<HTMLButtonElement>(null);
    const inputId = id ?? draftId;
    const [localToolsOpen, setLocalToolsOpen] = useState(false);
    const [suggestionsOpen, setSuggestionsOpen] = useState(false);
    const open = toolsOpen ?? localToolsOpen;
    useEffect(() => {
        const field = compose.current?.querySelector("textarea");
        if (!field || !onDraftSelection) return;
        const capture = () => onDraftSelection(field);
        const captureFocused = () => {
            if (document.activeElement === field) capture();
        };
        // WebView2 can update a textarea range without a React select event,
        // including when an assistive tool or the reader restores a range.
        field.addEventListener("selectionchange", captureFocused);
        field.addEventListener("select", captureFocused);
        field.addEventListener("scroll", captureFocused);
        field.addEventListener("blur", capture);
        window.addEventListener("blur", captureFocused);
        return () => {
            field.removeEventListener("selectionchange", captureFocused);
            field.removeEventListener("select", captureFocused);
            field.removeEventListener("scroll", captureFocused);
            field.removeEventListener("blur", capture);
            window.removeEventListener("blur", captureFocused);
        };
    }, [onDraftSelection, hideDraft]);
    useEffect(() => {
        if (!floatingTools || (!open && !suggestionsOpen)) return;
        function dismissOutside(event: PointerEvent) {
            const target = event.target;
            if (
                !(target instanceof Element) ||
                compose.current?.contains(target) ||
                target.closest('[role="dialog"], dialog')
            )
                return;
            setSuggestionsOpen(false);
            setLocalToolsOpen(false);
            onToolsOpenChange?.(false);
        }
        document.addEventListener("pointerdown", dismissOutside);
        return () =>
            document.removeEventListener("pointerdown", dismissOutside);
    }, [floatingTools, open, suggestionsOpen, onToolsOpenChange]);
    const setOpen = (next: boolean) => {
        setLocalToolsOpen(next);
        onToolsOpenChange?.(next);
    };
    const canSend =
        !disabled && !sendDisabled && !invalid && Boolean(draft.trim());

    return (
        <div
            className="reader-compose"
            ref={compose}
            onKeyDown={(event) => {
                if (
                    event.key !== "Escape" ||
                    event.defaultPrevented ||
                    event.nativeEvent.isComposing
                ) {
                    return;
                }
                if (suggestionsOpen) {
                    event.preventDefault();
                    setSuggestionsOpen(false);
                    suggestionsButton.current?.focus();
                } else if (open) {
                    event.preventDefault();
                    setOpen(false);
                    toolButton.current?.focus();
                } else if (onEscape) {
                    event.preventDefault();
                    onEscape();
                }
            }}
        >
            {status}
            {context && !hideDraft && (
                <p id={helpId + "-context"} className="reader-compose-context">
                    {context}
                </p>
            )}
            <div className="reader-compose-row">
                {!hideDraft && (
                    <form
                        className="reader-compose-form"
                        onSubmit={(event) => {
                            event.preventDefault();
                            if (!canSend) return;
                            const input =
                                event.currentTarget.querySelector("textarea");
                            input?.focus({ preventScroll: true });
                            if (open) setOpen(false);
                            setSuggestionsOpen(false);
                            onSend();
                        }}
                    >
                        <label className="sr-only" htmlFor={inputId}>
                            {label}
                        </label>
                        <textarea
                            id={inputId}
                            ref={draftRef}
                            rows={2}
                            maxLength={maxLength}
                            readOnly={draftDisabled}
                            value={draft}
                            placeholder={placeholder}
                            aria-describedby={
                                context && context !== label
                                    ? `${helpId}-context ${helpId}`
                                    : helpId
                            }
                            aria-invalid={invalid || undefined}
                            onChange={(event) =>
                                onDraftChange(event.target.value)
                            }
                            onKeyDown={(event) => {
                                if (
                                    event.key === "Enter" &&
                                    (event.ctrlKey || event.metaKey) &&
                                    !event.nativeEvent.isComposing &&
                                    event.nativeEvent.keyCode !== 229
                                ) {
                                    event.preventDefault();
                                    if (canSend && !event.repeat)
                                        event.currentTarget.form?.requestSubmit();
                                }
                            }}
                        />
                        <small className="sr-only" id={helpId}>
                            Control or Command and Enter sends your turn.
                        </small>
                        <button
                            className="primary"
                            type="submit"
                            disabled={!canSend}
                        >
                            {sendLabel}
                        </button>
                    </form>
                )}
                {suggestions && (
                    <button
                        ref={suggestionsButton}
                        className="reader-suggestions-toggle"
                        type="button"
                        aria-expanded={suggestionsOpen}
                        aria-controls={suggestionsId}
                        onClick={() => {
                            if (open) setOpen(false);
                            setSuggestionsOpen(!suggestionsOpen);
                        }}
                    >
                        Suggestions
                    </button>
                )}
                {tools && (
                    <button
                        ref={toolButton}
                        className="reader-tools-toggle"
                        type="button"
                        aria-expanded={open}
                        aria-controls={toolsId}
                        onClick={() => {
                            setSuggestionsOpen(false);
                            setOpen(!open);
                        }}
                    >
                        Tools
                    </button>
                )}
            </div>
            {clarification}
            {suggestions && (
                <div
                    className="reader-tools-panel"
                    id={suggestionsId}
                    hidden={!suggestionsOpen}
                >
                    <div
                        className="authored-suggestions"
                        role="group"
                        aria-label="Suggestions for your draft"
                    >
                        {suggestions.choices.map(({ text, disabled }) => (
                            <button
                                key={text}
                                type="button"
                                disabled={disabled}
                                onClick={() => {
                                    setSuggestionsOpen(false);
                                    suggestions.onUse(text);
                                }}
                            >
                                {text.trimEnd()}
                            </button>
                        ))}
                    </div>
                </div>
            )}
            {tools && (
                <div className="reader-tools-panel" id={toolsId} hidden={!open}>
                    {tools}
                </div>
            )}
        </div>
    );
}
