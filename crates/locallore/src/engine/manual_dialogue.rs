use super::*;
use crate::story_authoring::words;

const CLARIFICATION_PROMPT: &str = "Tell me a little more about what you’re trying to find out.";
const LISTENING_PROMPT: &str = "I’m listening. What would you like to do next?";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum CreatorRecipe {
    Legacy,
    // The first two packaged creator policies recorded the input kind but
    // used the same unversioned wire format. Replay admits either only when
    // the full deterministic receipt matches.
    GroundedV1,
    GroundedV2,
    GroundedV3,
    GroundedV4,
    GroundedV5,
    GuidedV5,
    GroundedV6,
    GroundedV7,
    GroundedV8,
    GroundedV9,
    GroundedV10,
    GroundedV11,
    GroundedV12,
    GroundedV13,
    GroundedV14,
    GroundedV15,
    GroundedV16,
    GroundedV17,
    GroundedV18,
    GroundedV19,
    GroundedV20,
    GroundedV21,
    GroundedV22,
    GroundedV23,
    GroundedV24,
    GroundedV25,
    GroundedV26,
    GroundedV27,
    GroundedV28,
    GroundedV29,
    EarlyToolsV29,
    GroundedV30,
    EarlyToolsV30,
    GroundedV31,
    GroundedV32,
    GroundedV33,
    GroundedV34,
    GroundedV35,
    GroundedV36,
    GroundedV37,
    GroundedV38,
    GroundedV39,
    GroundedV40,
    GroundedV41,
    GroundedV42,
    Grounded,
    // The retained receipt freezes which published assignments existed at this turn.
    Watch(u8),
    ContextualWatch(u8),
    WitnessedWatch(u8),
    NegotiatedWatch(u8),
    PracticalWatch(u8),
    PracticalTitle,
    WitnessHandoffWatch(u8),
    WitnessHandoffTitle,
    DirectedHandoffWatch(u8),
    DirectedHandoffTitle,
    OpenTrialWatch(u8),
    OpenTrialTitle,
    ComparativeWatch(u8),
    ComparativeTitle,
    RoleAssentWatch(u8),
    RoleAssentTitle,
    SceneInquiryWatch(u8),
    SceneInquiryTitle,
    ControlledTrialWatch(u8),
    ControlledTrialTitle,
    KeeperCueWatch(u8),
    KeeperCueTitle,
    SceneAccountWatch(u8),
    SceneAccountTitle,
    SceneAccountPlain,
    AttestedWatch(u8),
    AttestedTitle,
    AttestedPlain,
    ReportWatch(u8),
    ReportTitle,
    ReportPlain,
    InitialSetupWatch(u8),
    InitialSetupTitle,
    InitialSetupPlain,
    SituatedWatch(u8),
    SituatedTitle,
    SituatedPlain,
    DirectedSceneWatch(u8),
    DirectedSceneTitle,
    DirectedScenePlain,
    WitnessDirectionWatch(u8),
    WitnessDirectionTitle,
    WitnessDirectionPlain,
    OpenEpisodeWatch(u8),
    OpenEpisodeTitle,
    OpenEpisodePlain,
    SceneContinuationWatch(u8),
    SceneContinuationTitle,
    SceneContinuationPlain,
    VerifiedVoiceWatch(u8),
    VerifiedVoiceTitle,
    VerifiedVoicePlain,
    ObservedActionWatch(u8),
    ObservedActionTitle,
    ObservedActionPlain,
    WitnessedMotionWatch(u8),
    WitnessedMotionTitle,
    WitnessedMotionPlain,
    PairedMotionWatch(u8),
    PairedMotionTitle,
    PairedMotionPlain,
    IndependentMotionWatch(u8),
    IndependentMotionTitle,
    IndependentMotionPlain,
    PositionedMotionWatch(u8),
    PositionedMotionTitle,
    PositionedMotionPlain,
    LocatedMotionWatch(u8),
    LocatedMotionTitle,
    LocatedMotionPlain,
    SituatedAdviceWatch(u8),
    SituatedAdviceTitle,
    SituatedAdvicePlain,
    ScopedReturnWatch(u8),
    ScopedReturnTitle,
    ScopedReturnPlain,
    WorkDivisionWatch(u8),
    WorkDivisionTitle,
    WorkDivisionPlain,
    SeparateWorkWatch(u8),
    SeparateWorkTitle,
    SeparateWorkPlain,
    AddressedWorkWatch(u8),
    AddressedWorkTitle,
    AddressedWorkPlain,
    SpokenDeliveryWatch(u8),
    SpokenDeliveryTitle,
    SpokenDeliveryPlain,
    CoveredShiftWatch(u8),
    CoveredShiftTitle,
    CoveredShiftPlain,
    ReportRelayWatch(u8),
    ReportRelayTitle,
    ReportRelayPlain,
    ConfirmedInspectionWatch(u8),
    ConfirmedInspectionTitle,
    ConfirmedInspectionPlain,
    DetailedInspectionWatch(u8),
    DetailedInspectionTitle,
    DetailedInspectionPlain,
    SecondLookWatch(u8),
    SecondLookTitle,
    SecondLookPlain,
    OfferedLookWatch(u8),
    OfferedLookTitle,
    OfferedLookPlain,
    LivedWatch(u8),
    LivedTitle,
    LivedPlain,
    AddressedPlacesWatch(u8),
    AddressedPlacesTitle,
    AddressedPlacesPlain,
    SpokenTermsWatch(u8),
    SpokenTermsTitle,
    SpokenTermsPlain,
    SignalTermsWatch(u8),
    SignalTermsTitle,
    SignalTermsPlain,
    NamedSignalWatch(u8),
    NamedSignalTitle,
    NamedSignalPlain,
    StudioPledgeWatch(u8),
    StudioPledgeTitle,
    StudioPledgePlain,
    QualifiedActionWatch(u8),
    QualifiedActionTitle,
    QualifiedActionPlain,
    TaskReplyWatch(u8),
    TaskReplyTitle,
    TaskReplyPlain,
    NamedDeedWatch(u8),
    NamedDeedTitle,
    NamedDeedPlain,
    ObserverSetupWatch(u8),
    ObserverSetupTitle,
    ObserverSetupPlain,
    PositionedTrialWatch(u8),
    PositionedTrialTitle,
    PositionedTrialPlain,
    ObserverAccountWatch(u8),
    ObserverAccountTitle,
    ObserverAccountPlain,
    ActiveLoanWatch(u8),
    ActiveLoanTitle,
    ActiveLoanPlain,
    CheckedToolTitle,
    RecalledToolTitle,
    ConsequentialToolTitle,
    AttributedToolTitle,
    ReportableToolTitle,
    ReviewedToolTitle,
    ResponsiveToolTitle,
    InvitationRecallTitle,
    CourseReadbackToolTitle,
    AddressedTaskToolTitle,
    AddressedTaskPlain,
    AddressedTaskWatch(u8),
    WitnessedDuty(u8),
    ExplicitDuty(u8),
    WorkQuestion(u8),
    ScopedWorkQuestion(u8),
    WorkFollowup(u8),
    GroundedReport(u8),
    PreparedComparison(u8),
    ScopedTrial(u16),
    CompoundPlacement(u16),
    TrialObjectName(u8),
    DirectedDelay(u8),
    PendingDuty(u8),
    ReviewedPlain,
    ReviewedWatch(u8),
    LocatedTitle,
    LocatedPlain,
    LocatedWatch(u8),
    ClarifiedTitle,
    ClarifiedPlain,
    ClarifiedWatch(u8),
}

impl CreatorRecipe {
    pub(super) fn scoped_inquiries(self) -> bool {
        matches!(self, Self::ScopedTrial(11..))
    }

    pub(super) fn inquiry_followups(self) -> bool {
        matches!(self, Self::ScopedTrial(22..))
    }

    pub(super) fn local_positions(self) -> bool {
        matches!(self, Self::ScopedTrial(33..))
    }

    pub(super) fn positioned_views(self) -> bool {
        matches!(self, Self::ScopedTrial(44..))
    }

    pub(super) fn positioned_postures(self) -> bool {
        matches!(self, Self::ScopedTrial(55..))
    }

    pub(super) fn requested_views(self) -> bool {
        matches!(self, Self::ScopedTrial(66..))
    }

    pub(super) fn view_check_followthrough(self) -> bool {
        matches!(self, Self::ScopedTrial(77..))
    }

    pub(super) fn directed_view_checks(self) -> bool {
        matches!(self, Self::ScopedTrial(88..))
    }

    pub(super) fn relocated_view_checks(self) -> bool {
        matches!(self, Self::ScopedTrial(99..))
    }

    pub(super) fn observer_alternatives(self) -> bool {
        matches!(self, Self::ScopedTrial(110..))
    }

    pub(super) fn observer_move_cues(self) -> bool {
        matches!(self, Self::ScopedTrial(121..))
    }

    pub(super) fn bound_observer_replies(self) -> bool {
        matches!(self, Self::ScopedTrial(132..))
    }

    pub(super) fn observer_reply_readback(self) -> bool {
        matches!(self, Self::ScopedTrial(143..))
    }

    pub(super) fn observer_agreement_holds(self) -> bool {
        matches!(self, Self::ScopedTrial(154..))
    }

    pub(super) fn witness_timing(self) -> bool {
        matches!(self, Self::ScopedTrial(165..))
    }

    pub(super) fn observer_event_timing(self) -> bool {
        matches!(self, Self::ScopedTrial(176..))
    }

    pub(super) fn observer_result_questions(self) -> bool {
        matches!(self, Self::ScopedTrial(187..))
    }

    pub(super) fn own_suggestion_recall(self) -> bool {
        matches!(self, Self::ScopedTrial(198..))
    }

    pub(super) fn singular_fixture_trials(self) -> bool {
        matches!(self, Self::ScopedTrial(209..))
    }

    pub(super) fn sparse_fixture_trials(self) -> bool {
        matches!(self, Self::ScopedTrial(220..))
    }

    pub(super) fn pending_work_choices(self) -> bool {
        matches!(self, Self::ScopedTrial(231..))
    }

    pub(super) fn trial_causal_questions(self) -> bool {
        matches!(self, Self::ScopedTrial(242..))
    }

    pub(super) fn trial_comparisons(self) -> bool {
        matches!(self, Self::ScopedTrial(253..))
    }

    pub(super) fn comparison_disclosure_questions(self) -> bool {
        matches!(self, Self::ScopedTrial(264..))
    }

    pub(super) fn helper_view_recall(self) -> bool {
        matches!(self, Self::ScopedTrial(275..))
    }

    pub(super) fn direct_duty_deferral(self) -> bool {
        matches!(self, Self::ScopedTrial(286..))
    }

    pub(super) fn discusses_duty_deferral(self) -> bool {
        matches!(self, Self::ScopedTrial(297..))
    }

    pub(super) fn conditioned_duty_deferral(self) -> bool {
        matches!(self, Self::ScopedTrial(308..))
    }

    pub(super) fn player_wait_questions(self) -> bool {
        matches!(self, Self::ScopedTrial(319..))
    }

    pub(super) fn pending_sightline_questions(self) -> bool {
        matches!(self, Self::ScopedTrial(330..))
    }

    pub(super) fn witnessed_wait_continuations(self) -> bool {
        matches!(self, Self::ScopedTrial(341..))
    }

    pub(super) fn group_practical_scope(self) -> bool {
        matches!(self, Self::ScopedTrial(352..))
    }

    pub(super) fn practical_witness_readback(self) -> bool {
        matches!(self, Self::ScopedTrial(363..))
    }

    pub(super) fn scene_status_readback(self) -> bool {
        matches!(self, Self::ScopedTrial(374..))
    }

    pub(super) fn named_duty_observations(self) -> bool {
        matches!(self, Self::ScopedTrial(385..))
    }

    pub(super) fn coordinated_inspection_readback(self) -> bool {
        matches!(self, Self::ScopedTrial(396..))
    }

    pub(super) fn guided_inspection_setup(self) -> bool {
        matches!(self, Self::ScopedTrial(407..))
    }

    pub(super) fn inspection_without_assumed_role(self) -> bool {
        matches!(self, Self::ScopedTrial(418..))
    }

    pub(super) fn bounded_compound_inspections(self) -> bool {
        matches!(self, Self::ScopedTrial(429..))
    }

    pub(super) fn referenced_work_cues(self) -> bool {
        matches!(self, Self::ScopedTrial(440..))
    }

    pub(super) fn goal_checked_actions(self) -> bool {
        matches!(self, Self::ScopedTrial(451..) | Self::CompoundPlacement(_))
    }

    pub(super) fn deliberative_handoffs(self) -> bool {
        matches!(
            self,
            Self::ScopedTrial(462..) | Self::CompoundPlacement(11..)
        )
    }

    pub(super) fn counted_references(self) -> bool {
        matches!(
            self,
            Self::ScopedTrial(473..) | Self::CompoundPlacement(22..)
        )
    }

    pub(super) fn indirect_motion_recall(self) -> bool {
        matches!(
            self,
            Self::ScopedTrial(484..) | Self::CompoundPlacement(33..)
        )
    }

    // A previously speech-only receipt must not gain a demonstration on replay.
    pub(super) fn counted_contact(self) -> bool {
        matches!(
            self,
            Self::ScopedTrial(495..) | Self::CompoundPlacement(44..)
        )
    }

    pub(super) fn air_path(self) -> bool {
        matches!(
            self,
            Self::ScopedTrial(506..) | Self::CompoundPlacement(55..)
        )
    }

    pub(super) fn offered_method(self) -> bool {
        matches!(
            self,
            Self::ScopedTrial(517..) | Self::CompoundPlacement(66..)
        )
    }

    // Earlier group turns can have speech alone, even for a recognized
    // report. Never add witnesses or evidence to those turns on replay.
    pub(super) fn group_testimony(self) -> bool {
        matches!(
            self,
            Self::ScopedTrial(550..) | Self::CompoundPlacement(99..)
        )
    }

    // Old speech-only invitations cannot acquire companions during replay.
    fn group_invitation(self) -> bool {
        matches!(
            self,
            Self::ScopedTrial(561..) | Self::CompoundPlacement(110..)
        )
    }

    // A past denial must still replay under its original evidence rules.
    pub(super) fn witnessed_preferences(self) -> bool {
        matches!(
            self,
            Self::ScopedTrial(572..) | Self::CompoundPlacement(121..)
        )
    }

    pub(super) fn observer_report_recall(self) -> bool {
        matches!(
            self,
            Self::ScopedTrial(539..) | Self::CompoundPlacement(88..)
        )
    }

    pub(super) fn proposed_signals(self) -> bool {
        matches!(
            self,
            Self::ScopedTrial(528..) | Self::CompoundPlacement(77..)
        )
    }

    // Earlier saves treated placement without a method as a single operator's
    // plan. Keep that history intact when replaying the old recipe.
    pub(super) fn shared_setup(self) -> bool {
        matches!(self, Self::ScopedTrial(583..) | Self::CompoundPlacement(132..))
    }

    pub(super) fn contact_trials(self) -> bool {
        matches!(self, Self::ScopedTrial(594..) | Self::CompoundPlacement(143..))
    }

    pub(super) fn qualified_gestures(self) -> bool {
        matches!(self, Self::ScopedTrial(616..) | Self::CompoundPlacement(165..))
    }

    pub(super) fn contact_offers(self) -> bool {
        matches!(self, Self::ScopedTrial(605..) | Self::CompoundPlacement(154..))
    }

    // Only titles with an advancement course need the new interpretation.
    // Each recipe block reserves the same eleven equipment/assignment variants.
    pub(super) fn course_closure(self) -> bool {
        matches!(self, Self::ScopedTrial(627..=637 | 649..=659 | 671..=681 | 693..=703 | 715..=725 | 737..=747 | 759..=769 | 781..) | Self::CompoundPlacement(176..=186 | 198..=208 | 220..=230 | 242..=252 | 264..=274 | 286..=296 | 308..=318 | 330..))
    }

