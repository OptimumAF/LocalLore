/* Generated from Rust host-v1.schema.json. Do not edit. */

export type HostCommand =
    | {
          op: "authoring_capabilities";
      }
    | {
          input: InitialStoryInputV1;
          op: "authoring_begin";
      }
    | {
          job: string;
          op: "authoring_generate";
      }
    | {
          input: InitialStoryInputV1;
          job: string;
          op: "authoring_review";
          proposal: InitialWorldProposalV1;
          title: string;
      }
    | {
          creator_kind?: CreatorKindV1 | null;
          creator_rules?: CreatorRulesV1 | null;
          input: InitialStoryInputV1;
          op: "authoring_manual_review";
          proposal: InitialWorldProposalV1;
          title: string;
      }
    | {
          creation_id: string;
          job: string;
          op: "authoring_create";
          review_sha256: string;
      }
    | {
          job: string;
          op: "authoring_cancel";
      }
    | {
          job: string;
          op: "authoring_status";
      }
    | {
          op: "capabilities";
      }
    | {
          op: "workspace";
      }
    | {
          op: "branches";
          story: string;
      }
    | {
          op: "resume";
          scope: Scope;
      }
    | {
          op: "create";
          seed: string;
      }
    | {
          op: "story_templates";
      }
    | {
          op: "story_template";
          template: string;
      }
    | {
          op: "story_setup";
          player_name?: string | null;
          template: string;
      }
    | {
          op: "story_presentation";
          player_name?: string | null;
          presentation?: StoryPresentationV1 | null;
          template: string;
      }
    | {
          expected_revision: number;
          op: "story_presentation_view";
          scope: Scope;
          session: string;
      }
    | {
          creation_id: string;
          op: "create_named";
          seed_sha256: string;
          template: string;
          title: string;
      }
    | {
          creation_id: string;
          op: "create_configured";
          player_name: string;
          setup_sha256: string;
          template: string;
          template_sha256: string;
          title: string;
      }
    | {
          creation_id: string;
          op: "create_presented";
          player_name: string;
          presentation: StoryPresentationV1;
          setup_sha256: string;
          template: string;
          template_sha256: string;
          title: string;
      }
    | {
          op: "open";
          scope: Scope;
          session: string;
      }
    | {
          op: "close";
          scope: Scope;
          session: string;
      }
    | {
          mode: Mode;
          op: "submit";
          request: Request;
          session: string;
      }
    | {
          op: "prepare";
          scope: Scope;
          session: string;
          turn: string;
      }
    | {
          op: "commit";
          scope: Scope;
          session: string;
          turn: string;
      }
    | {
          op: "cancel";
          scope: Scope;
          session: string;
          turn: string;
      }
    | {
          op: "turn_status";
          scope: Scope;
          session: string;
          turn: string;
      }
    | {
          expected_revision: number;
          observer: string;
          op: "inspect";
          scope: Scope;
          session: string;
      }
    | {
          op: "inspection_query";
          query: Query;
          session: string;
      }
    | {
          op: "inspection_relationship_focus";
          query: Query;
          session: string;
          target: string;
      }
    | {
          enabled: boolean;
          expected_head: number;
          op: "trace_configure";
          scope: Scope;
          session: string;
      }
    | {
          attempt?: number | null;
          base_revision: number;
          expected_head: number;
          observer: Observer;
          op: "trace_read";
          scope: Scope;
          session: string;
          turn?: string | null;
      }
    | {
          attempt: number;
          base_revision: number;
          expected_head: number;
          op: "trace_narration_validation_read_v1";
          scope: Scope;
          session: string;
          turn: string;
      }
    | {
          expected_head: number;
          op: "trace_clear";
          scope: Scope;
          session: string;
      }
    | {
          consent: boolean;
          enabled: boolean;
          expected_head: number;
          op: "trace_capture_configure";
          scope: Scope;
          session: string;
      }
    | {
          attempt: number;
          base_revision: number;
          expected_head: number;
          op: "trace_capture_read";
          scope: Scope;
          session: string;
          turn: string;
      }
    | {
          op: "trace_capture_revoke";
          scope: Scope;
          session: string;
      }
    | {
          op: "model_status";
      }
    | {
          expected_revision: number;
          op: "play_snapshot";
          scope: Scope;
          session: string;
      }
    | {
          expected_revision: number;
          op: "play_snapshot_v2";
          scope: Scope;
          session: string;
      }
    | {
          expected_revision: number;
          op: "play_presentation_v2";
          scope: Scope;
          session: string;
      }
    | {
          op: "free_text";
          request: Request;
          session: string;
      }
    | {
          expected_revision: number;
          op: "snapshot_export";
          scope: Scope;
          session: string;
      };
