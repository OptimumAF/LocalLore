import { isCreatorScope } from "./inspection-lenses";
import {
    category,
    categories,
    request as typedRequest,
    sameScope,
    structural,
} from "./model";
import type { Action, FakeMode, Gateway, Request, Scope, State } from "./model";
import {
    checkedJsonV2 as detached,
    checkedPageV2,
    checkedPlaySnapshotV2,
} from "./v2-view-model";
import type {
    InspectionPageV2,
    InspectionQueryV2,
    ObserverV2,
    PlaySnapshotV2,
    RowV2,
    SourceV2,
    ViewV2,
} from "./v2-view-model";

export interface V2PlayContext {
    session: string;
    scope: Scope;
    revision: number;
    player: string;
    view: "play" | "lab";
    observer: ObserverV2;
    persistent: boolean;
    /** OTHER Root work only: own pending/uncertain is exposed separately below. */
    pending: boolean;
    blocked: boolean;
    playMode: "fixture" | "local";
    freeTextProvider?: State["freeTextProvider"];
    inputKind: "action" | "dialogue";
    action: Action;
    fakeMode: FakeMode;
}
export interface V2Receipt {
    request: Request;
    proposal: Record<string, unknown>;
    events: {
        version: number;
        scope: Scope;
        sequence: number;
        turn: string;
        rules: string;
        seed: string;
        story_time: number;
        participants: string[];
        witnesses: string[];
        outcome: Record<string, unknown>;
    }[];
    narration: string;
    play?: Record<string, unknown>;
}
export interface V2TurnStatus {
    turn: string;
    scope: Scope;
    expected_revision: number;
    phase:
        | "queued"
        | "running"
        | "ready"
        | "committed"
        | "cancelled"
        | "failed"
        | "stale";
    error: string | null;
    receipt: V2Receipt | null;
}
export interface V2BoundPage {
    query: InspectionQueryV2;
    page: InspectionPageV2;
}
// Only typed provenance slots can establish a displayed source link. Values,
// statement text and embedded JSON are never searched for source-shaped objects.
function containsSource(row: RowV2, wanted: SourceV2, nested = false): boolean {
    const matches = (source: SourceV2) => {
        if (wanted.kind === "seed")
            return source.kind === "seed" && source.value === wanted.value;
        return (
            wanted.kind === "scoped_event" &&
            source.kind === "scoped_event" &&
            source.value.sequence === wanted.value.sequence &&
            sameScope(source.value.original_scope, wanted.value.original_scope)
        );
    };
    switch (row.kind) {
        case "clock":
        case "field":
        case "relationship":
            return matches(row.source);
        case "knowledge":
        case "promise":
        case "provenance":
            return row.sources.some(matches);
        case "event":
            return matches({
                kind: "scoped_event",
                value: {
                    original_scope: row.event.scope,
                    sequence: row.event.sequence,
                },
            });
        case "scoped_message":
            return (
                wanted.kind === "scoped_event" &&
                sameScope(row.original_scope, wanted.value.original_scope) &&
                row.event_ids.includes(wanted.value.sequence)
            );
        case "change":
            // checkedPageV2 rejects nested changes; keep that bound here too.
            return (
                !nested &&
                [row.before, row.after].some(
                    (side) =>
                        side !== null && containsSource(side, wanted, true),
                )
            );
        case "author_correction":
            return false;
    }
}
export interface V2RetainedTurn {
    session: string;
    request: Request;
    mode: FakeMode;
    cancelRequested: boolean;
}
export interface V2PlayState {
    context: V2PlayContext | null;
    snapshot: PlaySnapshotV2 | null;
    history: V2BoundPage | null;
    inspection: V2BoundPage | null;
    inspectionPaging: V2InspectionPaging;
    draft: string;
    pending: (V2RetainedTurn & { stage: string }) | null;
    uncertain: V2RetainedTurn | null;
    status: V2TurnStatus | null;
    receipt: V2Receipt | null;
    error: string | null;
    notice: string;
    readBusy: boolean;
    queryBusy: boolean;
    source: SourceV2 | null;
    sourceMatched: boolean | null;
}
export interface V2InspectionPaging {
    bound: boolean;
    canPrevious: boolean;
    canNext: boolean;
    retainedPrevious: number;
    earlierOmitted: boolean;
    navigating: "previous" | "next" | null;
}
const emptyInspectionPaging = (): V2InspectionPaging => ({
    bound: false,
    canPrevious: false,
    canNext: false,
    retainedPrevious: 0,
    earlierOmitted: false,
    navigating: null,
});
interface InspectionFrame {
    key: string;
    context: V2PlayContext;
    snapshot: PlaySnapshotV2;
    bound: V2BoundPage;
    query: InspectionQueryV2;
    page: InspectionPageV2;
    identity: string;
    requestCursor: string | null;
    nextCursor: string | null;
    previous: (string | null)[];
    earlierOmitted: boolean;
}
interface InspectionNavigation {
    frame: InspectionFrame;
    direction: "previous" | "next";
}
interface Operation extends V2RetainedTurn {
    player: string;
    key: string;
    retired: boolean;
    started: boolean;
    submitted: boolean;
    terminal: boolean;
    unknown: boolean;
    committed: V2TurnStatus | null;
    terminalStatus: V2TurnStatus | null;
    observedError: string | null;
    refreshed: boolean;
    promise: Promise<void>;
}
const utf8 = (value: string) => new TextEncoder().encode(value).length;
function wire(): never {
    throw Error("Wire");
}
function record(value: unknown): Record<string, unknown> {
    if (!value || typeof value !== "object" || Array.isArray(value)) wire();
    return value as Record<string, unknown>;
}
function exact(value: unknown, keys: string[]) {
    const object = record(value);
    if (Object.keys(object).sort().join("\0") !== [...keys].sort().join("\0"))
        wire();
    return object;
}
function text(value: unknown): string {
    if (typeof value !== "string") wire();
    return value;
}
function integer(value: unknown): number {
    if (!Number.isSafeInteger(value) || (value as number) < 0) wire();
    return value as number;
}
function id(value: unknown): string {
    const result = text(value);
    if (!/^[A-Za-z0-9_-]{1,64}$/.test(result)) wire();
    return result;
}
function scoped(value: unknown): Scope {
    const r = exact(value, ["story", "branch"]);
    return { story: id(r.story), branch: id(r.branch) };
}
function ids(value: unknown): string[] {
    if (!Array.isArray(value)) wire();
    const result = value.map(id);
    if (new Set(result).size !== result.length) wire();
    return result;
}
// Transport shape/binding only. Rust remains the only accepted-outcome validator.
function receipt(value: unknown, request: Request): V2Receipt {
    const r = record(detached(value, 65_536));
    exact(r, [
        "request",
        "proposal",
        "events",
        "narration",
        ...(Object.hasOwn(r, "play") ? ["play"] : []),
    ]);
    if (structural(r.request) !== structural(request)) wire();
    const proposal = exact(r.proposal, [
        "version",
        "scope",
        "turn",
        "expected_revision",
        "commands",
    ]);
    if (
        proposal.version !== 1 ||
        !sameScope(scoped(proposal.scope), request.scope) ||
        proposal.turn !== request.turn ||
        proposal.expected_revision !== request.expected_revision ||
        !Array.isArray(proposal.commands) ||
        proposal.commands.length < 1 ||
        proposal.commands.length > 8
    )
        wire();
    if (!Array.isArray(r.events) || r.events.length < 1 || r.events.length > 8)
        wire();
    r.events.forEach((value, index) => {
        const event = exact(value, [
            "version",
            "scope",
            "sequence",
            "turn",
            "rules",
            "seed",
            "story_time",
            "participants",
            "witnesses",
            "outcome",
        ]);
        if (
            event.version !== 1 ||
            !sameScope(scoped(event.scope), request.scope) ||
            event.turn !== request.turn ||
            integer(event.sequence) !== request.expected_revision + index + 1 ||
            !["fantasy_v1", "narrative_v1"].includes(text(event.rules))
        )
            wire();
        id(event.seed);
        integer(event.story_time);
        ids(event.participants);
        ids(event.witnesses);
        text(record(event.outcome).effect);
    });
    text(r.narration);
    if (Object.hasOwn(r, "play")) {
        const play = record(r.play);
        exact(play, [
            "version",
            "policy",
            "prompt_version",
            "profile",
            "repairs",
            "fallback",
            "narration",
            "stages",
            ...(Object.hasOwn(play, "interpretation")
                ? ["interpretation"]
                : []),
            ...(Object.hasOwn(play, "context") ? ["context"] : []),
            ...(Object.hasOwn(play, "context_policy")
                ? ["context_policy"]
                : []),
            ...(Object.hasOwn(play, "scene") ? ["scene"] : []),
            ...(Object.hasOwn(play, "story_presentation")
                ? ["story_presentation"]
                : []),
        ]);
        if (integer(play.version) > 65535 || typeof play.fallback !== "boolean")
            wire();
        if (
            Object.hasOwn(play, "interpretation") &&
            play.interpretation !== "model_selected" &&
            play.interpretation !== "grounded_fallback"
        )
            wire();
        text(play.policy);
        text(play.prompt_version);
        integer(play.repairs);
        const profile = exact(play.profile, [
            "id",
            "model_sha256",
            "runtime_revision",
            "template_sha256",
            "worker_sha256",
            "profile_manifest_sha256",
            "context_tokens",
            "director_tokens",
            "narrator_tokens",
            "deadline_ms",
            "repair_limit",
        ]);
        for (const key of [
            "id",
            "model_sha256",
            "runtime_revision",
            "template_sha256",
            "worker_sha256",
            "profile_manifest_sha256",
        ])
            text(profile[key]);
        for (const key of [
            "context_tokens",
            "director_tokens",
            "narrator_tokens",
            "deadline_ms",
            "repair_limit",
        ])
            integer(profile[key]);
        const narration = exact(play.narration, [
            "text",
            "event_ids",
            "speaker",
        ]);
        if (
            text(narration.text) !== r.narration ||
            !Array.isArray(narration.event_ids)
        )
            wire();
        narration.event_ids.forEach(integer);
        text(narration.speaker);
        if (!Array.isArray(play.stages)) wire();
        play.stages.forEach((v) => {
            const stage = exact(v, ["stage", "elapsed_ms"]);
            text(stage.stage);
            integer(stage.elapsed_ms);
        });
        // Optional historical/current count provenance is preserved as bounded
        // data; it cannot grant coverage, knowledge or canonical validity.
        if (Object.hasOwn(play, "context")) record(play.context);
        if (Object.hasOwn(play, "context_policy")) text(play.context_policy);
        for (const [field, hash] of [
            ["scene", "frame_sha256"],
            ["story_presentation", "presentation_sha256"],
        ]) {
            if (!Object.hasOwn(play, field)) continue;
            const binding = exact(play[field], ["version", hash]);
            if (
                binding.version !== 1 ||
                !/^[a-f0-9]{64}$/.test(text(binding[hash]))
            )
                wire();
        }
    }
    return r as unknown as V2Receipt;
}
function status(value: unknown, request: Request): V2TurnStatus {
    const r = exact(detached(value, 262_144), [
        "turn",
        "scope",
        "expected_revision",
        "phase",
        "error",
        "receipt",
    ]);
    if (
        r.turn !== request.turn ||
        !sameScope(scoped(r.scope), request.scope) ||
        r.expected_revision !== request.expected_revision ||
        ![
            "queued",
            "running",
            "ready",
            "committed",
            "cancelled",
            "failed",
            "stale",
        ].includes(text(r.phase)) ||
        (r.error !== null && !categories.has(text(r.error)))
    )
        wire();
    if (r.phase === "committed") r.receipt = receipt(r.receipt, request);
    else if (r.receipt !== null) wire();
    return r as unknown as V2TurnStatus;
}
function context(value: V2PlayContext): V2PlayContext {
    const c = detached(value, 16_384) as V2PlayContext;
    scoped(c.scope);
    id(c.session);
    id(c.player);
    integer(c.revision);
    if (
        !["play", "lab"].includes(c.view) ||
        !["fixture", "local"].includes(c.playMode) ||
        !["action", "dialogue"].includes(c.inputKind) ||
        !["give", "ability", "wait", "dialogue"].includes(c.action) ||
        ![
            "accepted",
            "delayed",
            "malformed",
            "rejected",
            "failed",
            "cancelled",
        ].includes(c.fakeMode) ||
        [c.persistent, c.pending, c.blocked].some((v) => typeof v !== "boolean")
    )
        wire();
    if (c.observer.kind === "character") id(c.observer.id);
    else if (!["player", "omniscient"].includes(c.observer.kind)) wire();
    if (c.freeTextProvider !== undefined && c.freeTextProvider !== null) {
        const provider = exact(c.freeTextProvider, ["provider", "kind"]);
        if (
            provider.provider !== "scene-native-fixture-v1" ||
            provider.kind !== "synthetic_fixture"
        )
            wire();
    }
    return c;
}
const lens = (c: V2PlayContext): ObserverV2 =>
    c.view === "play" ? { kind: "player" } : c.observer;