    // A spoken confidence does not require a title to have physical tools.
    // These variants cover titles without follow-on assignments. Keep historical unrecorded
    // promises inert, including on a branch containing both generations.
    pub(super) fn spoken_confidences(self) -> bool {
        matches!(self, Self::ScopedTrial(638 | 639 | 649 | 650 | 660 | 661 | 671 | 672 | 682 | 683 | 693 | 694 | 704 | 705 | 715 | 716 | 726 | 727 | 737 | 738 | 748 | 749 | 759 | 760 | 770 | 771 | 781 | 782) | Self::CompoundPlacement(187 | 188 | 198 | 199 | 209 | 210 | 220 | 221 | 231 | 232 | 242 | 243 | 253 | 254 | 264 | 265 | 275 | 276 | 286 | 287 | 297 | 298 | 308 | 309 | 319 | 320 | 330 | 331))
    }

    // A listener can quote a declined invitation, even if the answer does
    // not start with a standard preference. Old denials keep their source.
    pub(super) fn witnessed_personal_answers(self) -> bool {
        matches!(self, Self::ScopedTrial(660..) | Self::CompoundPlacement(209..))
    }

    // Previously "hands" could miss a witnessed palm or finger gesture.
    // Keep the exact source (including an absence) on an earlier replay.
    pub(super) fn plural_hand_recall(self) -> bool {
        matches!(self, Self::ScopedTrial(682..) | Self::CompoundPlacement(231..))
    }

    // Older receipts may have selected the middle of a quotation.
    // Replay them exactly. New receipts track quote boundaries across sentences.
    pub(super) fn scoped_scene_prose(self) -> bool {
        matches!(self, Self::ScopedTrial(748..) | Self::CompoundPlacement(297..))
    }

    // Excluded instruments used to be parsed as the acted-on object.
    // Do not change saved witnesses while replaying those older turns.
    pub(super) fn scoped_exclusions(self) -> bool {
        matches!(self, Self::ScopedTrial(770..) | Self::CompoundPlacement(319..))
    }

    // Older group handoffs could be recorded as speech alone, and offers
    // could move custody. Keep the exact original result when replaying.
    pub(super) fn witnessed_custody(self) -> bool {
        matches!(self, Self::ScopedTrial(726..) | Self::CompoundPlacement(275..))
    }

    // Qualified action questions can now select a demonstration instead
    // of an earlier preference. Never change that selection on old receipts.
    pub(super) fn qualified_motion_recall(self) -> bool {
        matches!(self, Self::ScopedTrial(704..) | Self::CompoundPlacement(253..))
    }