export type StoryTone = "plain" | "warm" | "brisk";
export type InitialRuleProfileV1 = "fantasy_v1" | "narrative_v1";
export type InitialConfidenceV1 = "uncertain" | "suspected" | "believed";
export type CreatorKindV1 = "story" | "character";
export type CreatorKeeperRoleV1 =
    "lead" | "supporting" | "third" | "fourth" | "fifth" | "sixth";
export type CreatorEndingOperatorV1 = "at_least" | "at_most" | "equals";
export type CreatorEndingDecisionV1 = "witness_signs" | "witness_keeps_private";
export type CreatorMeasurementModeV1 = "visual" | "sound" | "contact" | "count";
export type CreatorComparisonGateV1 =
    "any" | "unchanged" | "inconclusive" | "difference";
export type Mode =
    "accepted" | "delayed" | "malformed" | "rejected" | "failed" | "cancelled";
/**
 * The input selected by the player or resolved through the grounded play flow.
 */
export type Intent =
    | {
          kind: "actions";
          value: Command[];
      }
    | {
          kind: "dialogue";
          value: {
              audience: string[];
              interpretation?: DialogueInterpretation | null;
              text: string;
          };
      }
    | {
          kind: "group_dialogue";
          value: {
              audience: string[];
              interpretation?: DialogueInterpretation | null;
              speaker: string;
              text: string;
          };
      }
    | {
          kind: "thought";
          value: string;
      }
    | {
          kind: "ambiguous";
          value: string;
      }
    | {
          kind: "author_correction";
          value: string;
      }
    | {
          kind: "goal";
          value: PlayerGoalAction;
      }
    | {
          kind: "free_text";
          value: {
              kind: PlayInputKind;
              text: string;
          };
      };
export type Command =
    | {
          item: string;
          op: "give";
          quantity: number;
          to: string;
      }
    | {
          item: string;
          op: "consume";
      }
    | {
          ability: string;
          op: "use_ability";
      }
    | {
          ability: string;
          op: "learn";
      }
    | {
          op: "move";
          to: string;
      }
    | {
          op: "move_alone";
          to: string;
      }
    | {
          audience: string[];
          op: "say";
          text: string;
      }
    | {
          claim_event: number;
          op: "believe";
      }
    | {
          fact: string;
          op: "discover";
      }
    | {
          deadline: number;
          id: string;
          op: "promise";
          return_item?: string | null;
          terms: string;
          to: string;
      }
    | {
          id: string;
          op: "complete_promise";
      }
    | {
          op: "wait";
          ticks: number;
      }
    | {
          id: string;
          op: "goal_interaction";
          text?: string | null;
      };
export type PlayerGoalAction =
    | {
          family: PlayerGoalFamily;
          op: "start";
          rules?: PlayerGoalRules | null;
          target: string;
          text: string;
      }
    | {
          family: PlayerGoalFamily;
          op: "revise";
          rules?: PlayerGoalRules | null;
          target: string;
          text: string;
      }
    | {
          op: "abandon";
      }
    | {
          op: "confirm";
      };
export type PlayerGoalFamily =
    | "passage"
    | "tower"
    | "recover"
    | "teach"
    | "inquiry"
    | "personal"
    | "survey"
    | "commission"
    | "fieldwork"
    | "learn"
    | "work";
export type PlayerGoalRules = "lantern_v2" | "lantern_v3";
export type PlayInputKind = "action" | "dialogue";
export type Observer =
    | {
          kind: "player";
      }
    | {
          id: string;
          kind: "character";
      }
    | {
          kind: "omniscient";
      };