export class V2PlayController {
    private state: V2PlayState = {
        context: null,
        snapshot: null,
        history: null,
        inspection: null,
        inspectionPaging: emptyInspectionPaging(),
        draft: "",
        pending: null,
        uncertain: null,
        status: null,
        receipt: null,
        error: null,
        notice: "",
        readBusy: false,
        queryBusy: false,
        source: null,
        sourceMatched: null,
    };
    private listeners = new Set<() => void>();
    private key = "none";
    private readSequence = 0;
    private querySequence = 0;
    private historySequence = 0;
    private refreshSequence = 0;
    // Only current-object references and at most32 predecessor cursors. No old
    // rows, pages, receipts or observer bodies are retained for navigation.
    private inspectionFrame: InspectionFrame | null = null;
    private inspectionNavigation: "previous" | "next" | null = null;
    private inspectionRead: number | null = null;
    private turn = 0;
    private active: Operation | null = null;
    private retained: Operation | null = null;
    private disposed = false;
    constructor(
        private gateway: Gateway,
        private refreshRoot: () => Promise<void>,
        private prefix = `v2-${crypto.randomUUID()}`,
    ) {
        if (!/^[A-Za-z0-9_-]{1,48}$/.test(prefix)) throw Error("Wire");
    }
    get = () => this.state;
    subscribe = (listener: () => void) => {
        this.listeners.add(listener);
        return () => {
            this.listeners.delete(listener);
        };
    };
    private patch(patch: Partial<V2PlayState>) {
        if (this.disposed) return;
        this.state = { ...this.state, ...patch };
        for (const listener of this.listeners) listener();
    }
    private current(key: string) {
        return !this.disposed && this.key === key;
    }
    private queryIdentity(value: InspectionQueryV2) {
        const { cursor: _cursor, ...identity } = detached(
            value,
            24_576,
        ) as InspectionQueryV2;
        return structural(identity);
    }
    private frameMatches(frame: InspectionFrame) {
        const c = this.state.context,
            snapshot = this.state.snapshot;
        if (
            this.disposed ||
            this.inspectionFrame !== frame ||
            !c ||
            !snapshot ||
            this.key !== frame.key ||
            c !== frame.context ||
            snapshot !== frame.snapshot ||
            this.state.inspection !== frame.bound ||
            frame.bound.query !== frame.query ||
            frame.bound.page !== frame.page
        )
            return false;
        try {
            const checked = context(c);
            if (structural(checked) !== frame.key) return false;
            const native = checkedPlaySnapshotV2(
                snapshot,
                checked.scope,
                checked.revision,
            );
            if (native.player.observer !== checked.player) return false;
            const query = detached(frame.query, 24_576) as InspectionQueryV2;
            const page = checkedPageV2(
                frame.page,
                query,
                checked.player,
                checked.view === "lab" && isCreatorScope(checked.scope)
                    ? "lab-history-recheck" : undefined,
            );
            return (
                this.queryIdentity(query) === frame.identity &&
                query.cursor === frame.requestCursor &&
                page.next_cursor === frame.nextCursor
            );
        } catch {
            return false;
        }
    }
    private pagingState(busy = this.state.queryBusy || this.state.readBusy) {
        const frame = this.inspectionFrame;
        if (!frame) return emptyInspectionPaging();
        const navigating = this.inspectionNavigation;
        return {
            bound: true,
            canPrevious: !busy && !navigating && frame.previous.length > 0,
            canNext: !busy && !navigating && frame.nextCursor !== null,
            retainedPrevious: frame.previous.length,
            earlierOmitted: frame.earlierOmitted,
            navigating,
        } satisfies V2InspectionPaging;
    }
    resetInspectionPaging() {
        if (this.disposed) return;
        this.querySequence++;
        this.inspectionFrame = null;
        this.inspectionNavigation = null;
        this.inspectionRead = null;
        this.patch({
            inspectionPaging: emptyInspectionPaging(),
            queryBusy: false,
            source: null,
            sourceMatched: null,
        });
    }
    private navigableFrame() {
        const frame = this.inspectionFrame;
        if (!frame || this.disposed) return null;
        if (!this.frameMatches(frame)) {
            this.resetInspectionPaging();
            return null;
        }
        if (
            this.inspectionNavigation ||
            this.inspectionRead !== null ||
            this.state.queryBusy ||
            this.state.readBusy
        )
            return null;
        return frame;
    }
    previousInspectionPage(): Promise<V2BoundPage | null> {
        const frame = this.navigableFrame();
        if (!frame || frame.previous.length === 0) return Promise.resolve(null);
        return this.query(
            {
                view: frame.query.view,
                atRevision: frame.query.at_revision,
                search: frame.query.search,
            },
            "inspection",
            frame.previous.at(-1)!,
            { frame, direction: "previous" },
        );
    }
    private presenting(op: Operation) {
        return !op.retired && this.current(op.key);
    }
    private retainedValue(op: Operation): V2RetainedTurn {
        return {
            session: op.session,
            request: structuredClone(op.request),
            mode: op.mode,
            cancelRequested: op.cancelRequested,
        };
    }
    private unresolved(op: Operation) {
        if (op.terminal || op.committed) return;
        op.unknown = true;
        this.patch({
            uncertain: this.retainedValue(op),
            notice: "Original turn unresolved. Read status or explicitly resume this exact request; another turn is blocked.",
        });
    }
    selectedContextChanged(value: V2PlayContext | null) {
        if (this.disposed) return;
        let next: V2PlayContext | null;
        try {
            next = value ? context(value) : null;
        } catch {
            next = null;
        }
        const key = structural(next);
        if (key === this.key) return;
        const previous = this.state.context;
        const sameIdentity =
            !!next &&
            !!previous &&
            next.session === previous.session &&
            sameScope(next.scope, previous.scope) &&
            next.player === previous.player;
        const ownCommitted = this.retained?.committed;
        const candidateReceipt =
            this.state.receipt ??
            (this.retained &&
            next &&
            this.retained.session === next.session &&
            sameScope(this.retained.request.scope, next.scope) &&
            this.retained.player === next.player
                ? (ownCommitted?.receipt ?? null)
                : null);
        const receiptHead = candidateReceipt?.events.at(-1)?.sequence ?? 0;
        const keepReceipt =
            sameIdentity &&
            next?.view === "play" &&
            previous?.view === "play" &&
            next.revision >= receiptHead &&
            structural(next.observer) === structural(previous.observer);
        this.key = key;
        this.readSequence++;
        this.querySequence++;
        this.historySequence++;
        this.inspectionFrame = null;
        this.inspectionNavigation = null;
        this.inspectionRead = null;
        if (this.retained && !this.retained.terminal) {
            this.retained.retired = true;
            this.retained.unknown = true;
        }
        this.patch({
            context: next,
            snapshot: null,
            history: null,
            inspection: null,
            inspectionPaging: emptyInspectionPaging(),
            readBusy: false,
            queryBusy: false,
            source: null,
            sourceMatched: null,
            draft: sameIdentity ? this.state.draft : "",
            receipt: keepReceipt ? candidateReceipt : null,
            status:
                keepReceipt && candidateReceipt
                    ? (ownCommitted ?? this.state.status)
                    : null,
            error: value && !next ? "Wire" : null,
            uncertain:
                this.retained && !this.retained.terminal
                    ? this.retainedValue(this.retained)
                    : null,
            notice:
                this.retained && !this.retained.terminal
                    ? "Original turn retained across context change. Its outcome is unresolved."
                    : "",
        });
    }
    setDraft(draft: string) {
        if (utf8(draft) > 2048) {
            this.patch({ error: "TooLarge" });
            return;
        }
        this.patch({ draft });
    }
    async refresh(reconcile = true) {
        const original = this.state.context;
        if (!original || this.disposed) return;
        const refresh = ++this.refreshSequence,
            originalKey = this.key;
        this.querySequence++;
        this.inspectionFrame = null;
        this.inspectionNavigation = null;
        this.inspectionRead = null;
        this.patch({
            readBusy: true,
            queryBusy: false,
            inspectionPaging: emptyInspectionPaging(),
            source: null,
            sourceMatched: null,
        });
        // Reset/pending subscribers can retire this refresh before any I/O.
        if (
            !this.current(originalKey) ||
            this.state.context !== original ||
            refresh !== this.refreshSequence
        )
            return;
        if (reconcile) {
            try {
                await this.refreshRoot();
            } catch (error) {
                if (
                    this.current(originalKey) &&
                    this.state.context === original &&
                    refresh === this.refreshSequence
                )
                    this.patch({ readBusy: false, error: category(error) });
                return;
            }
            const selected = this.state.context;
            if (
                this.disposed ||
                refresh !== this.refreshSequence ||
                !selected ||
                selected.session !== original.session ||
                !sameScope(selected.scope, original.scope) ||
                selected.player !== original.player
            )
                return;
        }
        const c = this.state.context,
            key = this.key,
            sequence = ++this.readSequence;
        if (!c || this.disposed || refresh !== this.refreshSequence) return;
        const owns = () =>
            this.current(key) &&
            this.state.context === c &&
            sequence === this.readSequence &&
            refresh === this.refreshSequence;
        this.patch({ readBusy: true, error: null });
        try {
            if (!owns()) return;
            const value = await this.gateway.call({
                op: "play_snapshot_v2",
                session: c.session,
                scope: c.scope,
                expected_revision: c.revision,
            });
            const snapshot = checkedPlaySnapshotV2(value, c.scope, c.revision);
            if (snapshot.player.observer !== c.player) wire();
            if (!owns()) return;
            this.patch({ snapshot });
            if (!owns()) return;
            await this.query(
                { view: "history", atRevision: null, search: "" },
                "history",
            );
        } catch (error) {
            if (owns()) this.patch({ error: category(error) });
        } finally {
            if (owns()) this.patch({ readBusy: false });
        }
    }
    private async query(
        options: { view: ViewV2; atRevision: number | null; search: string },
        channel: "history" | "inspection",
        cursor: string | null = null,
        navigation?: InspectionNavigation,
    ): Promise<V2BoundPage | null> {
        const c = this.state.context,
            key = this.key,
            snapshot = this.state.snapshot;
        if (this.disposed) return null;
        const inspection = channel === "inspection";
        const sequence = inspection
            ? ++this.querySequence
            : ++this.historySequence;
        if (inspection && !navigation) {
            // Even an invalid fresh query retires the old chain before its
            // pending/error notification. The old body keeps its own binding.
            this.inspectionFrame = null;
            this.inspectionNavigation = null;
            this.inspectionRead = null;
        }
        if (!c || !snapshot || (inspection && this.state.readBusy)) {
            if (inspection)
                this.patch({
                    queryBusy: false,
                    inspectionPaging: emptyInspectionPaging(),
                    source: null,
                    sourceMatched: null,
                });
            return null;
        }
        if (
            typeof options.search !== "string" ||
            utf8(options.search) > 256 ||
            /[\u0000-\u001f\u007f-\u009f]/.test(options.search) ||
            (options.atRevision !== null &&
                (!Number.isSafeInteger(options.atRevision) ||
                    options.atRevision < 0 ||
                    options.atRevision > c.revision))
        ) {
            this.patch({
                error: "InvalidRequest",
                ...(inspection
                    ? {
                          queryBusy: false,
                          inspectionPaging: emptyInspectionPaging(),
                          source: null,
                          sourceMatched: null,
                      }
                    : {}),
            });
            return null;
        }
        let published: InspectionFrame | null = null;
        const owns = () => {
            if (
                !this.current(key) ||
                this.state.context !== c ||
                this.state.snapshot !== snapshot ||
                sequence !==
                    (inspection ? this.querySequence : this.historySequence)
            )
                return false;
            try {
                if (structural(context(c)) !== key) return false;
                if (published) return this.frameMatches(published);
                return (
                    !navigation ||
                    (this.inspectionNavigation === navigation.direction &&
                        this.frameMatches(navigation.frame))
                );
            } catch {
                return false;
            }
        };
        const query: InspectionQueryV2 = {
            version: 2,
            scope: { ...c.scope },
            expected_head: c.revision,
            at_revision: options.atRevision,
            observer: structuredClone(lens(c)),
            view: options.view,
            cursor,
            limit: 64,
            search: options.search,
        };
        if (inspection) {
            this.inspectionNavigation = navigation?.direction ?? null;
            this.inspectionRead = sequence;
            this.patch({
                queryBusy: true,
                inspectionPaging: this.pagingState(true),
                error: null,
                source: null,
                sourceMatched: null,
            });
        }
        let result: V2BoundPage | null = null;
        try {
            // Pending notification can synchronously navigate, dispose or start
            // a newer read. Retire before dispatch, not only after its reply.
            if (!owns()) return null;
            const value = await this.gateway.call({
                op: "inspection_query",
                session: c.session,
                query,
            });
            if (!owns()) return null;
            const page = checkedPageV2(
                value,
                query,
                c.player,
                c.view === "lab" && isCreatorScope(c.scope)
                    ? "lab-history" : undefined,
            );
            if (!owns()) return null;
            result = { query, page };
            if (inspection) {
                let previous = navigation ? [...navigation.frame.previous] : [];
                let earlierOmitted = navigation?.frame.earlierOmitted ?? false;
                if (navigation?.direction === "next") {
                    previous.push(navigation.frame.requestCursor);
                    if (previous.length > 32) {
                        previous = previous.slice(-32);
                        earlierOmitted = true;
                    }
                } else if (navigation) previous.pop();
                if (cursor === null) earlierOmitted = false;
                published = {
                    key,
                    context: c,
                    snapshot,
                    bound: result,
                    query,
                    page,
                    identity: this.queryIdentity(query),
                    requestCursor: cursor,
                    nextCursor: page.next_cursor,
                    previous,
                    earlierOmitted,
                };
                this.inspectionFrame = published;
            }
            this.patch(
                inspection
                    ? {
                          inspection: result,
                          inspectionPaging: this.pagingState(true),
                      }
                    : { history: result },
            );
            // Result notification may retire this page before a caller uses it.
            if (!owns()) return null;
        } catch (error) {
            if (owns()) this.patch({ error: category(error) });
            return null;
        } finally {
            if (
                inspection &&
                this.current(key) &&
                this.state.context === c &&
                sequence === this.querySequence
            ) {
                if (!owns()) this.inspectionFrame = null;
                this.inspectionNavigation = null;
                this.inspectionRead = null;
                this.patch({
                    queryBusy: false,
                    inspectionPaging: this.pagingState(this.state.readBusy),
                });
            }
        }
        // The final busy notification is synchronous too. Never return a page
        // retired there even when its earlier result notification was current.
        return result &&
            owns() &&
            (channel === "history"
                ? this.state.history
                : this.state.inspection) === result
            ? result
            : null;
    }
    readQuery(options: {
        view: ViewV2;
        atRevision: number | null;
        search: string;
    }) {
        return this.query(options, "inspection");
    }
    async traceReceipt(candidate: V2Receipt): Promise<V2BoundPage | null> {
        const c = this.state.context,
            snapshot = this.state.snapshot,
            key = this.key;
        if (
            !c ||
            !snapshot ||
            this.disposed ||
            !candidate ||
            candidate !== this.state.receipt ||
            c.view !== "play" ||
            c.observer.kind !== "player"
        )
            return null;
        let end: number;
        try {
            // Validate the existing current snapshot and receipt transports;
            // canonical acceptance and historical boundaries remain Rust's job.
            if (structural(c) !== key) return null;
            const native = checkedPlaySnapshotV2(snapshot, c.scope, c.revision);
            if (native.player.observer !== c.player) return null;
            const request = candidate.request;
            if (
                request.version !== 1 ||
                !sameScope(scoped(request.scope), c.scope)
            )
                return null;
            id(request.turn);
            const base = integer(request.expected_revision);
            const checked = receipt(candidate, request);
            end = integer(checked.events.at(-1)!.sequence);
            if (end === 0 || end <= base || end > c.revision) return null;
        } catch {
            return null;
        }
        const pending = this.query(
            { view: "turn_diff", atRevision: end, search: "" },
            "inspection",
        );
        const sequence = this.querySequence;
        const result = await pending;
        return result &&
            this.current(key) &&
            this.state.context === c &&
            this.state.receipt === candidate &&
            sequence === this.querySequence &&
            this.state.inspection === result
            ? result
            : null;
    }
    async traceRecordedTurn(
        row: Extract<RowV2, { kind: "scoped_message" }>,
        from: V2BoundPage,
    ): Promise<V2BoundPage | null> {
        const c = this.state.context,
            snapshot = this.state.snapshot,
            key = this.key;
        if (
            !c ||
            !snapshot ||
            this.disposed ||
            !row ||
            !from ||
            c.view !== "play" ||
            c.observer.kind !== "player" ||
            (from !== this.state.history && from !== this.state.inspection)
        )
            return null;
        let end: number;
        try {
            if (structural(c) !== key) return null;
            const native = checkedPlaySnapshotV2(snapshot, c.scope, c.revision);
            if (native.player.observer !== c.player) return null;
            const index = from.page.rows.indexOf(row);
            if (
                index < 0 ||
                from.query.view !== "history" ||
                from.page.view !== "history" ||
                from.query.observer.kind !== "player" ||
                from.page.privacy !== "player_visible" ||
                !sameScope(scoped(from.query.scope), c.scope) ||
                from.query.expected_head !== c.revision
            )
                return null;
            // Recheck mutable transports, retaining actual object membership.
            // Query2 owns completed boundaries and original ancestor branches;
            // no base revision or receipt is reconstructed from this row.
            const page = checkedPageV2(from.page, from.query, c.player);
            const recorded = page.rows[index];
            if (
                recorded.kind !== "scoped_message" ||
                recorded.message_kind !== "narration" ||
                recorded.origin !== "recorded_message" ||
                recorded.original_scope.story !== c.scope.story ||
                recorded.event_ids.length === 0 ||
                recorded.event_ids.some(
                    (sequence, index, ids) =>
                        !Number.isSafeInteger(sequence) ||
                        sequence < 1 ||
                        (index > 0 && sequence !== ids[index - 1] + 1),
                )
            )
                return null;
            end = recorded.event_ids.at(-1)!;
            if (end > page.revision || end > c.revision) return null;
        } catch {
            return null;
        }
        const pending = this.query(
            { view: "turn_diff", atRevision: end, search: "" },
            "inspection",
        );
        const sequence = this.querySequence;
        const result = await pending;
        return result &&
            this.current(key) &&
            this.state.context === c &&
            sequence === this.querySequence &&
            this.state.inspection === result
            ? result
            : null;
    }
    page(cursor: string, channel: "history" | "inspection" = "inspection") {
        if (channel === "inspection") {
            const frame = this.navigableFrame();
            if (!frame) return Promise.resolve(null);
            if (frame.nextCursor === null || cursor !== frame.nextCursor) {
                this.patch({ error: "InvalidCursor" });
                return Promise.resolve(null);
            }
            return this.query(
                {
                    view: frame.query.view,
                    atRevision: frame.query.at_revision,
                    search: frame.query.search,
                },
                "inspection",
                cursor,
                { frame, direction: "next" },
            );
        }
        const bound = this.state.history;
        if (!bound || cursor !== bound.page.next_cursor) {
            this.patch({ error: "InvalidCursor" });
            return Promise.resolve(null);
        }
        return this.query(
            {
                view: bound.query.view,
                atRevision: bound.query.at_revision,
                search: bound.query.search,
            },
            channel,
            cursor,
        );
    }
    async source(source: SourceV2, from?: V2BoundPage) {
        const c = this.state.context,
            key = this.key;
        if (!c || source.kind === "withheld") return;
        if (
            from &&
            ((from !== this.state.history && from !== this.state.inspection) ||
                !from.page.rows.some((row) => containsSource(row, source)))
        ) {
            this.patch({ error: "Scope" });
            return;
        }
        if (
            source.kind === "scoped_event" &&
            (source.value.original_scope.story !== c.scope.story ||
                !Number.isSafeInteger(source.value.sequence) ||
                source.value.sequence < 1 ||
                source.value.sequence > c.revision)
        ) {
            this.patch({ error: "Scope" });
            return;
        }
        const atRevision = from
            ? from.query.at_revision
            : (this.state.inspection?.query.at_revision ?? null);
        const pending = this.query(
            source.kind === "seed"
                ? { view: "profiles", atRevision: 0, search: "" }
                : {
                      view: "history",
                      atRevision,
                      search: `"sequence":${source.value.sequence},`,
                  },
            "inspection",
        );
        const sequence = this.querySequence;
        const result = await pending;
        if (
            !result ||
            !this.current(key) ||
            this.state.context !== c ||
            sequence !== this.querySequence ||
            this.state.inspection !== result
        )
            return;
        const matched =
            source.kind === "scoped_event" &&
            result.page.rows.some(
                (row) =>
                    row.kind === "event" &&
                    row.event.sequence === source.value.sequence &&
                    sameScope(row.event.scope, source.value.original_scope),
            );
        this.patch({
            source: structuredClone(source),
            sourceMatched: matched,
            notice:
                source.kind === "seed"
                    ? "Seed-era profiles; no additional source identity is inferred."
                    : matched
                      ? "Matched actual original-scope event within the selected timeline and observer."
                      : "Original-scope event is not present in this permitted page; no substitute source is asserted.",
        });
    }
    private control(
        op: Operation,
        command: "prepare" | "commit" | "cancel" | "turn_status",
    ) {
        return this.gateway
            .call({
                op: command,
                session: op.session,
                scope: { ...op.request.scope },
                turn: op.request.turn,
            })
            .then((value) => status(value, op.request));
    }
    private accept(op: Operation, value: V2TurnStatus) {
        if (op.committed) return op.committed;
        if (op.terminalStatus && value.phase !== "committed")
            return op.terminalStatus;
        if (value.phase === "committed") op.committed = value;
        op.terminal = ["committed", "cancelled", "failed", "stale"].includes(
            value.phase,
        );
        if (op.terminal) {
            op.unknown = false;
            op.terminalStatus = value;
        }
        if (this.retained === op && op.terminal)
            this.patch({ uncertain: null });
        if (this.presenting(op)) {
            const committed = value.phase === "committed";
            const earlierError =
                value.phase === "failed" && value.error === null
                    ? op.observedError
                    : null;
            this.patch({
                status: value,
                receipt: committed ? value.receipt : this.state.receipt,
                error:
                    committed || value.phase === "cancelled"
                        ? null
                        : (value.error ??
                          earlierError ??
                          (value.phase === "failed" || value.phase === "stale"
                              ? value.phase
                              : null)),
                notice: committed
                    ? this.state.context?.persistent
                        ? "Committed and saved by Rust."
                        : "Committed by Rust; progress is in memory."
                    : value.phase === "cancelled"
                      ? "Rust reports this original turn cancelled."
                      : earlierError
                        ? `Rust reports failed. Earlier native error for this original operation: ${earlierError}; the saved status has no retained cause.`
                        : (value.error ?? value.phase),
                pending: op.terminal ? null : this.state.pending,
            });
            if (
                committed &&
                ["dialogue", "free_text"].includes(op.request.intent.kind)
            ) {
                const intent = op.request.intent as {
                    kind: string;
                    value: { text: string };
                };
                if (this.state.draft === intent.value.text)
                    this.patch({ draft: "" });
            }
        }
        return value;
    }
    private async drive(op: Operation, admission: boolean) {
        try {
            let result: V2TurnStatus;
            if (!this.presenting(op) || (op.cancelRequested && !op.started)) {
                if (op.started) this.unresolved(op);
                else {
                    op.terminal = true;
                    op.unknown = false;
                    this.patch({
                        uncertain: null,
                        notice: "This local request was not submitted. No canonical cancellation is claimed.",
                    });
                }
                return;
            }
            if (admission) {
                op.started = true;
                const value = await this.gateway.call(
                    op.request.intent.kind === "free_text"
                        ? {
                              op: "free_text",
                              session: op.session,
                              request: structuredClone(op.request),
                          }
                        : {
                              op: "submit",
                              session: op.session,
                              request: structuredClone(op.request),
                              mode: op.mode,
                          },
                );
                result = status(value, op.request);
                op.submitted = true;
            } else {
                try {
                    result = await this.control(op, "turn_status");
                    op.submitted = true;
                } catch (error) {
                    if (
                        category(error) !== "UnknownTurn" ||
                        !this.presenting(op)
                    )
                        throw error;
                    op.started = true;
                    const value = await this.gateway.call(
                        op.request.intent.kind === "free_text"
                            ? {
                                  op: "free_text",
                                  session: op.session,
                                  request: structuredClone(op.request),
                              }
                            : {
                                  op: "submit",
                                  session: op.session,
                                  request: structuredClone(op.request),
                                  mode: op.mode,
                              },
                    );
                    result = status(value, op.request);
                    op.submitted = true;
                }
            }
            result = this.accept(op, result);
            if (op.terminal) {
                await this.afterTerminal(op);
                return;
            }
            if (op.cancelRequested) {
                result = this.accept(op, await this.control(op, "cancel"));
                if (op.terminal) await this.afterTerminal(op);
                else this.unresolved(op);
                return;
            }
            if (!this.presenting(op)) {
                this.unresolved(op);
                return;
            }
            if (result.phase === "queued") {
                this.patch({
                    pending: { ...this.retainedValue(op), stage: "preparing" },
                });
                if (!this.presenting(op)) {
                    this.unresolved(op);
                    return;
                }
                result = this.accept(op, await this.control(op, "prepare"));
            }
            if (op.terminal) {
                await this.afterTerminal(op);
                return;
            }
            if (op.cancelRequested) {
                this.accept(op, await this.control(op, "cancel"));
                if (op.terminal) await this.afterTerminal(op);
                else this.unresolved(op);
                return;
            }
            if (!this.presenting(op)) {
                this.unresolved(op);
                return;
            }
            if (result.phase === "ready") {
                this.patch({
                    pending: { ...this.retainedValue(op), stage: "committing" },
                });
                if (!this.presenting(op) || op.cancelRequested) {
                    this.unresolved(op);
                    return;
                }
                result = this.accept(op, await this.control(op, "commit"));
            }
            if (op.terminal) await this.afterTerminal(op);
            else this.unresolved(op);
        } catch (error) {
            if (!op.committed) {
                const observed = category(error);
                if (!["Transport", "Wire"].includes(observed))
                    op.observedError = observed;
                this.unresolved(op);
                if (this.presenting(op)) this.patch({ error: observed });
            }
        }
    }
    private async afterTerminal(op: Operation) {
        if (!op.committed || op.refreshed || !this.presenting(op)) return;
        op.refreshed = true;
        await this.refresh();
    }
    private start(op: Operation, admission: boolean) {
        // Install the promise and reservation before a subscriber can reenter.
        this.active = op;
        this.retained = op;
        op.promise = Promise.resolve()
            .then(() => this.drive(op, admission))
            .finally(() => {
                if (this.active === op) {
                    this.active = null;
                    this.patch({ pending: null });
                }
            });
        this.patch({
            pending: {
                ...this.retainedValue(op),
                stage: admission ? "submitting" : "recovering",
            },
            uncertain: op.unknown ? this.retainedValue(op) : null,
            error: null,
        });
        return op.promise;
    }
    send(): Promise<void> {
        if (this.active) return this.active.promise;
        const c = this.state.context;
        if (this.retained && !this.retained.terminal) {
            this.patch({
                error: "Busy",
                notice: "Resolve the original exact turn before admitting another.",
            });
            return Promise.resolve();
        }
        if (!c || !this.state.snapshot) {
            this.patch({ error: "SessionRequired" });
            return Promise.resolve();
        }
        if (c.view !== "play" || c.pending || c.blocked || this.disposed) {
            this.patch({ error: "Busy" });
            return Promise.resolve();
        }
        if (
            (c.playMode === "local" || c.action === "dialogue") &&
            !this.state.draft.trim()
        ) {
            this.patch({ error: "DraftRequired" });
            return Promise.resolve();
        }
        const turn = `${this.prefix}-${++this.turn}`;
        const request: Request =
            c.playMode === "local"
                ? {
                      version: 1,
                      scope: { ...c.scope },
                      turn,
                      expected_revision: c.revision,
                      intent: {
                          kind: "free_text",
                          value: { kind: c.inputKind, text: this.state.draft },
                      },
                  }
                : typedRequest(
                      { ...c.scope },
                      turn,
                      c.revision,
                      c.action,
                      this.state.draft,
                  );
        const op: Operation = {
            session: c.session,
            player: c.player,
            request,
            mode: c.fakeMode,
            cancelRequested: false,
            key: this.key,
            retired: false,
            started: false,
            submitted: false,
            terminal: false,
            unknown: false,
            committed: null,
            terminalStatus: null,
            observedError: null,
            refreshed: false,
            promise: Promise.resolve(),
        };
        return this.start(op, true);
    }
    retryExact(): Promise<void> {
        if (this.active) return this.active.promise;
        const op = this.retained,
            c = this.state.context;
        if (
            !op ||
            !c ||
            c.session !== op.session ||
            !sameScope(c.scope, op.request.scope) ||
            c.player !== op.player ||
            c.view !== "play" ||
            c.pending ||
            c.blocked
        ) {
            this.patch({ error: "Scope" });
            return Promise.resolve();
        }
        if (op.terminal) return this.status();
        // Explicit user recovery binds the original request to a fresh view
        // epoch. Its request/body/mode/revision/key are never regenerated.
        op.key = this.key;
        op.retired = false;
        return this.start(op, false);
    }
    async status() {
        const op = this.retained,
            key = this.key;
        if (!op || this.disposed) return;
        try {
            const result = await this.control(op, "turn_status");
            op.submitted = true;
            this.accept(op, result);
            if (op.terminal) await this.afterTerminal(op);
            else this.unresolved(op);
        } catch (error) {
            if (!op.committed) {
                this.unresolved(op);
                if (this.current(key)) this.patch({ error: category(error) });
            }
        }
    }
    async cancel() {
        const op = this.retained;
        if (!op || this.disposed || op.terminal) return;
        op.cancelRequested = true;
        this.patch({
            pending: this.state.pending
                ? {
                      ...this.state.pending,
                      stage: "cancelling",
                      cancelRequested: true,
                  }
                : null,
            uncertain: op.unknown
                ? this.retainedValue(op)
                : this.state.uncertain,
            notice: !op.submitted
                ? "Cancel intent retained locally. Admission acknowledgement is unresolved; no native cancellation is claimed. Read original status."
                : "Cancellation requested for the original native turn.",
        });
        if (!op.submitted) return; // Lost acknowledgement is never claimed cancelled.
        try {
            this.accept(op, await this.control(op, "cancel"));
            if (op.terminal) await this.afterTerminal(op);
            else this.unresolved(op);
        } catch (error) {
            if (!op.committed) {
                this.unresolved(op);
                if (this.presenting(op)) this.patch({ error: category(error) });
            }
        }
    }
    dispose() {
        if (this.retained && !this.retained.terminal) {
            this.retained.retired = true;
            this.retained.unknown = true;
        }
        this.disposed = true;
        this.refreshSequence++;
        this.querySequence++;
        this.inspectionFrame = null;
        this.inspectionNavigation = null;
        this.inspectionRead = null;
        this.state = {
            ...this.state,
            // Retire the exposed owner too: a reset subscriber may dispose
            // before its captured panel handler reaches a local draft setter.
            context: null,
            inspectionPaging: emptyInspectionPaging(),
            queryBusy: false,
            source: null,
            sourceMatched: null,
        };
        this.listeners.clear();
    }
}