    pub(super) fn for_seed(seed: &Seed) -> Self {
        let rules = seed
            .initial_world
            .as_ref()
            .and_then(|o| o.creator_rules.as_ref());
        let has_objects = rules.is_some_and(|rules| !rules.practical_objects.is_empty());
        let course = rules.is_some_and(|r| r.advancement.is_some());
        let placement = rules.is_some_and(|r| {
            r.stats
                .iter()
                .flat_map(|s| &s.changes)
                .any(|c| c.action.is_some() && creator_gameplay::located_deed::placement(&c.phrase))
        });
        if placement {
            let base = if course { 330 } else { 319 };
            return match rules.filter(|r| r.follow_on.is_some()) {
                Some(r) => Self::CompoundPlacement(base + 2 + r.later_assignments.len() as u16),
                None if has_objects => Self::CompoundPlacement(base),
                None => Self::CompoundPlacement(base + 1),
            };
        }
        let base = if course { 781 } else { 770 };
        match rules.filter(|r| r.follow_on.is_some()) {
            Some(rules) => Self::ScopedTrial(base + 2 + rules.later_assignments.len() as u16),
            None if has_objects => Self::ScopedTrial(base),
            None => Self::ScopedTrial(base + 1),
        }
    }
    pub(super) fn recorded_versions(input_kind: bool, version: Option<u64>) -> &'static [Self] {
        match (input_kind, version) {
            (false, None) => &[Self::Legacy],
            (true, None) => &[Self::GroundedV1, Self::GroundedV2],
            (true, Some(3)) => &[Self::GroundedV3],
            (true, Some(4)) => &[Self::GroundedV4],
            (true, Some(5)) => &[Self::GroundedV5, Self::GuidedV5],
            (true, Some(6)) => &[Self::GroundedV6],
            (true, Some(7)) => &[Self::GroundedV7],
            (true, Some(8)) => &[Self::GroundedV8],
            (true, Some(9)) => &[Self::GroundedV9],
            (true, Some(10)) => &[Self::GroundedV10],
            (true, Some(11)) => &[Self::GroundedV11],
            (true, Some(12)) => &[Self::GroundedV12],
            (true, Some(13)) => &[Self::GroundedV13],
            (true, Some(14)) => &[Self::GroundedV14],
            (true, Some(15)) => &[Self::GroundedV15],
            (true, Some(16)) => &[Self::GroundedV16],
            (true, Some(17)) => &[Self::GroundedV17],
            (true, Some(18)) => &[Self::GroundedV18],
            (true, Some(19)) => &[Self::GroundedV19],
            (true, Some(20)) => &[Self::GroundedV20],
            (true, Some(21)) => &[Self::GroundedV21],
            (true, Some(22)) => &[Self::GroundedV22],
            (true, Some(23)) => &[Self::GroundedV23],
            (true, Some(24)) => &[Self::GroundedV24],
            (true, Some(25)) => &[Self::GroundedV25],
            (true, Some(26)) => &[Self::GroundedV26],
            (true, Some(27)) => &[Self::GroundedV27],
            (true, Some(28)) => &[Self::GroundedV28],
            (true, Some(29)) => &[Self::GroundedV29, Self::EarlyToolsV29],
            (true, Some(30)) => &[Self::GroundedV30, Self::EarlyToolsV30],
            (true, Some(31)) => &[Self::GroundedV31],
            (true, Some(32)) => &[Self::GroundedV32],
            (true, Some(33)) => &[Self::GroundedV33],
            (true, Some(34)) => &[Self::GroundedV34],
            (true, Some(35)) => &[Self::GroundedV35],
            (true, Some(36)) => &[Self::GroundedV36],
            (true, Some(37)) => &[Self::GroundedV37],
            (true, Some(38)) => &[Self::GroundedV38],
            (true, Some(39)) => &[Self::GroundedV39],
            (true, Some(40)) => &[Self::GroundedV40],
            (true, Some(41)) => &[Self::GroundedV41],
            (true, Some(42)) => &[Self::GroundedV42],
            (true, Some(43)) => &[Self::Grounded],
            (true, Some(version @ 1470..=1601)) => {
                const ANSWERS: [CreatorRecipe; 132] = {
                    let mut entries = [CreatorRecipe::ScopedTrial(660); 132];
                    let mut i = 0;
                    while i < entries.len() {
                        entries[i] = CreatorRecipe::ScopedTrial(660 + i as u16);
                        i += 1;
                    }
                    entries
                };
                let i = (version - 1470) as usize;
                &ANSWERS[i..=i]
            }
            (true, Some(version @ 2209..=2340)) => {
                const ANSWERS: [CreatorRecipe; 132] = {
                    let mut entries = [CreatorRecipe::CompoundPlacement(209); 132];
                    let mut i = 0;
                    while i < entries.len() {
                        entries[i] = CreatorRecipe::CompoundPlacement(209 + i as u16);
                        i += 1;
                    }
                    entries
                };
                let i = (version - 2209) as usize;
                &ANSWERS[i..=i]
            }
            (true, Some(1448)) => &[Self::ScopedTrial(638)],
            (true, Some(1449)) => &[Self::ScopedTrial(639)],
            (true, Some(1459)) => &[Self::ScopedTrial(649)],
            (true, Some(1460)) => &[Self::ScopedTrial(650)],
            (true, Some(2187)) => &[Self::CompoundPlacement(187)],
            (true, Some(2188)) => &[Self::CompoundPlacement(188)],
            (true, Some(2198)) => &[Self::CompoundPlacement(198)],
            (true, Some(2199)) => &[Self::CompoundPlacement(199)],
            (true, Some(version @ 700..=1447)) => {
                const KINDS: [CreatorRecipe; 748] = {
                    let mut entries = [CreatorRecipe::WitnessedDuty(0); 748];
                    let mut kind = 0;
                    while kind < 11 {
                        entries[kind] = CreatorRecipe::WitnessedDuty(kind as u8);
                        entries[kind + 11] = CreatorRecipe::ExplicitDuty(kind as u8);
                        entries[kind + 22] = CreatorRecipe::WorkQuestion(kind as u8);
                        entries[kind + 33] = CreatorRecipe::ScopedWorkQuestion(kind as u8);
                        entries[kind + 44] = CreatorRecipe::WorkFollowup(kind as u8);
                        entries[kind + 55] = CreatorRecipe::PendingDuty(kind as u8);
                        entries[kind + 66] = CreatorRecipe::DirectedDelay(kind as u8);
                        entries[kind + 77] = CreatorRecipe::TrialObjectName(kind as u8);
                        entries[kind + 88] = CreatorRecipe::GroundedReport(kind as u8);
                        entries[kind + 99] = CreatorRecipe::PreparedComparison(kind as u8);
                        let mut scoped_trial = 0;
                        while scoped_trial < 638 {
                            entries[kind + 110 + scoped_trial] =
                                CreatorRecipe::ScopedTrial((kind + scoped_trial) as u16);
                            scoped_trial += 11;
                        }
                        kind += 1;
                    }
                    entries
                };
                let index = (version - 700) as usize;
                &KINDS[index..=index]
            }
            (true, Some(version @ 2000..=2186)) => {
                const PLACEMENT: [CreatorRecipe; 187] = {
                    let mut entries = [CreatorRecipe::CompoundPlacement(0); 187];
                    let mut kind = 0;
                    while kind < entries.len() {
                        entries[kind] = CreatorRecipe::CompoundPlacement(kind as u16);
                        kind += 1;
                    }
                    entries
                };
                let index = (version - 2000) as usize;
                &PLACEMENT[index..=index]
            }
            (true, Some(689)) => &[Self::AddressedTaskToolTitle],
            (true, Some(690)) => &[Self::AddressedTaskPlain],
            (true, Some(version @ 691..=699)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::AddressedTaskWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::AddressedTaskWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 691) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(688)) => &[Self::CourseReadbackToolTitle],
            (true, Some(687)) => &[Self::InvitationRecallTitle],
            (true, Some(686)) => &[Self::ResponsiveToolTitle],
            (true, Some(675)) => &[Self::ReviewedToolTitle],
            (true, Some(676)) => &[Self::ReviewedPlain],
            (true, Some(version @ 677..=685)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::ReviewedWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::ReviewedWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 677) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(674)) => &[Self::ReportableToolTitle],
            (true, Some(673)) => &[Self::AttributedToolTitle],
            (true, Some(672)) => &[Self::ConsequentialToolTitle],
            (true, Some(671)) => &[Self::RecalledToolTitle],
            (true, Some(660)) => &[Self::ClarifiedTitle],
            (true, Some(661)) => &[Self::ClarifiedPlain],
            (true, Some(version @ 662..=670)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::ClarifiedWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::ClarifiedWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 662) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(649)) => &[Self::LocatedTitle],
            (true, Some(650)) => &[Self::LocatedPlain],
            (true, Some(version @ 651..=659)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::LocatedWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::LocatedWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 651) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(648)) => &[Self::CheckedToolTitle],
            (true, Some(647)) => &[Self::ActiveLoanPlain],
            (true, Some(646)) => &[Self::ActiveLoanTitle],
            (true, Some(version @ 637..=645)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::ActiveLoanWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::ActiveLoanWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 637) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(636)) => &[Self::ObserverAccountPlain],
            (true, Some(635)) => &[Self::ObserverAccountTitle],
            (true, Some(version @ 626..=634)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::ObserverAccountWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::ObserverAccountWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 626) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(625)) => &[Self::PositionedTrialPlain],
            (true, Some(624)) => &[Self::PositionedTrialTitle],
            (true, Some(version @ 615..=623)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::PositionedTrialWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::PositionedTrialWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 615) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(614)) => &[Self::ObserverSetupPlain],
            (true, Some(613)) => &[Self::ObserverSetupTitle],
            (true, Some(version @ 604..=612)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::ObserverSetupWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::ObserverSetupWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 604) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(603)) => &[Self::NamedDeedPlain],
            (true, Some(602)) => &[Self::NamedDeedTitle],
            (true, Some(version @ 593..=601)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::NamedDeedWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::NamedDeedWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 593) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(592)) => &[Self::TaskReplyPlain],
            (true, Some(591)) => &[Self::TaskReplyTitle],
            (true, Some(version @ 582..=590)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::TaskReplyWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::TaskReplyWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 582) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(581)) => &[Self::QualifiedActionPlain],
            (true, Some(580)) => &[Self::QualifiedActionTitle],
            (true, Some(version @ 571..=579)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::QualifiedActionWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::QualifiedActionWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 571) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(570)) => &[Self::StudioPledgePlain],
            (true, Some(569)) => &[Self::StudioPledgeTitle],
            (true, Some(version @ 560..=568)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::StudioPledgeWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::StudioPledgeWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 560) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(559)) => &[Self::NamedSignalPlain],
            (true, Some(558)) => &[Self::NamedSignalTitle],
            (true, Some(version @ 549..=557)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::NamedSignalWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::NamedSignalWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 549) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(548)) => &[Self::SignalTermsPlain],
            (true, Some(547)) => &[Self::SignalTermsTitle],
            (true, Some(version @ 538..=546)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::SignalTermsWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::SignalTermsWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 538) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(537)) => &[Self::SpokenTermsPlain],
            (true, Some(536)) => &[Self::SpokenTermsTitle],
            (true, Some(version @ 527..=535)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::SpokenTermsWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::SpokenTermsWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 527) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(526)) => &[Self::AddressedPlacesPlain],
            (true, Some(525)) => &[Self::AddressedPlacesTitle],
            (true, Some(version @ 516..=524)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::AddressedPlacesWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::AddressedPlacesWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 516) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(515)) => &[Self::LivedPlain],
            (true, Some(514)) => &[Self::LivedTitle],
            (true, Some(version @ 505..=513)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::LivedWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::LivedWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 505) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(504)) => &[Self::OfferedLookPlain],
            (true, Some(503)) => &[Self::OfferedLookTitle],
            (true, Some(version @ 494..=502)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::OfferedLookWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::OfferedLookWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 494) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(493)) => &[Self::SecondLookPlain],
            (true, Some(492)) => &[Self::SecondLookTitle],
            (true, Some(version @ 483..=491)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::SecondLookWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::SecondLookWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 483) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(482)) => &[Self::DetailedInspectionPlain],
            (true, Some(481)) => &[Self::DetailedInspectionTitle],
            (true, Some(version @ 472..=480)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::DetailedInspectionWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::DetailedInspectionWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 472) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(471)) => &[Self::ConfirmedInspectionPlain],
            (true, Some(470)) => &[Self::ConfirmedInspectionTitle],
            (true, Some(version @ 461..=469)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::ConfirmedInspectionWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::ConfirmedInspectionWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 461) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(460)) => &[Self::ReportRelayPlain],
            (true, Some(459)) => &[Self::ReportRelayTitle],
            (true, Some(version @ 450..=458)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::ReportRelayWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::ReportRelayWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 450) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(449)) => &[Self::CoveredShiftPlain],
            (true, Some(448)) => &[Self::CoveredShiftTitle],
            (true, Some(version @ 439..=447)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::CoveredShiftWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::CoveredShiftWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 439) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(438)) => &[Self::SpokenDeliveryPlain],
            (true, Some(437)) => &[Self::SpokenDeliveryTitle],
            (true, Some(version @ 428..=436)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::SpokenDeliveryWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::SpokenDeliveryWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 428) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(427)) => &[Self::AddressedWorkPlain],
            (true, Some(426)) => &[Self::AddressedWorkTitle],
            (true, Some(version @ 417..=425)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::AddressedWorkWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::AddressedWorkWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 417) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(416)) => &[Self::SeparateWorkPlain],
            (true, Some(415)) => &[Self::SeparateWorkTitle],
            (true, Some(version @ 406..=414)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::SeparateWorkWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::SeparateWorkWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 406) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(405)) => &[Self::WorkDivisionPlain],
            (true, Some(404)) => &[Self::WorkDivisionTitle],
            (true, Some(version @ 395..=403)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::WorkDivisionWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::WorkDivisionWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 395) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(394)) => &[Self::ScopedReturnPlain],
            (true, Some(393)) => &[Self::ScopedReturnTitle],
            (true, Some(version @ 384..=392)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::ScopedReturnWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::ScopedReturnWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 384) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(383)) => &[Self::SituatedAdvicePlain],
            (true, Some(382)) => &[Self::SituatedAdviceTitle],
            (true, Some(version @ 373..=381)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::SituatedAdviceWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::SituatedAdviceWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 373) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(372)) => &[Self::LocatedMotionPlain],
            (true, Some(371)) => &[Self::LocatedMotionTitle],
            (true, Some(version @ 362..=370)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::LocatedMotionWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::LocatedMotionWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 362) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(361)) => &[Self::PositionedMotionPlain],
            (true, Some(360)) => &[Self::PositionedMotionTitle],
            (true, Some(version @ 351..=359)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::PositionedMotionWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::PositionedMotionWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 351) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(350)) => &[Self::IndependentMotionPlain],
            (true, Some(349)) => &[Self::IndependentMotionTitle],
            (true, Some(version @ 340..=348)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::IndependentMotionWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::IndependentMotionWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 340) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(339)) => &[Self::PairedMotionPlain],
            (true, Some(338)) => &[Self::PairedMotionTitle],
            (true, Some(version @ 329..=337)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::PairedMotionWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::PairedMotionWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 329) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(328)) => &[Self::WitnessedMotionPlain],
            (true, Some(327)) => &[Self::WitnessedMotionTitle],
            (true, Some(version @ 318..=326)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::WitnessedMotionWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::WitnessedMotionWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 318) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(317)) => &[Self::ObservedActionPlain],
            (true, Some(316)) => &[Self::ObservedActionTitle],
            (true, Some(version @ 307..=315)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::ObservedActionWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::ObservedActionWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 307) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(306)) => &[Self::VerifiedVoicePlain],
            (true, Some(305)) => &[Self::VerifiedVoiceTitle],
            (true, Some(version @ 296..=304)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::VerifiedVoiceWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::VerifiedVoiceWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 296) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(295)) => &[Self::SceneContinuationPlain],
            (true, Some(294)) => &[Self::SceneContinuationTitle],
            (true, Some(version @ 285..=293)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::SceneContinuationWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::SceneContinuationWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 285) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(284)) => &[Self::OpenEpisodePlain],
            (true, Some(283)) => &[Self::OpenEpisodeTitle],
            (true, Some(version @ 274..=282)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::OpenEpisodeWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::OpenEpisodeWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 274) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(273)) => &[Self::WitnessDirectionPlain],
            (true, Some(272)) => &[Self::WitnessDirectionTitle],
            (true, Some(version @ 263..=271)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::WitnessDirectionWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::WitnessDirectionWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 263) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(262)) => &[Self::DirectedScenePlain],
            (true, Some(261)) => &[Self::DirectedSceneTitle],
            (true, Some(version @ 252..=260)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::DirectedSceneWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::DirectedSceneWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 252) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(251)) => &[Self::SituatedPlain],
            (true, Some(250)) => &[Self::SituatedTitle],
            (true, Some(version @ 241..=249)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::SituatedWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::SituatedWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 241) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(240)) => &[Self::InitialSetupPlain],
            (true, Some(239)) => &[Self::InitialSetupTitle],
            (true, Some(version @ 230..=238)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::InitialSetupWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::InitialSetupWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 230) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(220)) => &[Self::ReportPlain],
            (true, Some(219)) => &[Self::ReportTitle],
            (true, Some(version @ 210..=218)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::ReportWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::ReportWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 210) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(200)) => &[Self::AttestedPlain],
            (true, Some(199)) => &[Self::AttestedTitle],
            (true, Some(version @ 190..=198)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::AttestedWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::AttestedWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 190) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(180)) => &[Self::SceneAccountPlain],
            (true, Some(179)) => &[Self::SceneAccountTitle],
            (true, Some(version @ 170..=178)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::SceneAccountWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::SceneAccountWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 170) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(169)) => &[Self::KeeperCueTitle],
            (true, Some(version @ 160..=168)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::KeeperCueWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::KeeperCueWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 160) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(159)) => &[Self::ControlledTrialTitle],
            (true, Some(version @ 150..=158)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::ControlledTrialWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::ControlledTrialWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 150) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(149)) => &[Self::SceneInquiryTitle],
            (true, Some(version @ 140..=148)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::SceneInquiryWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::SceneInquiryWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 140) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(139)) => &[Self::RoleAssentTitle],
            (true, Some(version @ 130..=138)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::RoleAssentWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::RoleAssentWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 130) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(129)) => &[Self::ComparativeTitle],
            (true, Some(version @ 120..=128)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::ComparativeWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::ComparativeWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 120) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(119)) => &[Self::OpenTrialTitle],
            (true, Some(version @ 110..=118)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::OpenTrialWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::OpenTrialWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 110) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(109)) => &[Self::DirectedHandoffTitle],
            (true, Some(version @ 100..=108)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::DirectedHandoffWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::DirectedHandoffWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 100) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(99)) => &[Self::WitnessHandoffTitle],
            (true, Some(version @ 90..=98)) => {
                const WATCHES: [CreatorRecipe; 9] = {
                    let mut entries = [CreatorRecipe::WitnessHandoffWatch(0); 9];
                    let mut depth = 0;
                    while depth < entries.len() {
                        entries[depth] = CreatorRecipe::WitnessHandoffWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 90) as usize;
                &WATCHES[index..=index]
            }
            (true, Some(89)) => &[Self::PracticalTitle],
            (true, Some(version @ 44..=88)) => {
                // Nine depths per policy: the original follow-on plus up to eight later jobs.
                const WATCHES: [CreatorRecipe; 45] = {
                    let mut entries = [CreatorRecipe::Watch(0); 45];
                    let mut depth = 0;
                    while depth < 9 {
                        entries[depth] = CreatorRecipe::Watch(depth as u8);
                        entries[9 + depth] = CreatorRecipe::ContextualWatch(depth as u8);
                        entries[18 + depth] = CreatorRecipe::WitnessedWatch(depth as u8);
                        entries[27 + depth] = CreatorRecipe::NegotiatedWatch(depth as u8);
                        entries[36 + depth] = CreatorRecipe::PracticalWatch(depth as u8);
                        depth += 1;
                    }
                    entries
                };
                let index = (version - 44) as usize;
                &WATCHES[index..=index]
            }
            _ => &[],
        }
    }

    // A plain group exchange can consist solely of the two accepted claims.
    // Those historical receipts had no place to record the dialogue recipe.
    // The caller compares the *entire* regenerated receipt before committing.
    pub(super) fn unmarked_versions(intent: &Intent) -> &'static [Self] {
        if matches!(intent, Intent::GroupDialogue { .. }) {
            &[
                Self::Legacy,
                Self::GroundedV42,
                Self::GroundedV41,
                Self::GroundedV40,
                Self::GroundedV39,
                Self::GroundedV38,
                Self::GroundedV37,
                Self::GroundedV36,
                Self::GroundedV35,
                Self::GroundedV34,
                Self::GroundedV33,
                Self::GroundedV32,
                Self::GroundedV31,
                Self::GroundedV30,
                Self::EarlyToolsV30,
                Self::GroundedV29,
                Self::EarlyToolsV29,
                Self::GroundedV28,
                Self::GroundedV27,
                Self::GroundedV26,
                Self::GroundedV25,
                Self::GroundedV24,
                Self::GroundedV23,
                Self::GroundedV22,
                Self::Grounded,
            ]
        } else {
            &[Self::Legacy]
        }
    }

    pub(super) fn replay_event_versions(
        events: &[AcceptedEvent],
        intent: &Intent,
    ) -> &'static [Self] {
        events
            .iter()
            .find_map(|event| match &event.outcome {
                Effect::CreatorDialogue(effects) => Some(Self::recorded_versions(
                    effects.input_kind.is_some(),
                    effects.gameplay_version.map(u64::from),
                )),
                _ => None,
            })
            .unwrap_or_else(|| Self::unmarked_versions(intent))
    }

    pub(super) fn current(self) -> bool {
        self == Self::GroundedV3 || self.pickup()
    }
    pub(super) fn first(self) -> bool {
        self == Self::GroundedV1
    }
    pub(super) fn pickup(self) -> bool {
        self == Self::GroundedV4 || self.cooperation()
    }
    pub(super) fn cooperation(self) -> bool {
        self == Self::GroundedV5 || self.guidance()
    }
    pub(super) fn guidance(self) -> bool {
        self == Self::GuidedV5 || self.shared_placement()
    }
    pub(super) fn keeper_loan_custody(self) -> bool {
        self.shared_placement()
    }
    pub(super) fn shared_placement(self) -> bool {
        self == Self::GroundedV6 || self.carry_take()
    }
    pub(super) fn carry_take(self) -> bool {
        self == Self::GroundedV7 || self.arrangements()
    }
    pub(super) fn arrangements(self) -> bool {
        self == Self::GroundedV8 || self.negotiation()
    }
    pub(super) fn negotiation(self) -> bool {
        self == Self::GroundedV9 || self.physical_access()
    }
    pub(super) fn physical_access(self) -> bool {
        self == Self::GroundedV10 || self.outcome_requests()
    }
    pub(super) fn outcome_requests(self) -> bool {
        self == Self::GroundedV11 || self.topic_aware_priority()
    }
    pub(super) fn topic_aware_priority(self) -> bool {
        self == Self::GroundedV12 || self.contextual_requests()
    }
    pub(super) fn contextual_requests(self) -> bool {
        self == Self::GroundedV13 || self.custody_topics()
    }
    pub(super) fn custody_topics(self) -> bool {
        self == Self::GroundedV14 || self.observation_queries()
    }
    pub(super) fn observation_queries(self) -> bool {
        self == Self::GroundedV15 || self.explicit_methods()
    }
    pub(super) fn explicit_methods(self) -> bool {
        self == Self::GroundedV16 || self.witnessed_counts()
    }
    pub(super) fn witnessed_counts(self) -> bool {
        self == Self::GroundedV17 || self.contained_custody()
    }
    pub(super) fn contained_custody(self) -> bool {
        self == Self::GroundedV18 || self.first_person_actions()
    }
    pub(super) fn first_person_actions(self) -> bool {
        self == Self::GroundedV19 || self.spoken_custody()
    }
    pub(super) fn spoken_custody(self) -> bool {
        self == Self::GroundedV20 || self.player_commitments()
    }
    pub(super) fn player_commitments(self) -> bool {
        self == Self::GroundedV21 || self.field_studies()
    }
    pub(super) fn field_studies(self) -> bool {
        self == Self::GroundedV22 || self.open_experiments()
    }
    pub(super) fn open_experiments(self) -> bool {
        self == Self::GroundedV23 || self.ensemble_memory()
    }
    fn ensemble_memory(self) -> bool {
        self == Self::GroundedV24 || self.player_recall()
    }
    fn player_recall(self) -> bool {
        self == Self::GroundedV25 || self.comparisons()
    }
    pub(super) fn comparisons(self) -> bool {
        self == Self::GroundedV26 || self.trust_history()
    }
    pub(super) fn trust_history(self) -> bool {
        self == Self::GroundedV27 || self.loan_terms()
    }
    pub(super) fn loan_terms(self) -> bool {
        self == Self::GroundedV28 || self.practical_methods()
    }
    pub(super) fn early_tool_history(self) -> bool {
        matches!(self, Self::EarlyToolsV29 | Self::EarlyToolsV30)
    }
    pub(super) fn fixture_answers(self) -> bool {
        matches!(
            self,
            Self::ClarifiedTitle
                | Self::ClarifiedPlain
                | Self::ClarifiedWatch(_)
                | Self::CompoundPlacement(_)
        )
    }
    pub(super) fn located_deeds(self) -> bool {
        self.fixture_answers()
            || matches!(
                self,
                Self::LocatedTitle | Self::LocatedPlain | Self::LocatedWatch(_)
            )
    }

    fn reviewed_work(self) -> bool {
        self.vocative_work_tasks()
            || matches!(
                self,
                Self::CourseReadbackToolTitle
                    | Self::InvitationRecallTitle
                    | Self::ResponsiveToolTitle
                    | Self::ReviewedToolTitle
                    | Self::ReviewedPlain
                    | Self::ReviewedWatch(_)
            )
    }

    pub(super) fn vocative_work_tasks(self) -> bool {
        self.completed_duty_readback()
            || matches!(
                self,
                Self::AddressedTaskToolTitle
                    | Self::AddressedTaskPlain
                    | Self::AddressedTaskWatch(_)
            )
    }

    pub(super) fn completed_duty_readback(self) -> bool {
        matches!(
            self,
            Self::WitnessedDuty(_)
                | Self::ExplicitDuty(_)
                | Self::WorkQuestion(_)
                | Self::ScopedWorkQuestion(_)
                | Self::WorkFollowup(_)
                | Self::PendingDuty(_)
                | Self::DirectedDelay(_)
                | Self::TrialObjectName(_)
                | Self::GroundedReport(_)
                | Self::PreparedComparison(_)
                | Self::ScopedTrial(_)
        )
    }

    pub(super) fn explicit_duty_cue(self) -> bool {
        matches!(
            self,
            Self::ExplicitDuty(_)
                | Self::WorkQuestion(_)
                | Self::ScopedWorkQuestion(_)
                | Self::WorkFollowup(_)
                | Self::PendingDuty(_)
                | Self::DirectedDelay(_)
                | Self::TrialObjectName(_)
                | Self::GroundedReport(_)
                | Self::PreparedComparison(_)
                | Self::ScopedTrial(_)
        )
    }

    pub(super) fn separates_past_work_questions(self) -> bool {
        matches!(
            self,
            Self::WorkQuestion(_)
                | Self::ScopedWorkQuestion(_)
                | Self::WorkFollowup(_)
                | Self::PendingDuty(_)
                | Self::DirectedDelay(_)
                | Self::TrialObjectName(_)
                | Self::GroundedReport(_)
                | Self::PreparedComparison(_)
                | Self::ScopedTrial(_)
        )
    }

    pub(super) fn narrows_unwitnessed_work(self) -> bool {
        matches!(
            self,
            Self::ScopedWorkQuestion(_)
                | Self::WorkFollowup(_)
                | Self::PendingDuty(_)
                | Self::DirectedDelay(_)
                | Self::TrialObjectName(_)
                | Self::GroundedReport(_)
                | Self::PreparedComparison(_)
                | Self::ScopedTrial(_)
        )
    }

    pub(super) fn preserves_work_followup(self) -> bool {
        matches!(
            self,
            Self::WorkFollowup(_)
                | Self::PendingDuty(_)
                | Self::DirectedDelay(_)
                | Self::TrialObjectName(_)
                | Self::GroundedReport(_)
                | Self::PreparedComparison(_)
                | Self::ScopedTrial(_)
        )
    }

    pub(super) fn honors_duty_delay(self) -> bool {
        matches!(
            self,
            Self::PendingDuty(_)
                | Self::DirectedDelay(_)
                | Self::TrialObjectName(_)
                | Self::GroundedReport(_)
                | Self::PreparedComparison(_)
                | Self::ScopedTrial(_)
        )
    }

    pub(super) fn requires_direct_delay(self) -> bool {
        matches!(
            self,
            Self::DirectedDelay(_)
                | Self::TrialObjectName(_)
                | Self::GroundedReport(_)
                | Self::PreparedComparison(_)
                | Self::ScopedTrial(_)
        )
    }

    pub(super) fn accepts_trial_object_alias(self) -> bool {
        matches!(
            self,
            Self::TrialObjectName(_)
                | Self::GroundedReport(_)
                | Self::PreparedComparison(_)
                | Self::ScopedTrial(_)
        )
    }

    pub(super) fn scoped_trial(self) -> bool {
        matches!(self, Self::ScopedTrial(_))
    }

    pub(super) fn prepares_comparison(self) -> bool {
        matches!(self, Self::PreparedComparison(_) | Self::ScopedTrial(_))
    }

    pub(super) fn accepts_literal_trial_report(self) -> bool {
        matches!(
            self,
            Self::GroundedReport(_) | Self::PreparedComparison(_) | Self::ScopedTrial(_)
        )
    }

    pub(super) fn mixed_trial_cues(self) -> bool {
        matches!(
            self,
            Self::ResponsiveToolTitle
                | Self::InvitationRecallTitle
                | Self::CourseReadbackToolTitle
                | Self::AddressedTaskToolTitle
                | Self::WitnessedDuty(0)
                | Self::ExplicitDuty(0)
                | Self::WorkQuestion(0)
                | Self::ScopedWorkQuestion(0)
                | Self::WorkFollowup(0)
                | Self::PendingDuty(0)
                | Self::DirectedDelay(0)
                | Self::TrialObjectName(0)
                | Self::GroundedReport(0)
                | Self::PreparedComparison(0)
                | Self::ScopedTrial(
                    0 | 11
                        | 22
                        | 33
                        | 44
                        | 55
                        | 66
                        | 77
                        | 88
                        | 99
                        | 110
                        | 121
                        | 132
                        | 143
                        | 154
                        | 165
                        | 176
                        | 187
                        | 198
                        | 209
                        | 220
                        | 231
                        | 242
                        | 253
                        | 264
                        | 275
                        | 286
                        | 297
                        | 308
                        | 319
                        | 330
                        | 341
                        | 352
                        | 363
                        | 374
                        | 385
                        | 396
                        | 407
                        | 418
                        | 429
                        | 440
                        | 451
                        | 462
                        | 473
                        | 484
                        | 495
                        | 506
                        | 517
                        | 528
                        | 539
                        | 550
                        | 561
                        | 572
                        | 583
                        | 594
                        | 605
                        | 616
                        | 627
                        | 638
                        | 649
                        | 660
                        | 671
                        | 682
                        | 693 | 704 | 715 | 726 | 737 | 748 | 759 | 770 | 781
                )
        )
    }

    pub(super) fn explicit_training_invitations(self) -> bool {
        matches!(
            self,
            Self::ResponsiveToolTitle
                | Self::InvitationRecallTitle
                | Self::CourseReadbackToolTitle
                | Self::AddressedTaskToolTitle
                | Self::WitnessedDuty(0)
                | Self::ExplicitDuty(0)
                | Self::WorkQuestion(0)
                | Self::ScopedWorkQuestion(0)
                | Self::WorkFollowup(0)
                | Self::PendingDuty(0)
                | Self::DirectedDelay(0)
                | Self::TrialObjectName(0)
                | Self::GroundedReport(0)
                | Self::PreparedComparison(0)
                | Self::ScopedTrial(
                    0 | 11
                        | 22
                        | 33
                        | 44
                        | 55
                        | 66
                        | 77
                        | 88
                        | 99
                        | 110
                        | 121
                        | 132
                        | 143
                        | 154
                        | 165
                        | 176
                        | 187
                        | 198
                        | 209
                        | 220
                        | 231
                        | 242
                        | 253
                        | 264
                        | 275
                        | 286
                        | 297
                        | 308
                        | 319
                        | 330
                        | 341
                        | 352
                        | 363
                        | 374
                        | 385
                        | 396
                        | 407
                        | 418
                        | 429
                        | 440
                        | 451
                        | 462
                        | 473
                        | 484
                        | 495
                        | 506
                        | 517
                        | 528
                        | 539
                        | 550
                        | 561
                        | 572
                        | 583
                        | 594
                        | 605
                        | 616
                        | 627
                        | 638
                        | 649
                        | 660
                        | 671
                        | 682
                        | 693 | 704 | 715 | 726 | 737 | 748 | 759 | 770 | 781
                )
        )
    }

    pub(super) fn training_invitation_recall(self) -> bool {
        matches!(
            self,
            Self::InvitationRecallTitle
                | Self::CourseReadbackToolTitle
                | Self::AddressedTaskToolTitle
                | Self::WitnessedDuty(0)
                | Self::ExplicitDuty(0)
                | Self::WorkQuestion(0)
                | Self::ScopedWorkQuestion(0)
                | Self::WorkFollowup(0)
                | Self::PendingDuty(0)
                | Self::DirectedDelay(0)
                | Self::TrialObjectName(0)
                | Self::GroundedReport(0)
                | Self::PreparedComparison(0)
                | Self::ScopedTrial(
                    0 | 11
                        | 22
                        | 33
                        | 44
                        | 55
                        | 66
                        | 77
                        | 88
                        | 99
                        | 110
                        | 121
                        | 132
                        | 143
                        | 154
                        | 165
                        | 176
                        | 187
                        | 198
                        | 209
                        | 220
                        | 231
                        | 242
                        | 253
                        | 264
                        | 275
                        | 286
                        | 297
                        | 308
                        | 319
                        | 330
                        | 341
                        | 352
                        | 363
                        | 374
                        | 385
                        | 396
                        | 407
                        | 418
                        | 429
                        | 440
                        | 451
                        | 462
                        | 473
                        | 484
                        | 495
                        | 506
                        | 517
                        | 528
                        | 539
                        | 550
                        | 561
                        | 572
                        | 583
                        | 594
                        | 605
                        | 616
                        | 627
                        | 638
                        | 649
                        | 660
                        | 671
                        | 682
                        | 693 | 704 | 715 | 726 | 737 | 748 | 759 | 770 | 781
                )
        )
    }

    pub(super) fn completed_course_readback(self) -> bool {
        matches!(
            self,
            Self::CourseReadbackToolTitle
                | Self::AddressedTaskToolTitle
                | Self::WitnessedDuty(0)
                | Self::ExplicitDuty(0)
                | Self::WorkQuestion(0)
                | Self::ScopedWorkQuestion(0)
                | Self::WorkFollowup(0)
                | Self::PendingDuty(0)
                | Self::DirectedDelay(0)
                | Self::TrialObjectName(0)
                | Self::GroundedReport(0)
                | Self::PreparedComparison(0)
                | Self::ScopedTrial(
                    0 | 11
                        | 22
                        | 33
                        | 44
                        | 55
                        | 66
                        | 77
                        | 88
                        | 99
                        | 110
                        | 121
                        | 132
                        | 143
                        | 154
                        | 165
                        | 176
                        | 187
                        | 198
                        | 209
                        | 220
                        | 231
                        | 242
                        | 253
                        | 264
                        | 275
                        | 286
                        | 297
                        | 308
                        | 319
                        | 330
                        | 341
                        | 352
                        | 363
                        | 374
                        | 385
                        | 396
                        | 407
                        | 418
                        | 429
                        | 440
                        | 451
                        | 462
                        | 473
                        | 484
                        | 495
                        | 506
                        | 517
                        | 528
                        | 539
                        | 550
                        | 561
                        | 572
                        | 583
                        | 594
                        | 605
                        | 616
                        | 627
                        | 638
                        | 649
                        | 660
                        | 671
                        | 682
                        | 693 | 704 | 715 | 726 | 737 | 748 | 759 | 770 | 781
                )
        )
    }

    pub(super) fn verified_trial_witness_limits(self) -> bool {
        self.reviewed_work()
    }

    pub(super) fn abbreviated_work_cues(self) -> bool {
        self.reviewed_work()
    }

    pub(super) fn asks_about_finished_work(self) -> bool {
        self.reviewed_work()
            || matches!(
                self,
                Self::RecalledToolTitle
                    | Self::ConsequentialToolTitle
                    | Self::AttributedToolTitle
                    | Self::ReportableToolTitle
            )
    }

    pub(super) fn assess_checked_practical(self) -> bool {
        matches!(
            self,
            Self::ConsequentialToolTitle
                | Self::AttributedToolTitle
                | Self::ReportableToolTitle
                | Self::ReviewedToolTitle
                | Self::ResponsiveToolTitle
                | Self::InvitationRecallTitle
                | Self::CourseReadbackToolTitle
                | Self::AddressedTaskToolTitle
                | Self::WitnessedDuty(0)
                | Self::ExplicitDuty(0)
                | Self::WorkQuestion(0)
                | Self::ScopedWorkQuestion(0)
                | Self::WorkFollowup(0)
                | Self::PendingDuty(0)
                | Self::DirectedDelay(0)
                | Self::TrialObjectName(0)
                | Self::GroundedReport(0)
                | Self::PreparedComparison(0)
                | Self::ScopedTrial(
                    0 | 11
                        | 22
                        | 33
                        | 44
                        | 55
                        | 66
                        | 77
                        | 88
                        | 99
                        | 110
                        | 121
                        | 132
                        | 143
                        | 154
                        | 165
                        | 176
                        | 187
                        | 198
                        | 209
                        | 220
                        | 231
                        | 242
                        | 253
                        | 264
                        | 275
                        | 286
                        | 297
                        | 308
                        | 319
                        | 330
                        | 341
                        | 352
                        | 363
                        | 374
                        | 385
                        | 396
                        | 407
                        | 418
                        | 429
                        | 440
                        | 451
                        | 462
                        | 473
                        | 484
                        | 495
                        | 506
                        | 517
                        | 528
                        | 539
                        | 550
                        | 561
                        | 572
                        | 583
                        | 594
                        | 605
                        | 616
                        | 627
                        | 638
                        | 649
                        | 660
                        | 671
                        | 682
                        | 693 | 704 | 715 | 726 | 737 | 748 | 759 | 770 | 781
                )
        )
    }

    pub(super) fn named_work_actor(self) -> bool {
        self.reviewed_work()
            || matches!(
                self,
                Self::ConsequentialToolTitle
                    | Self::AttributedToolTitle
                    | Self::ReportableToolTitle
            )
    }

    pub(super) fn named_work_recipient(self) -> bool {
        self.reviewed_work()
            || matches!(self, Self::AttributedToolTitle | Self::ReportableToolTitle)
    }

    pub(super) fn checked_work_execution(self) -> bool {
        self.reviewed_work() || self == Self::ReportableToolTitle
    }

    pub(super) fn reported_trial_accounts(self) -> bool {
        self.reviewed_work() || self == Self::ReportableToolTitle
    }

    pub(super) fn checked_title_tools(self) -> bool {
        matches!(
            self,
            Self::CheckedToolTitle
                | Self::RecalledToolTitle
                | Self::ConsequentialToolTitle
                | Self::AttributedToolTitle
                | Self::ReportableToolTitle
                | Self::ReviewedToolTitle
                | Self::ResponsiveToolTitle
                | Self::InvitationRecallTitle
                | Self::CourseReadbackToolTitle
                | Self::AddressedTaskToolTitle
                | Self::WitnessedDuty(0)
                | Self::ExplicitDuty(0)
                | Self::WorkQuestion(0)
                | Self::ScopedWorkQuestion(0)
                | Self::WorkFollowup(0)
                | Self::PendingDuty(0)
                | Self::DirectedDelay(0)
                | Self::TrialObjectName(0)
                | Self::GroundedReport(0)
                | Self::PreparedComparison(0)
                | Self::ScopedTrial(
                    0 | 11
                        | 22
                        | 33
                        | 44
                        | 55
                        | 66
                        | 77
                        | 88
                        | 99
                        | 110
                        | 121
                        | 132
                        | 143
                        | 154
                        | 165
                        | 176
                        | 187
                        | 198
                        | 209
                        | 220
                        | 231
                        | 242
                        | 253
                        | 264
                        | 275
                        | 286
                        | 297
                        | 308
                        | 319
                        | 330
                        | 341
                        | 352
                        | 363
                        | 374
                        | 385
                        | 396
                        | 407
                        | 418
                        | 429
                        | 440
                        | 451
                        | 462
                        | 473
                        | 484
                        | 495
                        | 506
                        | 517
                        | 528
                        | 539
                        | 550
                        | 561
                        | 572
                        | 583
                        | 594
                        | 605
                        | 616
                        | 627
                        | 638
                        | 649
                        | 660
                        | 671
                        | 682
                        | 693 | 704 | 715 | 726 | 737 | 748 | 759 | 770 | 781
                )
                | Self::LocatedTitle
                | Self::ClarifiedTitle
                | Self::CompoundPlacement(
                    0 | 11 | 22 | 33 | 44 | 55 | 66 | 77 | 88 | 99 | 110 | 121 | 132 | 143 | 154 | 165 | 176 | 187 | 198 | 209 | 220 | 231 | 242 | 253 | 264 | 275 | 286 | 297 | 308 | 319 | 330
                )
        )
    }
    pub(super) fn practical_methods(self) -> bool {
        matches!(self, Self::GroundedV29 | Self::EarlyToolsV29) || self.job_credit()
    }
    pub(super) fn job_credit(self) -> bool {
        matches!(self, Self::GroundedV30 | Self::EarlyToolsV30) || self.portable_handoffs()
    }
    pub(super) fn portable_handoffs(self) -> bool {
        self == Self::GroundedV31 || self.deliberate_practical_use()
    }
    pub(super) fn deliberate_practical_use(self) -> bool {
        self == Self::GroundedV32 || self.explicit_play_intent()
    }
    pub(super) fn explicit_play_intent(self) -> bool {
        self == Self::GroundedV33 || self.open_cooperation()
    }
    pub(super) fn open_cooperation(self) -> bool {
        self == Self::GroundedV34 || self.player_methods()
    }
    pub(super) fn player_methods(self) -> bool {
        self == Self::GroundedV35 || self.consent_terms()
    }
    pub(super) fn consent_terms(self) -> bool {
        self == Self::GroundedV36 || self.new_group_reading()
    }
    pub(super) fn new_group_reading(self) -> bool {
        self == Self::GroundedV37 || self.academy_term()
    }
    pub(super) fn academy_term(self) -> bool {
        self == Self::GroundedV38 || self.mark_comparisons()
    }
    pub(super) fn mark_comparisons(self) -> bool {
        self == Self::GroundedV39 || self.review_passages()
    }
    pub(super) fn review_passages(self) -> bool {
        matches!(
            self,
            Self::GroundedV40
                | Self::PracticalTitle
                | Self::WitnessHandoffTitle
                | Self::DirectedHandoffTitle
                | Self::OpenTrialTitle
                | Self::ComparativeTitle
                | Self::RoleAssentTitle
                | Self::SceneInquiryTitle
                | Self::ControlledTrialTitle
                | Self::KeeperCueTitle
                | Self::SceneAccountTitle
                | Self::SceneAccountPlain
                | Self::AttestedPlain
                | Self::AttestedTitle
                | Self::ReportPlain
                | Self::ReportTitle
                | Self::InitialSetupPlain
                | Self::InitialSetupTitle
                | Self::SituatedPlain
                | Self::SituatedTitle
                | Self::DirectedScenePlain
                | Self::DirectedSceneTitle
                | Self::WitnessDirectionPlain
                | Self::WitnessDirectionTitle
                | Self::OpenEpisodePlain
                | Self::OpenEpisodeTitle
                | Self::SceneContinuationPlain
                | Self::SceneContinuationTitle
                | Self::VerifiedVoicePlain
                | Self::VerifiedVoiceTitle
                | Self::ObservedActionPlain
                | Self::ObservedActionTitle
                | Self::WitnessedMotionPlain
                | Self::WitnessedMotionTitle
                | Self::PairedMotionPlain
                | Self::PairedMotionTitle
                | Self::IndependentMotionPlain
                | Self::IndependentMotionTitle
                | Self::PositionedMotionPlain
                | Self::PositionedMotionTitle
                | Self::LocatedMotionPlain
                | Self::LocatedMotionTitle
                | Self::SituatedAdvicePlain
                | Self::SituatedAdviceTitle
                | Self::ScopedReturnPlain
                | Self::ScopedReturnTitle
                | Self::WorkDivisionPlain
                | Self::WorkDivisionTitle
                | Self::SeparateWorkPlain
                | Self::SeparateWorkTitle
                | Self::AddressedWorkPlain
                | Self::AddressedWorkTitle
                | Self::SpokenDeliveryPlain
                | Self::SpokenDeliveryTitle
                | Self::CoveredShiftPlain
                | Self::CoveredShiftTitle
                | Self::ReportRelayPlain
                | Self::ReportRelayTitle
                | Self::ConfirmedInspectionTitle
                | Self::DetailedInspectionTitle
                | Self::SecondLookTitle
                | Self::OfferedLookTitle
                | Self::LivedTitle
                | Self::AddressedPlacesTitle
                | Self::SpokenTermsTitle
                | Self::SignalTermsTitle
                | Self::NamedSignalTitle
                | Self::StudioPledgeTitle
        ) || self.follow_on_assignments()
    }
    pub(super) fn follow_on_assignments(self) -> bool {
        self == Self::GroundedV41 || self.negotiated_instrument()
    }
    pub(super) fn negotiated_instrument(self) -> bool {
        self == Self::GroundedV42 || self.explicit_loan_assent()
    }
    pub(super) fn explicit_loan_assent(self) -> bool {
        self == Self::Grounded || self.observed_signals()
    }
    pub(super) fn observed_signals(self) -> bool {
        matches!(self, Self::Watch(_)) || self.contextual_signal_tools()
    }
    pub(super) fn contextual_signal_tools(self) -> bool {
        matches!(self, Self::ContextualWatch(_)) || self.witnessed_duties()
    }
    pub(super) fn witnessed_duties(self) -> bool {
        matches!(self, Self::WitnessedWatch(_)) || self.negotiated_watch()
    }
    pub(super) fn negotiated_watch(self) -> bool {
        matches!(
            self,
            Self::NegotiatedWatch(_)
                | Self::PracticalWatch(_)
                | Self::WitnessHandoffWatch(_)
                | Self::DirectedHandoffWatch(_)
                | Self::OpenTrialWatch(_)
                | Self::ComparativeWatch(_)
                | Self::RoleAssentWatch(_)
                | Self::SceneInquiryWatch(_)
        ) || self.controlled_trial()
    }
    pub(super) fn declared_operations(self) -> bool {
        matches!(self, Self::PracticalTitle | Self::PracticalWatch(_))
            || self.trial_follow_through()
    }
    pub(super) fn trial_follow_through(self) -> bool {
        matches!(
            self,
            Self::WitnessHandoffTitle | Self::WitnessHandoffWatch(_)
        ) || self.explicit_handoffs()
    }
    pub(super) fn explicit_handoffs(self) -> bool {
        matches!(
            self,
            Self::DirectedHandoffTitle | Self::DirectedHandoffWatch(_)
        ) || self.open_trial_conversation()
    }
    pub(super) fn open_trial_conversation(self) -> bool {
        // New Studio trials use the declared tool and its witness, without enabling
        // the separate field-mark investigation. Older trials replay under their recorded recipe.
        if self.checked_title_tools() {
            return true;
        }
        matches!(self, Self::OpenTrialTitle | Self::OpenTrialWatch(_)) || self.comparative_trials()
    }
    pub(super) fn comparative_trials(self) -> bool {
        matches!(self, Self::ComparativeTitle | Self::ComparativeWatch(_))
            || self.bound_role_assent()
    }
    pub(super) fn bound_role_assent(self) -> bool {
        matches!(self, Self::RoleAssentTitle | Self::RoleAssentWatch(_)) || self.scene_inquiry()
    }
    pub(super) fn scene_inquiry(self) -> bool {
        matches!(self, Self::SceneInquiryTitle | Self::SceneInquiryWatch(_))
            || self.controlled_trial()
    }
    pub(super) fn controlled_trial(self) -> bool {
        matches!(
            self,
            Self::ControlledTrialTitle | Self::ControlledTrialWatch(_)
        ) || self.keeper_cue()
    }
    pub(super) fn keeper_cue(self) -> bool {
        matches!(
            self,
            Self::KeeperCueTitle
                | Self::KeeperCueWatch(_)
                | Self::SceneAccountTitle
                | Self::SceneAccountWatch(_)
                | Self::AttestedWatch(_)
                | Self::AttestedTitle
                | Self::ReportWatch(_)
                | Self::ReportTitle
                | Self::InitialSetupWatch(_)
                | Self::InitialSetupTitle
                | Self::SituatedWatch(_)
                | Self::SituatedTitle
                | Self::DirectedSceneWatch(_)
                | Self::DirectedSceneTitle
                | Self::WitnessDirectionWatch(_)
                | Self::WitnessDirectionTitle
                | Self::OpenEpisodeWatch(_)
                | Self::OpenEpisodeTitle
                | Self::SceneContinuationWatch(_)
                | Self::SceneContinuationTitle
                | Self::VerifiedVoiceWatch(_)
                | Self::VerifiedVoiceTitle
                | Self::ObservedActionWatch(_)
                | Self::ObservedActionTitle
                | Self::WitnessedMotionWatch(_)
                | Self::WitnessedMotionTitle
                | Self::PairedMotionWatch(_)
                | Self::PairedMotionTitle
                | Self::IndependentMotionWatch(_)
                | Self::IndependentMotionTitle
                | Self::PositionedMotionWatch(_)
                | Self::PositionedMotionTitle
                | Self::LocatedMotionWatch(_)
                | Self::LocatedMotionTitle
                | Self::SituatedAdviceWatch(_)
                | Self::SituatedAdviceTitle
                | Self::ScopedReturnWatch(_)
                | Self::ScopedReturnTitle
                | Self::WorkDivisionWatch(_)
                | Self::WorkDivisionTitle
                | Self::SeparateWorkWatch(_)
                | Self::SeparateWorkTitle
                | Self::AddressedWorkWatch(_)
                | Self::AddressedWorkTitle
                | Self::SpokenDeliveryWatch(_)
                | Self::SpokenDeliveryTitle
                | Self::CoveredShiftWatch(_)
                | Self::CoveredShiftTitle
                | Self::ReportRelayWatch(_)
                | Self::ReportRelayTitle
                | Self::ConfirmedInspectionTitle
                | Self::DetailedInspectionTitle
                | Self::SecondLookTitle
                | Self::OfferedLookTitle
        )
    }
    pub(super) fn scene_account(self) -> bool {
        matches!(
            self,
            Self::SceneAccountWatch(_) | Self::SceneAccountTitle | Self::SceneAccountPlain
        ) || self.attestation()
    }
    pub(super) fn attestation(self) -> bool {
        matches!(
            self,
            Self::AttestedWatch(_) | Self::AttestedTitle | Self::AttestedPlain
        ) || self.report_to_others()
    }
    pub(super) fn report_to_others(self) -> bool {
        matches!(
            self,
            Self::ReportWatch(_) | Self::ReportTitle | Self::ReportPlain
        ) || self.initial_setup()
    }
    pub(super) fn initial_setup(self) -> bool {
        matches!(
            self,
            Self::InitialSetupWatch(_) | Self::InitialSetupTitle | Self::InitialSetupPlain
        ) || self.situated_requests()
    }
    pub(super) fn situated_requests(self) -> bool {
        matches!(
            self,
            Self::SituatedWatch(_) | Self::SituatedTitle | Self::SituatedPlain
        ) || self.directed_scene()
    }
    pub(super) fn active_loan_return(self) -> bool {
        self.located_deeds()
            || self.reviewed_work()
            || matches!(
                self,
                Self::ActiveLoanWatch(_)
                    | Self::ActiveLoanTitle
                    | Self::ActiveLoanPlain
                    | Self::CheckedToolTitle
                    | Self::RecalledToolTitle
                    | Self::ConsequentialToolTitle
                    | Self::AttributedToolTitle
                    | Self::ReportableToolTitle
            )
    }
    pub(super) fn attributed_report_questions(self) -> bool {
        self.active_loan_return()
            || matches!(
                self,
                Self::ObserverAccountWatch(_)
                    | Self::ObserverAccountTitle
                    | Self::ObserverAccountPlain
            )
    }
    pub(super) fn positioned_trials(self) -> bool {
        self.attributed_report_questions()
            || matches!(
                self,
                Self::PositionedTrialWatch(_)
                    | Self::PositionedTrialTitle
                    | Self::PositionedTrialPlain
            )
    }
    pub(super) fn observer_setup(self) -> bool {
        self.positioned_trials()
            || matches!(
                self,
                Self::ObserverSetupWatch(_) | Self::ObserverSetupTitle | Self::ObserverSetupPlain
            )
    }
    pub(super) fn named_deeds(self) -> bool {
        self.observer_setup()
            || matches!(
                self,
                Self::NamedDeedWatch(_) | Self::NamedDeedTitle | Self::NamedDeedPlain
            )
    }
    pub(super) fn task_replies(self) -> bool {
        self.named_deeds()
            || matches!(
                self,
                Self::TaskReplyWatch(_) | Self::TaskReplyTitle | Self::TaskReplyPlain
            )
    }
    pub(super) fn qualified_actions(self) -> bool {
        self.task_replies()
            || matches!(
                self,
                Self::QualifiedActionTitle
                    | Self::QualifiedActionPlain
                    | Self::QualifiedActionWatch(_)
            )
    }
    pub(super) fn studio_pledges(self) -> bool {
        if self.qualified_actions() {
            return true;
        }
        matches!(
            self,
            Self::StudioPledgeTitle | Self::StudioPledgePlain | Self::StudioPledgeWatch(_)
        )
    }
    pub(super) fn named_signals(self) -> bool {
        if self.studio_pledges() {
            return true;
        }
        matches!(
            self,
            Self::NamedSignalTitle | Self::NamedSignalPlain | Self::NamedSignalWatch(_)
        )
    }
    pub(super) fn return_signals(self) -> bool {
        if self.named_signals() {
            return true;
        }
        matches!(
            self,
            Self::SignalTermsTitle | Self::SignalTermsPlain | Self::SignalTermsWatch(_)
        )
    }
    pub(super) fn spoken_terms(self) -> bool {
        if self.return_signals() {
            return true;
        }
        matches!(
            self,
            Self::SpokenTermsTitle | Self::SpokenTermsPlain | Self::SpokenTermsWatch(_)
        )
    }
    pub(super) fn addressed_places(self) -> bool {
        if self.spoken_terms() {
            return true;
        }
        matches!(
            self,
            Self::AddressedPlacesTitle | Self::AddressedPlacesPlain | Self::AddressedPlacesWatch(_)
        )
    }
    pub(super) fn lived_consequences(self) -> bool {
        if self.addressed_places() {
            return true;
        }
        matches!(
            self,
            Self::LivedTitle | Self::LivedPlain | Self::LivedWatch(_)
        )
    }
    pub(super) fn offered_look(self) -> bool {
        if self.lived_consequences() {
            return true;
        }
        matches!(
            self,
            Self::OfferedLookTitle | Self::OfferedLookPlain | Self::OfferedLookWatch(_)
        )
    }
    pub(super) fn second_look(self) -> bool {
        if self.offered_look() {
            return true;
        }
        matches!(
            self,
            Self::SecondLookTitle | Self::SecondLookPlain | Self::SecondLookWatch(_)
        )
    }
    pub(super) fn detailed_inspection(self) -> bool {
        if self.second_look() {
            return true;
        }
        matches!(
            self,
            Self::DetailedInspectionTitle
                | Self::DetailedInspectionPlain
                | Self::DetailedInspectionWatch(_)
        )
    }
    pub(super) fn confirmed_inspection(self) -> bool {
        if self.detailed_inspection() {
            return true;
        }
        matches!(
            self,
            Self::ConfirmedInspectionTitle
                | Self::ConfirmedInspectionPlain
                | Self::ConfirmedInspectionWatch(_)
        )
    }
    pub(super) fn report_relay(self) -> bool {
        if self.confirmed_inspection() {
            return true;
        }
        matches!(
            self,
            Self::ReportRelayWatch(_) | Self::ReportRelayTitle | Self::ReportRelayPlain
        )
    }
    pub(super) fn covered_shift(self) -> bool {
        if self.report_relay() {
            return true;
        }
        matches!(
            self,
            Self::CoveredShiftWatch(_) | Self::CoveredShiftTitle | Self::CoveredShiftPlain
        )
    }
    pub(super) fn spoken_delivery(self) -> bool {
        self.covered_shift()
            || matches!(
                self,
                Self::SpokenDeliveryWatch(_)
                    | Self::SpokenDeliveryTitle
                    | Self::SpokenDeliveryPlain
            )
    }
    pub(super) fn addressed_work_recall(self) -> bool {
        self.spoken_delivery()
            || matches!(
                self,
                Self::AddressedWorkWatch(_) | Self::AddressedWorkTitle | Self::AddressedWorkPlain
            )
    }
    pub(super) fn separate_work_roles(self) -> bool {
        self.addressed_work_recall()
            || matches!(
                self,
                Self::SeparateWorkWatch(_) | Self::SeparateWorkTitle | Self::SeparateWorkPlain
            )
    }
    pub(super) fn work_division(self) -> bool {
        self.separate_work_roles()
            || matches!(
                self,
                Self::WorkDivisionWatch(_) | Self::WorkDivisionTitle | Self::WorkDivisionPlain
            )
    }
    pub(super) fn scoped_return(self) -> bool {
        matches!(
            self,
            Self::ScopedReturnWatch(_) | Self::ScopedReturnTitle | Self::ScopedReturnPlain
        ) || self.work_division()
    }
    pub(super) fn situated_advice(self) -> bool {
        matches!(
            self,
            Self::SituatedAdviceWatch(_) | Self::SituatedAdviceTitle | Self::SituatedAdvicePlain
        ) || self.scoped_return()
    }
    pub(super) fn located_motion(self) -> bool {
        matches!(
            self,
            Self::LocatedMotionWatch(_) | Self::LocatedMotionTitle | Self::LocatedMotionPlain
        ) || self.situated_advice()
    }
    pub(super) fn positioned_motion(self) -> bool {
        matches!(
            self,
            Self::PositionedMotionWatch(_)
                | Self::PositionedMotionTitle
                | Self::PositionedMotionPlain
        ) || self.located_motion()
    }
    pub(super) fn independent_motion(self) -> bool {
        matches!(
            self,
            Self::IndependentMotionWatch(_)
                | Self::IndependentMotionTitle
                | Self::IndependentMotionPlain
        ) || self.positioned_motion()
    }
    pub(super) fn paired_motion(self) -> bool {
        matches!(
            self,
            Self::PairedMotionWatch(_) | Self::PairedMotionTitle | Self::PairedMotionPlain
        ) || self.independent_motion()
    }
    pub(super) fn witnessed_motion(self) -> bool {
        matches!(
            self,
            Self::WitnessedMotionWatch(_) | Self::WitnessedMotionTitle | Self::WitnessedMotionPlain
        ) || self.paired_motion()
    }
    pub(super) fn observed_action(self) -> bool {
        matches!(
            self,
            Self::ObservedActionWatch(_) | Self::ObservedActionTitle | Self::ObservedActionPlain
        ) || self.witnessed_motion()
    }
    pub(super) fn verified_voice(self) -> bool {
        matches!(
            self,
            Self::VerifiedVoiceWatch(_) | Self::VerifiedVoiceTitle | Self::VerifiedVoicePlain
        ) || self.observed_action()
    }
    pub(super) fn scene_continuation(self) -> bool {
        matches!(
            self,
            Self::SceneContinuationWatch(_)
                | Self::SceneContinuationTitle
                | Self::SceneContinuationPlain
        ) || self.verified_voice()
    }
    pub(super) fn open_episode(self) -> bool {
        matches!(
            self,
            Self::OpenEpisodeWatch(_) | Self::OpenEpisodeTitle | Self::OpenEpisodePlain
        ) || self.scene_continuation()
    }
    pub(super) fn witness_direction(self) -> bool {
        matches!(
            self,
            Self::WitnessDirectionWatch(_)
                | Self::WitnessDirectionTitle
                | Self::WitnessDirectionPlain
        ) || self.open_episode()
    }
    pub(super) fn directed_scene(self) -> bool {
        matches!(
            self,
            Self::DirectedSceneWatch(_) | Self::DirectedSceneTitle | Self::DirectedScenePlain
        ) || self.witness_direction()
    }
    pub(super) fn later_assignment_count(self) -> usize {
        match self {
            Self::Watch(count)
            | Self::ContextualWatch(count)
            | Self::WitnessedWatch(count)
            | Self::NegotiatedWatch(count)
            | Self::PracticalWatch(count)
            | Self::WitnessHandoffWatch(count)
            | Self::DirectedHandoffWatch(count)
            | Self::OpenTrialWatch(count)
            | Self::ComparativeWatch(count)
            | Self::RoleAssentWatch(count)
            | Self::SceneInquiryWatch(count)
            | Self::ControlledTrialWatch(count)
            | Self::KeeperCueWatch(count)
            | Self::SceneAccountWatch(count)
            | Self::AttestedWatch(count)
            | Self::ReportWatch(count)
            | Self::InitialSetupWatch(count)
            | Self::SituatedWatch(count)
            | Self::DirectedSceneWatch(count)
            | Self::WitnessDirectionWatch(count)
            | Self::OpenEpisodeWatch(count)
            | Self::SceneContinuationWatch(count)
            | Self::VerifiedVoiceWatch(count)
            | Self::ObservedActionWatch(count)
            | Self::WitnessedMotionWatch(count)
            | Self::PairedMotionWatch(count)
            | Self::IndependentMotionWatch(count)
            | Self::PositionedMotionWatch(count)
            | Self::LocatedMotionWatch(count)
            | Self::SituatedAdviceWatch(count)
            | Self::ScopedReturnWatch(count)
            | Self::WorkDivisionWatch(count)
            | Self::SeparateWorkWatch(count)
            | Self::AddressedWorkWatch(count)
            | Self::SpokenDeliveryWatch(count)
            | Self::CoveredShiftWatch(count)
            | Self::ReportRelayWatch(count)
            | Self::ConfirmedInspectionWatch(count)
            | Self::DetailedInspectionWatch(count)
            | Self::SecondLookWatch(count)
            | Self::OfferedLookWatch(count)
            | Self::LivedWatch(count)
            | Self::AddressedPlacesWatch(count)
            | Self::SpokenTermsWatch(count)
            | Self::SignalTermsWatch(count)
            | Self::NamedSignalWatch(count)
            | Self::StudioPledgeWatch(count)
            | Self::QualifiedActionWatch(count)
            | Self::TaskReplyWatch(count)
            | Self::NamedDeedWatch(count)
            | Self::ObserverSetupWatch(count)
            | Self::PositionedTrialWatch(count)
            | Self::ObserverAccountWatch(count)
            | Self::ActiveLoanWatch(count)
            | Self::LocatedWatch(count)
            | Self::ClarifiedWatch(count)
            | Self::ReviewedWatch(count)
            | Self::AddressedTaskWatch(count) => usize::from(count),
            Self::WitnessedDuty(kind @ 2..)
            | Self::ExplicitDuty(kind @ 2..)
            | Self::WorkQuestion(kind @ 2..)
            | Self::ScopedWorkQuestion(kind @ 2..)
            | Self::WorkFollowup(kind @ 2..)
            | Self::PendingDuty(kind @ 2..)
            | Self::DirectedDelay(kind @ 2..)
            | Self::TrialObjectName(kind @ 2..)
            | Self::GroundedReport(kind @ 2..)
            | Self::PreparedComparison(kind @ 2..) => usize::from(kind - 2),
            Self::ScopedTrial(kind) => usize::from((kind % 11).saturating_sub(2)),
            Self::CompoundPlacement(kind) => usize::from((kind % 11).saturating_sub(2)),
            _ => 0,
        }
    }
    pub(super) fn version(self) -> Option<u16> {
        match self {
            Self::GroundedV3 => Some(3),
            Self::GroundedV4 => Some(4),
            Self::GroundedV5 | Self::GuidedV5 => Some(5),
            Self::GroundedV6 => Some(6),
            Self::GroundedV7 => Some(7),
            Self::GroundedV8 => Some(8),
            Self::GroundedV9 => Some(9),
            Self::GroundedV10 => Some(10),
            Self::GroundedV11 => Some(11),
            Self::GroundedV12 => Some(12),
            Self::GroundedV13 => Some(13),
            Self::GroundedV14 => Some(14),
            Self::GroundedV15 => Some(15),
            Self::GroundedV16 => Some(16),
            Self::GroundedV17 => Some(17),
            Self::GroundedV18 => Some(18),
            Self::GroundedV19 => Some(19),
            Self::GroundedV20 => Some(20),
            Self::GroundedV21 => Some(21),
            Self::GroundedV22 => Some(22),
            Self::GroundedV23 => Some(23),
            Self::GroundedV24 => Some(24),
            Self::GroundedV25 => Some(25),
            Self::GroundedV26 => Some(26),
            Self::GroundedV27 => Some(27),
            Self::GroundedV28 => Some(28),
            Self::GroundedV29 | Self::EarlyToolsV29 => Some(29),
            Self::GroundedV30 | Self::EarlyToolsV30 => Some(30),
            Self::GroundedV31 => Some(31),
            Self::GroundedV32 => Some(32),
            Self::GroundedV33 => Some(33),
            Self::GroundedV34 => Some(34),
            Self::GroundedV35 => Some(35),
            Self::GroundedV36 => Some(36),
            Self::GroundedV37 => Some(37),
            Self::GroundedV38 => Some(38),
            Self::GroundedV39 => Some(39),
            Self::GroundedV40 => Some(40),
            Self::GroundedV41 => Some(41),
            Self::GroundedV42 => Some(42),
            Self::Grounded => Some(43),
            Self::Watch(count) => Some(44 + u16::from(count)),
            Self::ContextualWatch(count) => Some(53 + u16::from(count)),
            Self::WitnessedWatch(count) => Some(62 + u16::from(count)),
            Self::NegotiatedWatch(count) => Some(71 + u16::from(count)),
            Self::PracticalWatch(count) => Some(80 + u16::from(count)),
            Self::PracticalTitle => Some(89),
            Self::WitnessHandoffWatch(count) => Some(90 + u16::from(count)),
            Self::WitnessHandoffTitle => Some(99),
            Self::DirectedHandoffWatch(count) => Some(100 + u16::from(count)),
            Self::DirectedHandoffTitle => Some(109),
            Self::OpenTrialWatch(count) => Some(110 + u16::from(count)),
            Self::OpenTrialTitle => Some(119),
            Self::ComparativeWatch(count) => Some(120 + u16::from(count)),
            Self::ComparativeTitle => Some(129),
            Self::RoleAssentWatch(count) => Some(130 + u16::from(count)),
            Self::RoleAssentTitle => Some(139),
            Self::SceneInquiryWatch(count) => Some(140 + u16::from(count)),
            Self::SceneInquiryTitle => Some(149),
            Self::ControlledTrialWatch(count) => Some(150 + u16::from(count)),
            Self::ControlledTrialTitle => Some(159),
            Self::KeeperCueWatch(count) => Some(160 + u16::from(count)),
            Self::KeeperCueTitle => Some(169),
            Self::SceneAccountWatch(count) => Some(170 + u16::from(count)),
            Self::SceneAccountTitle => Some(179),
            Self::SceneAccountPlain => Some(180),
            Self::AttestedWatch(count) => Some(190 + u16::from(count)),
            Self::AttestedTitle => Some(199),
            Self::AttestedPlain => Some(200),
            Self::ReportWatch(count) => Some(210 + u16::from(count)),
            Self::ReportTitle => Some(219),
            Self::ReportPlain => Some(220),
            Self::InitialSetupWatch(count) => Some(230 + u16::from(count)),
            Self::InitialSetupTitle => Some(239),
            Self::InitialSetupPlain => Some(240),
            Self::SituatedWatch(count) => Some(241 + u16::from(count)),
            Self::SituatedTitle => Some(250),
            Self::SituatedPlain => Some(251),
            Self::DirectedSceneWatch(count) => Some(252 + u16::from(count)),
            Self::DirectedSceneTitle => Some(261),
            Self::DirectedScenePlain => Some(262),
            Self::WitnessDirectionWatch(count) => Some(263 + u16::from(count)),
            Self::WitnessDirectionTitle => Some(272),
            Self::WitnessDirectionPlain => Some(273),
            Self::OpenEpisodeWatch(count) => Some(274 + u16::from(count)),
            Self::OpenEpisodeTitle => Some(283),
            Self::OpenEpisodePlain => Some(284),
            Self::SceneContinuationWatch(count) => Some(285 + u16::from(count)),
            Self::SceneContinuationTitle => Some(294),
            Self::SceneContinuationPlain => Some(295),
            Self::VerifiedVoiceWatch(count) => Some(296 + u16::from(count)),
            Self::VerifiedVoiceTitle => Some(305),
            Self::VerifiedVoicePlain => Some(306),
            Self::ObservedActionWatch(count) => Some(307 + u16::from(count)),
            Self::ObservedActionTitle => Some(316),
            Self::ObservedActionPlain => Some(317),
            Self::WitnessedMotionWatch(count) => Some(318 + u16::from(count)),
            Self::WitnessedMotionTitle => Some(327),
            Self::WitnessedMotionPlain => Some(328),
            Self::PairedMotionWatch(count) => Some(329 + u16::from(count)),
            Self::PairedMotionTitle => Some(338),
            Self::PairedMotionPlain => Some(339),
            Self::IndependentMotionWatch(count) => Some(340 + u16::from(count)),
            Self::IndependentMotionTitle => Some(349),
            Self::IndependentMotionPlain => Some(350),
            Self::PositionedMotionWatch(count) => Some(351 + u16::from(count)),
            Self::PositionedMotionTitle => Some(360),
            Self::PositionedMotionPlain => Some(361),
            Self::LocatedMotionWatch(count) => Some(362 + u16::from(count)),
            Self::LocatedMotionTitle => Some(371),
            Self::LocatedMotionPlain => Some(372),
            Self::SituatedAdviceWatch(count) => Some(373 + u16::from(count)),
            Self::SituatedAdviceTitle => Some(382),
            Self::SituatedAdvicePlain => Some(383),
            Self::ScopedReturnWatch(count) => Some(384 + u16::from(count)),
            Self::ScopedReturnTitle => Some(393),
            Self::ScopedReturnPlain => Some(394),
            Self::WorkDivisionWatch(count) => Some(395 + u16::from(count)),
            Self::WorkDivisionTitle => Some(404),
            Self::WorkDivisionPlain => Some(405),
            Self::SeparateWorkWatch(count) => Some(406 + u16::from(count)),
            Self::SeparateWorkTitle => Some(415),
            Self::SeparateWorkPlain => Some(416),
            Self::AddressedWorkWatch(count) => Some(417 + u16::from(count)),
            Self::AddressedWorkTitle => Some(426),
            Self::AddressedWorkPlain => Some(427),
            Self::SpokenDeliveryWatch(count) => Some(428 + u16::from(count)),
            Self::SpokenDeliveryTitle => Some(437),
            Self::SpokenDeliveryPlain => Some(438),
            Self::CoveredShiftWatch(count) => Some(439 + u16::from(count)),
            Self::CoveredShiftTitle => Some(448),
            Self::CoveredShiftPlain => Some(449),
            Self::ConfirmedInspectionWatch(count) => Some(461 + u16::from(count)),
            Self::ConfirmedInspectionTitle => Some(470),
            Self::ConfirmedInspectionPlain => Some(471),
            Self::DetailedInspectionWatch(n) => Some(472 + u16::from(n)),
            Self::DetailedInspectionTitle => Some(481),
            Self::DetailedInspectionPlain => Some(482),
            Self::SecondLookWatch(n) => Some(483 + u16::from(n)),
            Self::SecondLookTitle => Some(492),
            Self::SecondLookPlain => Some(493),
            Self::SpokenTermsWatch(n) => Some(527 + u16::from(n)),
            Self::SpokenTermsTitle => Some(536),
            Self::SpokenTermsPlain => Some(537),
            Self::SignalTermsWatch(n) => Some(538 + u16::from(n)),
            Self::SignalTermsTitle => Some(547),
            Self::SignalTermsPlain => Some(548),
            Self::NamedSignalWatch(n) => Some(549 + u16::from(n)),
            Self::NamedSignalTitle => Some(558),
            Self::NamedSignalPlain => Some(559),
            Self::StudioPledgeWatch(n) => Some(560 + u16::from(n)),
            Self::StudioPledgeTitle => Some(569),
            Self::StudioPledgePlain => Some(570),
            Self::QualifiedActionWatch(n) => Some(571 + u16::from(n)),
            Self::QualifiedActionTitle => Some(580),
            Self::QualifiedActionPlain => Some(581),
            Self::TaskReplyWatch(n) => Some(582 + u16::from(n)),
            Self::TaskReplyTitle => Some(591),
            Self::TaskReplyPlain => Some(592),
            Self::NamedDeedWatch(n) => Some(593 + u16::from(n)),
            Self::NamedDeedTitle => Some(602),
            Self::NamedDeedPlain => Some(603),
            Self::ObserverSetupWatch(n) => Some(604 + u16::from(n)),
            Self::ObserverSetupTitle => Some(613),
            Self::ObserverSetupPlain => Some(614),
            Self::PositionedTrialWatch(n) => Some(615 + u16::from(n)),
            Self::PositionedTrialTitle => Some(624),
            Self::PositionedTrialPlain => Some(625),
            Self::ObserverAccountWatch(n) => Some(626 + u16::from(n)),
            Self::ObserverAccountTitle => Some(635),
            Self::ObserverAccountPlain => Some(636),
            Self::ActiveLoanWatch(n) => Some(637 + u16::from(n)),
            Self::ActiveLoanTitle => Some(646),
            Self::ActiveLoanPlain => Some(647),
            Self::CheckedToolTitle => Some(648),
            Self::RecalledToolTitle => Some(671),
            Self::ConsequentialToolTitle => Some(672),
            Self::AttributedToolTitle => Some(673),
            Self::ReportableToolTitle => Some(674),
            Self::ReviewedToolTitle => Some(675),
            Self::ResponsiveToolTitle => Some(686),
            Self::InvitationRecallTitle => Some(687),
            Self::CourseReadbackToolTitle => Some(688),
            Self::AddressedTaskToolTitle => Some(689),
            Self::AddressedTaskPlain => Some(690),
            Self::AddressedTaskWatch(n) => Some(691 + u16::from(n)),
            Self::WitnessedDuty(kind) => Some(700 + u16::from(kind)),
            Self::ExplicitDuty(kind) => Some(711 + u16::from(kind)),
            Self::WorkQuestion(kind) => Some(722 + u16::from(kind)),
            Self::ScopedWorkQuestion(kind) => Some(733 + u16::from(kind)),
            Self::WorkFollowup(kind) => Some(744 + u16::from(kind)),
            Self::PendingDuty(kind) => Some(755 + u16::from(kind)),
            Self::DirectedDelay(kind) => Some(766 + u16::from(kind)),
            Self::TrialObjectName(kind) => Some(777 + u16::from(kind)),
            Self::GroundedReport(kind) => Some(788 + u16::from(kind)),
            Self::PreparedComparison(kind) => Some(799 + u16::from(kind)),
            Self::ScopedTrial(kind) => Some(810 + kind),
            Self::CompoundPlacement(kind) => Some(2000 + kind),
            Self::ReviewedPlain => Some(676),
            Self::ReviewedWatch(n) => Some(677 + u16::from(n)),
            Self::ClarifiedTitle => Some(660),
            Self::ClarifiedPlain => Some(661),
            Self::ClarifiedWatch(n) => Some(662 + u16::from(n)),
            Self::LocatedTitle => Some(649),
            Self::LocatedPlain => Some(650),
            Self::LocatedWatch(n) => Some(651 + u16::from(n)),
            Self::AddressedPlacesWatch(n) => Some(516 + u16::from(n)),
            Self::AddressedPlacesTitle => Some(525),
            Self::AddressedPlacesPlain => Some(526),
            Self::LivedWatch(n) => Some(505 + u16::from(n)),
            Self::LivedTitle => Some(514),
            Self::LivedPlain => Some(515),
            Self::OfferedLookWatch(n) => Some(494 + u16::from(n)),
            Self::OfferedLookTitle => Some(503),
            Self::OfferedLookPlain => Some(504),
            Self::ReportRelayWatch(count) => Some(450 + u16::from(count)),
            Self::ReportRelayTitle => Some(459),
            Self::ReportRelayPlain => Some(460),
            _ => None,
        }
    }
}