export type View =
    | "profiles"
    | "history"
    | "relationships"
    | "knowledge"
    | "promises"
    | "provenance"
    | "turn_diff"
    | "summaries"
    | "retrieval_indexes";

/**
 * One source of truth for the generated frontend JSON Schema. No arbitrary seed import.
 */
export interface Envelope {
    command: HostCommand;
    version: 1;
}
export interface InitialStoryInputV1 {
    cast: InitialCastHintV1[];
    player_description: string;
    player_name: string;
    premise: string;
    presentation: StoryPresentationV1;
    profile: InitialRuleProfileV1;
    version: number;
}
export interface InitialCastHintV1 {
    description: string;
    name: string;
}
export interface StoryPresentationV1 {
    excluded_phrases: string[];
    tone: StoryTone;
    version: number;
}
export interface InitialWorldProposalV1 {
    beliefs: InitialBeliefV1[];
    characters: InitialCharacterV1[];
    facts: InitialFactV1[];
    locations: InitialLocationV1[];
    player_location: number;
    possessions: InitialPossessionV1[];
    routes: InitialRouteV1[];
    version: number;
}
export interface InitialBeliefV1 {
    believer: number;
    confidence: InitialConfidenceV1;
    text: string;
}
export interface InitialCharacterV1 {
    description: string;
    known_by: number[];
    location: number;
    name: string;
}
export interface InitialFactV1 {
    discoverable_at?: number | null;
    known_by: number[];
    text: string;
}
export interface InitialLocationV1 {
    description: string;
    name: string;
}
export interface InitialPossessionV1 {
    description: string;
    name: string;
    owner: number;
    return_to?: number | null;
}
export interface InitialRouteV1 {
    from: number;
    to: number;
}
/**
 * Local dialogue rules reviewed with an immutable manually authored origin.
 */
export interface CreatorRulesV1 {
    advancement?: CreatorAdvancementRule | null;
    alternate_openings?: CreatorAlternateOpeningV1[];
    endings: CreatorEndingV1[];
    field_equipment?: CreatorFieldInstrumentV1[];
    follow_on?: CreatorFollowOnRule | null;
    keeper_loan?: CreatorKeeperLoanV1 | null;
    keyword_book: CreatorKeywordV1[];
    later_assignments?: CreatorLaterAssignmentRule[];
    practical_objects?: CreatorPracticalObjectV1[];
    scenes?: CreatorSceneV1[];
    speaker_agendas?: CreatorSpeakerAgendasV1 | null;
    stats: CreatorStatV1[];
    timed_arrival_v1?: CreatorTimedArrivalV1 | null;
    timed_arrival_v2?: CreatorTimedArrivalV1 | null;
}
export interface CreatorAdvancementRule {
    ability: string;
    assessment: string;
    assignment_place: string;
    award_stat: string;
    beneficiary?: CreatorKeeperRoleV1 | null;
    effort_stat: string;
    evidence: string;
    evidence_objects?: string[];
    instructor: CreatorKeeperRoleV1;
    invitation: string;
    marks: number;
    result: string;
    xp: number;
    xp_per_level: number;
}
export interface CreatorAlternateOpeningV1 {
    id: string;
    image_id?: string | null;
    opening: string;
    title: string;
}
export interface CreatorEndingV1 {
    condition?: CreatorEndingConditionV1 | null;
    decision?: CreatorEndingDecisionV1 | null;
    epilogue: string;
    hint?: string | null;
    id: string;
    min_turns: number;
    phrase: string;
    title: string;
}
export interface CreatorEndingConditionV1 {
    operator: CreatorEndingOperatorV1;
    stat: string;
    value: number;
}
export interface CreatorFieldInstrumentV1 {
    cost_stat?: string | null;
    limit: string;
    mode: CreatorMeasurementModeV1;
    name: string;
    place?: string | null;
    reads_stat?: string | null;
}
/**
 * A later assignment builds on the ability earned in the original course.
 */
