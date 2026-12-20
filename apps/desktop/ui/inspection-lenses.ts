// Stable fixture actor IDs shared by the history and trace inspection lenses.
// Witness status is determined by the scoped records, not by this list.
import type { Scope, State } from "./model";

export interface ActorLens {
    id: string;
    label: string;
}

export interface ActorRosterSource {
    session: string;
    scope: Scope;
    head: number;
    player: string;
}

export interface LabActorRoster {
    key: string;
    status: "loading" | "ready" | "unavailable";
    actors: ActorLens[];
}

export const fixtureActorLenses = [
    { id: "mira", label: "Mira (mira)" },
    { id: "sable", label: "Sable (sable)" },
    { id: "oren", label: "Oren (oren)" },
] as const;

export const isCreatorScope = (scope?: Scope) =>
    scope?.story.startsWith("original-") === true;

export const usesCreatorLenses = (state: State) =>
    isCreatorScope(
        state.sessions.find((s) => s.id === state.selectedId)?.scope,
    );

export function labRosterSource(state: State): ActorRosterSource | null {
    const play = state.playV2;
    const session = state.sessions.find((s) => s.id === state.selectedId);
    if (
        state.disposed ||
        state.view !== "lab" ||
        !play ||
        !session ||
        !isCreatorScope(play.scope) ||
        session.scope.story !== play.scope.story ||
        session.scope.branch !== play.scope.branch ||
        session.revision !== play.revision
    )
        return null;
    return {
        session: session.id,
        scope: { ...play.scope },
        head: play.revision,
        player: play.player.observer,
    };
}

export const labRosterKey = (source: ActorRosterSource) =>
    JSON.stringify([
        source.session,
        source.scope.story,
        source.scope.branch,
        source.head,
        source.player,
    ]);

export function labActorLenses(state: State): readonly ActorLens[] {
    if (state.disposed || state.view !== "lab") return [];
    if (!usesCreatorLenses(state)) return fixtureActorLenses;
    const source = labRosterSource(state);
    return source &&
        state.labActorRoster?.key === labRosterKey(source) &&
        state.labActorRoster.status === "ready"
        ? state.labActorRoster.actors
        : [];
}

export function labLensValue(state: State) {
    const observer = state.observer;
    return !usesCreatorLenses(state) ||
        observer === "player" ||
        observer === "omniscient" ||
        labActorLenses(state).some(({ id }) => id === observer)
        ? observer
        : "";
}