fn enabled(seed: &Seed, request: &Request) -> bool {
    request
        .intent
        .addressed_dialogue()
        .is_some_and(|(_, _, audience)| !audience.contains(&seed.player))
        && seed
            .initial_world
            .as_ref()
            .is_some_and(crate::story_authoring::InitialWorldOriginV1::is_manual)
}

pub(super) fn narration(
    seed: &Seed,
    request: &Request,
    events: &[AcceptedEvent],
) -> Option<String> {
    if enabled(seed, request) {
        if let Effect::CreatorDialogue(effects) = &events.last()?.outcome {
            if let Some(guest) = effects
                .gameplay
                .iter()
                .filter_map(|g| g.division.as_ref())
                .find(|d| d.step == "choose")
            {
                return Some(guest.answer.clone());
            }
        }
        if let Effect::Said(claim) = &events.last()?.outcome {
            if claim.speaker != seed.player {
                return Some(claim.text.clone());
            }
        }
    }
    None
}

fn recall_requested(text: &str, topics: &BTreeSet<String>, recipe: CreatorRecipe) -> bool {
    ["remember", "earlier", "previously"]
        .iter()
        .any(|word| topics.contains(*word))
        || topics.contains("before")
            && (!recipe.observation_queries()
                || !crate::story_authoring::asks_about_observation(
                    &words(text).collect::<Vec<_>>(),
                    true,
                ))
}