export interface CreatorFollowOnRule {
    evidence: string;
    independent_result: string;
    keeper: CreatorKeeperRoleV1;
    limit: string;
    name: string;
    object: string;
    place: string;
    problem: string;
    supervised_result: string;
    xp: number;
}
export interface CreatorKeeperLoanV1 {
    keeper: CreatorKeeperRoleV1;
    repair: string;
    resource: string;
    use_on: string;
}
export interface CreatorKeywordV1 {
    id: string;
    note: string;
    /**
     * An empty ID selects the default opening. Unscoped notes apply to all openings.
     */
    opening_id?: string | null;
    phrases: string[];
    title: string;
}
/**
 * An assignment published after the keeper's commission. The authority and
 * crew can act on the previous disposition when the player reaches their room.
 */
export interface CreatorLaterAssignmentRule {
    authority: CreatorKeeperRoleV1;
    crew: CreatorKeeperRoleV1[];
    evidence: string;
    held_consequence: string;
    limit: string;
    name: string;
    place: string;
    problem: string;
    released_consequence: string;
    xp: number;
}
export interface CreatorPracticalObjectV1 {
    affordances: string[];
    cost_stat?: string | null;
    keeper?: CreatorKeeperRoleV1 | null;
    name: string;
    place?: string | null;
}
export interface CreatorSceneV1 {
    condition: CreatorEndingConditionV1;
    id: string;
    image_id?: string | null;
    text: string;
    title: string;
}
export interface CreatorSpeakerAgendasV1 {
    fifth?: CreatorSpeakerAgendaV1 | null;
    fourth?: CreatorSpeakerAgendaV1 | null;
    lead?: CreatorSpeakerAgendaV1 | null;
    sixth?: CreatorSpeakerAgendaV1 | null;
    supporting?: CreatorSpeakerAgendaV1 | null;
    third?: CreatorSpeakerAgendaV1 | null;
}
export interface CreatorSpeakerAgendaV1 {
    stakes?: string | null;
    voice_examples?: string[];
    want?: string | null;
}
export interface CreatorStatV1 {
    changes: CreatorStatChangeV1[];
    id: string;
    initial: number;
    max: number;
    min: number;
    name: string;
    unit: string;
}
export interface CreatorStatChangeV1 {
    /**
     * When present, only a committed, direct action can apply this change.
     */
    action?: CreatorActionCheckV1 | null;
    delta: number;
    id: string;
    phrase: string;
}
export interface CreatorActionCheckV1 {
    condition?: CreatorEndingConditionV1 | null;
    field_study?: CreatorFieldStudyV1 | null;
    promise?: string | null;
    refusal: string;
    required_comparison?: CreatorComparisonGateV1 | null;
    required_credit?: string | null;
    required_finding?: string | null;
    speaker?: CreatorKeeperRoleV1 | null;
    success: string;
    trust_witness?: CreatorKeeperRoleV1 | null;
}
export interface CreatorFieldStudyV1 {
    finding: string;
    limit: string;
    observable: string;
    /**
     * Available medium for a voluntary response test, independent of the player's method.
     */
    response_channel?: string | null;
}
/**
 * A cast member arrives from their authored starting place at a story tick.
 */
export interface CreatorTimedArrivalV1 {
    actor: CreatorKeeperRoleV1;
    at: number;
    destination: string;
}
export interface Scope {
    branch: string;
    story: string;
}
export interface Request {
    expected_revision: number;
    intent: Intent;
    scope: Scope;
    turn: string;
    version: number;
}
/**
 * The player's wording and its accepted scene interpretation. The label and model
 * profile record provenance; only the intent's text and audience reach the rules.
 */
export interface DialogueInterpretation {
    label: string;
    model_profile?: string | null;
    original: string;
}
export interface Query {
    at_revision?: number | null;
    cursor?: string | null;
    /**
     * Current authoritative head, even when inspecting a historical completed turn.
     */
    expected_head: number;
    limit: number;
    observer: Observer;
    scope: Scope;
    /**
     * Literal case-insensitive substring of eligible serialized rows; not SQL/FTS syntax.
     */
    search: string;
    version: number;
    view: View;
}