// A memory check asks whether a previous disclosure reached this audience.
// Keep the topic separate from the question's own mention of those words.
fn player_recall_topic(tokens: &[String]) -> Option<&[String]> {
    if let Some((kind, rest)) = tokens.split_first() {
        // “What label did I tell you I use?” names the topic before the
        // question about the earlier disclosure. The rest describes its use.
        if matches!(kind.as_str(), "what" | "which") {
            if let Some(index) = rest.windows(4).take(5).position(|sequence| {
                sequence
                    .iter()
                    .map(String::as_str)
                    .eq(["did", "i", "tell", "you"])
            }) {
                if index > 0 {
                    return Some(&rest[..index]);
                }
            }
        }
    }

    let prefix = [
        &["did", "you", "hear", "me"][..],
        &["have", "you", "heard", "me"],
        &["do", "you", "remember", "me"],
        &["did", "i"],
        &["have", "i"],
        &["what", "did", "i"],
    ]
    .into_iter()
    .find(|prefix| {
        tokens
            .iter()
            .map(String::as_str)
            .take(prefix.len())
            .eq(prefix.iter().copied())
    })?;
    let (verb, tail) = tokens.get(prefix.len()..)?.split_first()?;
    let topic = match verb.as_str() {
        "mention" | "mentioned" | "mentioning" | "say" | "saying" | "said" => tail,
        "tell" | "told" | "telling" if tail.first().is_some_and(|word| word == "you") => &tail[1..],
        _ => return None,
    };
    let topic = if topic
        .first()
        .is_some_and(|word| matches!(word.as_str(), "about" | "that"))
    {
        &topic[1..]
    } else {
        topic
    };
    (!topic.is_empty()).then_some(topic)
}

fn recall_prompt(prior: Option<&Claim>) -> String {
    prior.map_or_else(
        || "We’ve only just started talking. What would you like me to remember?".into(),
        |claim| {
            let quoted: String = claim.text.trim().chars().take(160).collect();
            format!("You said, “{quoted}” What would you like to return to?")
        },
    )
}

fn ordinary_prompt(input: &str) -> &'static str {
    if input.trim_end().ends_with('?') {
        CLARIFICATION_PROMPT
    } else {
        LISTENING_PROMPT
    }
}

impl Engine {
    /// Compatibility with receipts that record the spoken answer and its
    /// effects, but not whether a rule supplied a read-only state answer.
    /// Re-evaluate only that rule selection on the historical projection. A
    /// match distinguishes a concrete answer from generic inquiry narration.
    #[cfg(feature = "host")]
    pub(crate) fn rule_answered_state_query(&self, receipt: &Receipt) -> bool {
        let Intent::Dialogue { text, audience, .. } = &receipt.request().intent else {
            return false;
        };
        let Some(listener) = audience.first() else {
            return false;
        };
        let Some(effects) = receipt
            .events()
            .iter()
            .find_map(|event| match event.outcome() {
                Effect::CreatorDialogue(effects) => Some(effects),
                _ => None,
            })
        else {
            return false;
        };
        // A lead may be the recorded answer itself (custody, condition, or another
        // witnessed fact). Its presence does not make the reply improvisational.
        if effects.input_kind.is_none()
            || effects
                .gameplay
                .iter()
                .any(|record| record.kind != CreatorGameplayKind::Lead)
        {
            return false;
        }
        let Ok(before) = self.at_revision(receipt.request().expected_revision) else {
            return true;
        };
        let rules = before
            .seed
            .initial_world
            .as_ref()
            .and_then(|origin| origin.creator_rules.as_ref());
        CreatorRecipe::replay_event_versions(receipt.events(), &receipt.request().intent)
            .iter()
            .any(|recipe| {
                let mut state = before
                    .state
                    .creator
                    .clone()
                    .unwrap_or_else(|| CreatorState::new(rules));
                before
                    .creator_gameplay(
                        &mut state,
                        listener,
                        audience,
                        text,
                        effects.source,
                        *recipe,
                    )
                    .is_ok_and(|turn| turn.reply.as_deref() == Some(receipt.narration()))
            })
    }

    fn manual_prior_claim(&self, listener: &str, through: u64) -> Option<&Claim> {
        self.state.claims.iter().rev().find(|claim| {
            claim.source <= through
                && claim.speaker == self.seed.player
                && claim.audience.contains(listener)
        })
    }

    /// Reconstruct an answer from the events this audience heard before this
    /// question. Also used to present saved turns that predate this recall rule.
    pub(crate) fn witnessed_answer(&self, request: &Request) -> Option<String> {
        if request
            .intent
            .addressed_dialogue()
            .is_some_and(|(text, _, _)| super::creator_gameplay::handoff::asks_report(text))
        {
            let prior = self
                .records
                .iter()
                .rev()
                .filter_map(CanonicalRecord::receipt)
                .find(|r| r.request().turn == request.turn);
            if prior.is_some_and(|r| {
                r.events().iter().any(|e| {
                    let Effect::CreatorDialogue(fx) = e.outcome() else {
                        return false;
                    };
                    fx.gameplay
                        .iter()
                        .any(|g| g.handoff.is_some() || g.title == "No shared report")
                })
            }) {
                return None;
            }
        }
        self.witnessed_answer_for(request, true)
    }

    fn witnessed_answer_for(&self, request: &Request, include_player: bool) -> Option<String> {
        let origin = self.seed.initial_world.as_ref()?;
        if !origin.is_manual() {
            return None;
        }
        let (text, listener, audience) = request.intent.addressed_dialogue()?;
        let tokens = words(text).collect::<Vec<_>>();
        let direct_question = text.split_once(',').and_then(|(address, question)| {
            let name = &self.state.actors.get(listener)?.name;
            (address.trim().eq_ignore_ascii_case(name)
                || name
                    .split_whitespace()
                    .next()
                    .is_some_and(|first| address.trim().eq_ignore_ascii_case(first)))
            .then_some(question)
        });
        let direct_tokens = direct_question.map(|question| words(question).collect::<Vec<_>>());
        if let Some(topic) = include_player
            .then(|| player_recall_topic(direct_tokens.as_deref().unwrap_or(&tokens)))
            .flatten()
        {
            let terms = topic
                .iter()
                .filter(|word| {
                    !matches!(
                        word.as_str(),
                        "a" | "an"
                            | "the"
                            | "to"
                            | "you"
                            | "about"
                            | "that"
                            | "my"
                            | "our"
                            | "your"
                            | "was"
                            | "is"
                            | "of"
                            | "with"
                            | "had"
                            | "has"
                            | "earlier"
                            | "before"
                            | "already"
                    )
                })
                .collect::<Vec<_>>();
            if terms.is_empty() {
                return None;
            }
            let earlier = self
                .state
                .claims
                .iter()
                .rev()
                .filter(|claim| {
                    claim.source <= request.expected_revision
                        && claim.speaker == self.seed.player
                        && audience.is_subset(&claim.audience)
                        && !claim.text.trim_end().ends_with('?')
                })
                .find(|claim| {
                    let spoken = words(&claim.text).collect::<Vec<_>>();
                    player_recall_topic(&spoken).is_none()
                        && terms.iter().all(|term| spoken.contains(term))
                });
            return Some(match earlier {
                Some(claim) => format!(
                    "Yes. You said, “{}”",
                    claim.text.chars().take(240).collect::<String>()
                ),
                None if audience.len() > 1 => {
                    "I don’t remember you telling us about that together.".into()
                }
                None => "I don’t remember you telling me about that.".into(),
            });
        }
        if origin.accepted.characters.len() < 3 {
            return None;
        }
        if !tokens.first().is_some_and(|word| {
            matches!(
                word.as_str(),
                "what" | "did" | "do" | "can" | "could" | "repeat" | "recall" | "remind"
            )
        }) || !tokens.iter().any(|word| {
            matches!(
                word.as_str(),
                "say" | "said" | "announce" | "announced" | "report" | "reported"
            )
        }) {
            return None;
        }
        let mut names = self.state.actors.iter().filter(|(id, actor)| {
            *id != listener
                && *id != &self.seed.player
                && words(&actor.name).any(|word| tokens.contains(&word))
        });
        let (author, actor) = names.next()?;
        if names.next().is_some() {
            return None;
        }
        let subject = tokens
            .iter()
            .position(|word| matches!(word.as_str(), "about" | "regarding" | "concerning"))
            .map(|i| {
                tokens[i + 1..]
                    .iter()
                    .filter(|word| {
                        !matches!(
                            word.as_str(),
                            "a" | "the" | "an" | "their" | "our" | "your" | "earlier" | "before"
                        )
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        for record in self.records.iter().rev() {
            let Some(receipt) = record.receipt() else {
                continue;
            };
            let Some(event) = receipt.events().last() else {
                continue;
            };
            if event.sequence() > request.expected_revision
                || !audience.is_subset(event.witnesses())
            {
                continue;
            }
            let Effect::Said(claim) = event.outcome() else {
                continue;
            };
            if &claim.speaker != author || claim.audience.len() < 2 || !claim.audience.contains(listener)
                || matches!(claim.text.as_str(), LISTENING_PROMPT | CLARIFICATION_PROMPT)
                || receipt.events().iter().any(|e| matches!(&e.outcome, Effect::CreatorDialogue(effects)
                     if effects.gameplay.iter().any(|g| matches!(g.kind, CreatorGameplayKind::GoalStarted | CreatorGameplayKind::GoalAbandoned)))) { continue; }
            if !subject.is_empty() && !words(&claim.text).any(|word| subject.contains(&&word)) {
                continue;
            }
            return Some(format!(
                "{} said, “{}”",
                actor.name,
                claim.text.chars().take(240).collect::<String>()
            ));
        }
        Some("I didn’t hear them say anything about that.".into())
    }

    fn witnessed_named_reply(
        &self,
        topics: &BTreeSet<String>,
        speaker: &str,
        audience: &BTreeSet<String>,
    ) -> Option<String> {
        if !topics.iter().any(|word| {
            matches!(
                word.as_str(),
                "say" | "said" | "announce" | "report" | "reported"
            )
        }) {
            return None;
        }
        let mut named = self.state.actors.iter().filter(|(id, actor)| {
            id.as_str() != speaker
                && id.as_str() != self.seed.player
                && words(&actor.name).any(|word| topics.contains(&word))
        });
        let (id, author) = named.next()?;
        if named.next().is_some() {
            return None;
        }
        self.state
            .claims
            .iter()
            .rev()
            .find(|claim| {
                claim.speaker == *id
                    && claim.audience.len() > 1
                    && audience
                        .iter()
                        .all(|person| person == id || claim.audience.contains(person))
            })
            .map(|claim| {
                format!(
                    "{} said, “{}”",
                    author.name,
                    claim.text.chars().take(240).collect::<String>()
                )
            })
    }

    fn manual_world_reply(
        &self,
        listener: &str,
        topics: &BTreeSet<String>,
        first_exchange: bool,
    ) -> Result<Option<String>, Error> {
        let observed = self.observed_facts(listener, &self.scope, self.revision())?;
        let world = observed
            .values()
            .filter(|fact| fact.fact.contains("-world-"))
            .filter(|fact| {
                // A character's knowledge alone does not authorize player disclosure.
                self.seed
                    .facts
                    .get(&fact.fact)
                    .is_some_and(|seed_fact| seed_fact.known_by.contains(&self.seed.player))
            });
        let relevant = world.clone().find(|fact| {
            words(&fact.proposition).any(|word| word.len() > 3 && topics.contains(&word))
        });
        let asks_about_place = ["where", "here", "place", "world"]
            .iter()
            .any(|word| topics.contains(*word));
        Ok(relevant
            .or_else(|| {
                (asks_about_place || first_exchange)
                    .then(|| world.into_iter().next())
                    .flatten()
            })
            .map(|fact| fact.proposition.clone()))
    }

    /// Classify an accepted terminal reply for display. Saved receipts keep their
    /// exact original words, and authored notes take priority over built-in prompts.
    pub(crate) fn terminal_continuation_prompt(&self, receipt: &Receipt) -> bool {
        let Some((text, speaker, _)) = receipt.request().intent.addressed_dialogue() else {
            return false;
        };
        let Some(last) = receipt.events().last() else {
            return false;
        };
        let Effect::Said(reply) = last.outcome() else {
            return false;
        };
        if !enabled(&self.seed, receipt.request())
            || speaker != &reply.speaker
            || !reply.audience.contains(&self.seed.player)
            || reply.text != receipt.narration()
        {
            return false;
        }
        let topics = words(text).collect::<BTreeSet<_>>();
        let before = receipt.request().expected_revision;
        let prior = self.manual_prior_claim(&reply.speaker, before);
        if reply.text == recall_prompt(prior) {
            return CreatorRecipe::replay_event_versions(
                receipt.events(),
                &receipt.request().intent,
            )
            .iter()
            .any(|recipe| recall_requested(text, &topics, *recipe));
        }
        if topics.contains("name") || reply.text != ordinary_prompt(text) {
            return false;
        }
        let first_exchange = prior.is_none();
        // Dialogue and its creator effects do not change observed world facts.
        // Use the earlier boundary if later records have changed the world.
        if last.sequence() == self.revision() {
            matches!(
                self.manual_world_reply(&reply.speaker, &topics, first_exchange),
                Ok(None)
            )
        } else {
            matches!(
                self.at_revision(before).and_then(|before| {
                    before.manual_world_reply(&reply.speaker, &topics, first_exchange)
                }),
                Ok(None)
            )
        }
    }

    /// Manual dialogue v1 resolves one present listener's statement from the
    /// listener's observations and accepted speech addressed to that listener.
    /// The statement is an accepted claim, never a new seed fact.
    pub(super) fn manual_reply(
        &self,
        staged: &mut Projection,
        request: &Request,
        sequence: u64,
        recipe: CreatorRecipe,
    ) -> Result<Vec<AcceptedEvent>, Error> {
        let mut events = self.manual_reply_inner(staged, request, sequence, recipe)?;
        if recipe.observed_action() {
            creator_gameplay::testimony::record_demonstration(request, &mut events, recipe);
        }
        Ok(events)
    }

    fn manual_reply_inner(
        &self,
        staged: &mut Projection,
        request: &Request,
        mut sequence: u64,
        recipe: CreatorRecipe,
    ) -> Result<Vec<AcceptedEvent>, Error> {
        let Some((text, speaker, audience)) = request.intent.addressed_dialogue() else {
            return Ok(vec![]);
        };
        if !enabled(&self.seed, request) {
            return Ok(vec![]);
        }
        let player = &self.seed.player;
        let actor = self
            .state
            .actors
            .get(speaker)
            .ok_or(Error::UnknownReference)?;
        if !actor.alive {
            return Err(Error::DeadActor);
        }

        let mut participants = audience.clone();
        participants.insert(player.clone());
        let event = |sequence, outcome| AcceptedEvent {
            version: VERSION,
            scope: self.scope.clone(),
            sequence,
            turn: request.turn.clone(),
            rules: self.seed.profile.clone(),
            seed: self.seed.id.clone(),
            story_time: self.state.story_time,
            witnesses: participants.clone(),
            participants: participants.clone(),
            outcome,
        };
        if recipe.open_episode() && creator_gameplay::open_episode::is_wire(text) {
            let original = creator_gameplay::open_episode::original(request, text)?;
            let rules = self
                .seed
                .initial_world
                .as_ref()
                .and_then(|o| o.creator_rules.as_ref());
            let mut state = staged
                .creator
                .take()
                .unwrap_or_else(|| CreatorState::new(rules));
            let turn = creator_gameplay::open_episode::accept(
                self, &mut state, speaker, audience, text, sequence, recipe,
            )?;
            let reply = turn.reply.clone().ok_or(Error::Rule)?;
            let wait = turn.effects.iter().any(|g| g.title == "Time passed");
            if wait
                && rules.is_some_and(|rules| rules.timed_arrival().is_some())
                && !crate::intent_guard::ends_with_elapsed_interval(original)
                && !crate::intent_guard::chooses_time_passage(original)
            {
                return Err(Error::Rule);
            }
            let (effects, _) = state.apply(rules, original, sequence, Some(&turn), recipe, "")?;
            staged.creator = Some(state);
            // A background visitor can speak without acquiring a cast member's
            // identity or adding a claim that the helper said the visitor's words.
            let guest_reply = effects
                .gameplay
                .iter()
                .filter_map(|g| g.division.as_ref())
                .any(|d| d.step == "choose" && d.speaker != actor.name);
            let mut activity = event(sequence, Effect::CreatorDialogue(effects));
            if let Some(id) = &turn.delivered_to {
                activity.participants.insert(id.clone());
                activity.witnesses.insert(id.clone());
            }
            let mut events = vec![activity];
            if guest_reply {
                return Ok(events);
            }
            sequence = sequence.checked_add(1).ok_or(Error::TooLarge)?;
            if wait {
                let from = staged.story_time;
                let to = from.checked_add(1).ok_or(Error::TooLarge)?;
                staged.story_time = to;
                let mut elapsed = event(sequence, Effect::TimeAdvanced { from, to });
                elapsed.story_time = to;
                events.push(elapsed);
                sequence = sequence.checked_add(1).ok_or(Error::TooLarge)?;
                self.append_timed_arrival(
                    staged,
                    request,
                    &mut sequence,
                    &mut events,
                    super::creator_timed_arrival::ArrivalPhase::BeforeReply,
                )?;
            }
            let mut listeners = participants.clone();
            if let Some(id) = &turn.delivered_to {
                listeners.insert(id.clone());
            }
            listeners.remove(speaker);
            let claim = Claim {
                speaker: speaker.clone(),
                audience: listeners,
                text: reply,
                source: sequence,
            };
            staged.claims.push(claim.clone());
            let mut said = event(sequence, Effect::Said(claim));
            if let Some(id) = &turn.delivered_to {
                said.participants.insert(id.clone());
                said.witnesses.insert(id.clone());
            }
            said.story_time = staged.story_time;
            events.push(said);
            if wait {
                let mut sequence = sequence.checked_add(1).ok_or(Error::TooLarge)?;
                self.append_timed_arrival(
                    staged,
                    request,
                    &mut sequence,
                    &mut events,
                    super::creator_timed_arrival::ArrivalPhase::AfterReply,
                )?;
            }
            return Ok(events);
        }
        let work_account = self
            .literal_trial_report(speaker, text, sequence, recipe)
            .or_else(|| {
                creator_gameplay::work_division::raw_recall(
                    self, speaker, audience, text, sequence, recipe,
                )
            });
        let memory = work_account
            .as_ref()
            .and_then(|t| t.reply.clone())
            .or_else(|| {
                (recipe.ensemble_memory()
                    && !(recipe.portable_handoffs()
                        && staged
                            .creator
                            .as_ref()
                            .is_some_and(|s| s.practical.has_signed_report())
                        && super::creator_gameplay::handoff::asks_report(text)))
                .then(|| self.witnessed_answer_for(request, recipe.player_recall()))
                .flatten()
            });
        if let Some(answer) = memory {
            let rules = self
                .seed
                .initial_world
                .as_ref()
                .and_then(|origin| origin.creator_rules.as_ref());
            let mut state = staged
                .creator
                .take()
                .unwrap_or_else(|| CreatorState::new(rules));
            let read = work_account
                .unwrap_or_else(|| super::creator_gameplay::GameplayTurn::recall(text, recipe));
            let (effects, _) = state.apply(rules, text, sequence, Some(&read), recipe, "")?;
            staged.creator = Some(state);
            let effect = event(sequence, Effect::CreatorDialogue(effects));
            sequence = sequence.checked_add(1).ok_or(Error::Rule)?;
            let mut listeners = participants.clone();
            listeners.remove(speaker);
            let claim = Claim {
                speaker: speaker.clone(),
                text: answer,
                audience: listeners,
                source: sequence,
            };
            staged.claims.push(claim.clone());
            return Ok(vec![effect, event(sequence, Effect::Said(claim))]);
        }
        if audience.len() > 1 {
            let topics = words(text).collect::<BTreeSet<_>>();
            let prior = self
                .state
                .claims
                .iter()
                .rev()
                .find(|claim| claim.speaker == *player && audience.is_subset(&claim.audience));
            let mut events = Vec::new();
            let origin = self.seed.initial_world.as_ref().ok_or(Error::Rule)?;
            let rules = origin.creator_rules.as_ref();
            let mut public_result = None;
            let local_position = self
                .local_position_choice(speaker, audience, text, recipe)
                .is_some();
            let standard_group = local_position
                || recipe.player_commitments() && (rules.is_some() || recipe.ensemble_memory());
            let group_equipment = recipe.group_practical_scope() && recipe.checked_title_tools();
            let status_inquiry = recipe
                .scene_status_readback()
                .then(|| {
                    self.scoped_inquiry(speaker, audience, text, recipe)
                        .filter(|inquiry| {
                            inquiry.validated_title() == super::creator_scene_status::TITLE
                        })
                })
                .flatten();
            let group_status = status_inquiry.is_some();
            // An explicit request for a witness account can reach a group
            // even in a story with no equipment or authored assignments.
            let group_account = recipe.group_testimony()
                && text
                    .strip_prefix("Share a firsthand account with ")
                    .and_then(|tail| tail.split_once(": "))
                    .is_some_and(|(id, _)| id != speaker && audience.contains(id));
            // Only the addressed speaker decides. A listener witnesses the
            // decision but acquires neither the role nor any private context.
            let invite = recipe.group_invitation()
                && text.starts_with("I invite you to help with ")
                && (text.ends_with(" [come along]") || text.ends_with(" [stay here]"));
            if standard_group || group_equipment || group_status || group_account || invite
                || recipe.spoken_confidences()
            {
                let mut candidate = staged
                    .creator
                    .clone()
                    .unwrap_or_else(|| CreatorState::new(rules));
                let turn = if let Some(inquiry) = status_inquiry {
                    inquiry.record(text, &inquiry.lines[0], sequence, recipe)
                } else {
                    self.creator_gameplay(
                        &mut candidate,
                        speaker,
                        audience,
                        text,
                        sequence,
                        recipe,
                    )?
                };
                let announced_goal = recipe.ensemble_memory()
                    && turn.effects.iter().any(|effect| {
                        matches!(
                            effect.kind,
                            CreatorGameplayKind::GoalStarted | CreatorGameplayKind::GoalAbandoned
                        )
                    });
                let relationship = turn.effects.iter().any(|effect| {
                    recipe.trust_history() && effect.trust.is_some()
                        || recipe.spoken_confidences()
                            && (effect.trust.is_some() || effect.title == "Private conversation needed")
                });
                let shared_position = local_position
                    && turn.effects.iter().any(|effect| {
                        matches!(
                            effect.title.as_str(),
                            super::creator_scene_position::MOVED
                                | super::creator_scene_position::CURRENT
                                | super::creator_scene_position::UNKNOWN
                                | super::creator_scene_position::VIEW
                                | super::creator_scene_position::POSTURE
                                | super::creator_scene_position::POSTURE_CHECK
                                | super::creator_scene_position::POSTURE_RECALL
                                | super::creator_scene_position::view_checks::OFFER
                                | super::creator_scene_position::view_checks::RELOCATE
                                | super::creator_scene_position::view_checks::ALTERNATIVE
                                | super::creator_scene_position::view_checks::ALTERNATIVE_PAUSED
                                | super::creator_scene_position::view_checks::ATTEMPT
                                | super::creator_scene_position::view_checks::PAUSED
                                | super::creator_scene_position::view_checks::WAIT_FOR_EVENT
                                | super::creator_scene_position::view_checks::DROP_EVENT
                                | super::creator_scene_position::view_checks::WAIT_FOR_WITNESS
                                | super::creator_scene_position::view_checks::WITNESS_READINESS
                                | super::creator_scene_position::view_checks::ACCOUNT
                        )
                    });
                let shared_account = group_account && turn.social_reply;
                let shared_invite = invite
                    && turn.social_reply
                    && turn.effects.iter().any(|e| {
                        e.title == "Invitation answered"
                            && matches!(
                                e.kind,
                                CreatorGameplayKind::Agreed | CreatorGameplayKind::Declined
                            )
                    });
                // The named recipient is still the sole custodian. Additional
                // listeners witness the same validated transfer as the player.
                let shared_transfer = recipe.witnessed_custody()
                    && turn.effects.iter().any(|effect| {
                        effect.kind == CreatorGameplayKind::Entrusted
                            || effect.title == "Known custody"
                    });
                let shared_method = shared_transfer
                    || shared_account
                    || shared_invite
                    || shared_position
                    || group_status
                    || recipe.player_methods()
                        && (turn.social_reply
                            || turn.field_comparison
                            || turn.effects.iter().any(|effect| effect.accord.is_some()));
                if shared_method
                    || turn.checked_change.is_some()
                    || announced_goal
                    || relationship
                    || turn.practical
                {
                    let public_work = shared_method
                        || turn.practical
                        || relationship
                        || announced_goal
                        || turn.follow_through.is_some()
                        || turn.effects.iter().any(|effect| {
                            matches!(
                                effect.kind,
                                CreatorGameplayKind::Performed | CreatorGameplayKind::Setback
                            )
                        });
                    if public_work
                        && (standard_group
                            || relationship && recipe.spoken_confidences()
                            || group_status
                            || turn.practical
                            || shared_account
                            || shared_invite
                            || shared_transfer)
                    {
                        let opening = self
                            .creator_opening(origin)
                            .map_or("", |opening| opening.id.as_str());
                        let (effects, _) =
                            candidate.apply(rules, text, sequence, Some(&turn), recipe, opening)?;
                        public_result = if shared_method {
                            turn.reply.clone()
                        } else if announced_goal {
                            Some(candidate.goal.as_ref().map_or_else(
                                || "We can leave that goal here.".into(),
                                |goal| {
                                    format!(
                                        "Our next goal is to {}.",
                                        goal.title.trim_end_matches(['.', '!'])
                                    )
                                },
                            ))
                        } else {
                            turn.follow_through.or(turn.reply)
                        };
                        staged.creator = Some(candidate);
                        events.push(event(sequence, Effect::CreatorDialogue(effects)));
                        sequence = sequence.checked_add(1).ok_or(Error::Rule)?;
                    }
                }
            }
            // An addressed group can witness the physical clause even when the
            // model supplied no usable wording. Keep the same audience and
            // preserve the speech claim and any separately validated work.
            if recipe.witnessed_motion() && events.is_empty() {
                if let Some(action) = Self::recorded_player_motion(text, recipe) {
                    let state = staged
                        .creator
                        .get_or_insert_with(|| CreatorState::new(rules));
                    let turn = creator_gameplay::GameplayTurn::recall(text, recipe);
                    let (effects, _) =
                        state.apply(rules, text, sequence, Some(&turn), recipe, "")?;
                    events.push(event(sequence, Effect::CreatorDialogue(effects)));
                    sequence = sequence.checked_add(1).ok_or(Error::TooLarge)?;
                    public_result = Some(format!(
                        "I saw that {action}. What would you like me to do?"
                    ));
                }
            }
            let normalized = words(text).collect::<Vec<_>>();
            let promise = normalized.starts_with(&["i".into(), "promise".into(), "to".into()]);
            let reply = if let Some(result) = public_result {
                result
            } else if promise {
                "Speak with me privately to settle the terms of a promise.".into()
            } else if let Some(witnessed) = self.witnessed_named_reply(&topics, speaker, audience) {
                witnessed
            } else if recall_requested(text, &topics, recipe) {
                prior.map_or_else(
                    || "This is our first conversation together.".into(),
                    |claim| recall_prompt(Some(claim)),
                )
            } else {
                self.seed
                    .facts
                    .values()
                    .find(|fact| {
                        participants.is_subset(&fact.known_by)
                            && words(&fact.proposition).any(|w| w.len() > 3 && topics.contains(&w))
                    })
                    .map_or_else(
                        || ordinary_prompt(text).into(),
                        |fact| fact.proposition.clone(),
                    )
            };
            let mut listeners = participants.clone();
            listeners.remove(speaker);
            let claim = Claim {
                speaker: speaker.clone(),
                text: reply,
                audience: listeners,
                source: sequence,
            };
            staged.claims.push(claim.clone());
            events.push(event(sequence, Effect::Said(claim)));
            return Ok(events);
        }
        let mut events = vec![];
        let mut notes = vec![];
        let origin = self.seed.initial_world.as_ref().ok_or(Error::Rule)?;
        let rules = origin.creator_rules.as_ref();
        let opening_id = self
            .creator_opening(origin)
            .map_or("", |opening| opening.id.as_str());
        let mut state = staged
            .creator
            .take()
            .unwrap_or_else(|| CreatorState::new(rules));
        let mut gameplay = (recipe != CreatorRecipe::Legacy)
            .then(|| self.creator_gameplay(&mut state, speaker, audience, text, sequence, recipe))
            .transpose()?;
        let topics = words(text).collect::<BTreeSet<_>>();
        let wants_recall = recall_requested(text, &topics, recipe);
        if let Some(turn) = &mut gameplay {
            let matches_note = rules.is_some_and(|rules| {
                rules
                    .keyword_book
                    .iter()
                    .filter(|note| note.applies_to(opening_id))
                    .any(|note| {
                        let input = words(text).collect::<Vec<_>>();
                        note.phrases.iter().any(|phrase| {
                            let pattern = words(phrase).collect::<Vec<_>>();
                            !pattern.is_empty()
                                && input.windows(pattern.len()).any(|window| window == pattern)
                        })
                    })
            });
            if (origin.creator_kind.is_some()
                || matches!(recipe, CreatorRecipe::GroundedV5 | CreatorRecipe::GuidedV5))
                && turn.reply.is_none()
                && turn.ending_text.is_none()
                && !matches_note
                && !wants_recall
                && !topics.contains("name")
            {
                turn.reply = self.creator_inquiry(speaker, text, recipe)?;
            }
        }
        if rules.is_some()
            || state.turns != 0
            || gameplay
                .as_ref()
                .is_some_and(|turn| turn.reply.is_some() || !turn.effects.is_empty())
        {
            let (effects, lines) =
                state.apply(rules, text, sequence, gameplay.as_ref(), recipe, opening_id)?;
            events.push(event(sequence, Effect::CreatorDialogue(effects)));
            sequence = sequence.checked_add(1).ok_or(Error::Rule)?;
            notes = lines;
            staged.creator = Some(state);
        }

        let prior = self.manual_prior_claim(speaker, self.revision());
        let world_reply = self.manual_world_reply(speaker, &topics, prior.is_none())?;
        let follow_through = gameplay
            .as_mut()
            .and_then(|turn| turn.follow_through.take());
        let mut answer =
            if let Some(witnessed) = self.witnessed_named_reply(&topics, speaker, audience) {
                witnessed
            } else if let Some(answer) = gameplay.and_then(|turn| turn.reply) {
                answer
            } else if !notes.is_empty() {
                notes.join(" ")
            } else if wants_recall {
                recall_prompt(prior)
            } else if let Some(fact) = world_reply {
                fact
            } else if topics.contains("name") {
                format!("I’m {}. What brought you here?", actor.name)
            } else {
                ordinary_prompt(text).into()
            };

        if let Some(follow_through) = follow_through {
            let checking_in = topics
                .iter()
                .any(|word| matches!(word.as_str(), "news" | "update" | "updates"))
                || (topics.contains("how") && topics.contains("going"));
            if checking_in || answer == ordinary_prompt(text) || answer == follow_through {
                answer = follow_through;
            } else {
                answer.push(' ');
                answer.push_str(&follow_through);
            }
        }

        let claim = Claim {
            speaker: speaker.clone(),
            text: answer,
            audience: BTreeSet::from([player.clone()]),
            source: sequence,
        };
        staged.claims.push(claim.clone());
        events.push(event(sequence, Effect::Said(claim)));
        Ok(events)
    }
}
