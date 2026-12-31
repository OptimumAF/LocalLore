//! The player's account of a conversation, a performance and the player's
//! judgment are three different receipts. Project them for this audience
//! each time, including after a save is reopened or a branch is forked.
use super::account_language::{parse, performance, Intent, Report};
use super::*;
use std::collections::BTreeMap;

#[path = "creator_object_accounts.rs"]
mod objects;

const REPORT: &str = "Account reported";
const CONTRAST: &str = "Accounts differ";
const DECISION: &str = "Player judgment";
const MEMORY: &str = "Judgment recalled";

#[derive(Clone, Debug)]
struct Account<R = Report> {
    report: R,
    // A new player statement has no event ID yet. Two reports in the same
    // utterance will both cite that single statement on subsequent turns.
    source: Option<u64>,
    direct: bool,
    // An intermediary is distinct from the teller of the original account.
    via: Option<String>,
}

fn oppose(one: &str, other: &str) -> bool {
    matches!(
        (one, other),
        ("left", "right")
            | ("right", "left")
            | ("clockwise", "counterclockwise")
            | ("counterclockwise", "clockwise")
            | ("toward me", "toward you")
            | ("toward you", "toward me")
    )
}

#[derive(Debug, PartialEq, Eq)]
enum Judgment {
    Back(String),
    // Identifies the matching account without attributing trust in its teller.
    ByContent(String),
    Lean(String),
    Wait,
    Neither,
}

impl Judgment {
    // Use only after the parser has identified an unambiguous preference.
    // Qualifiers stay attached to that preference when replaying a save.
    fn preference(who: String, words: &str) -> Self {
        let words = normalized(words)
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        if [
            "leaning ",
            "inclined to ",
            " for now",
            "sounds more ",
            "more believable",
            "makes more sense",
        ]
        .iter()
        .any(|phrase| words.contains(phrase))
        {
            Self::Lean(who)
        } else {
            Self::Back(who)
        }
    }

    fn chosen(&self) -> Option<&str> {
        match self {
            Self::Back(name) | Self::Lean(name) | Self::ByContent(name) => Some(name),
            Self::Wait | Self::Neither => None,
        }
    }
}

trait Version {
    fn topic(&self) -> (String, String);
    fn teller(&self) -> &str;
    fn conflicts(&self, other: &Self) -> bool;
    fn agrees(&self, other: &Self) -> bool;
}

impl Version for Report {
    fn topic(&self) -> (String, String) {
        (self.actor.clone(), self.object.clone())
    }
    fn teller(&self) -> &str {
        &self.teller
    }
    fn conflicts(&self, other: &Self) -> bool {
        oppose(&self.direction, &other.direction)
    }
    fn agrees(&self, other: &Self) -> bool {
        self.direction == other.direction
    }
}

struct History<R = Report> {
    // One current version per teller and topic. A new statement supersedes
    // the previous attribution. A rumor cannot replace a witnessed act.
    topics: BTreeMap<(String, String), Vec<Account<R>>>,
    focus: Option<(String, String)>,
    // A judgment belongs to these exact receipts. A change of direction,
    // a correction or a new performance requires a fresh judgment.
    choices: BTreeMap<Vec<u64>, (u64, Judgment)>,
    continuing: bool,
}

impl<R> Default for History<R> {
    fn default() -> Self {
        Self {
            topics: BTreeMap::new(),
            focus: None,
            choices: BTreeMap::new(),
            continuing: false,
        }
    }
}

impl<R: Version> History<R> {
    fn add(&mut self, report: R, source: Option<u64>, direct: bool) {
        let key = report.topic();
        let topic = self.topics.entry(key.clone()).or_default();
        if !direct {
            self.focus = Some(key);
            if topic
                .iter()
                .any(|a| a.direct && a.report.teller() == report.teller())
            {
                return;
            }
        }
        topic.retain(|a| a.report.teller() != report.teller());
        topic.push(Account {
            report,
            source,
            direct,
            via: None,
        });
    }

    fn pair(&self) -> Option<Pair<'_, R>> {
        let (latest, prior) = self.topics.get(self.focus.as_ref()?)?.split_last()?;
        let rival = prior
            .iter()
            .rev()
            .find(|earlier| earlier.report.conflicts(&latest.report))?;
        Some(Pair([rival, latest]))
    }

    fn agreement(&self) -> Option<Pair<'_, R>> {
        let (latest, prior) = self.topics.get(self.focus.as_ref()?)?.split_last()?;
        let other = prior.last()?;
        prior
            .iter()
            .all(|entry| entry.report.agrees(&latest.report))
            .then_some(Pair([other, latest]))
    }

    fn remember(&mut self, source: u64, choice: Judgment, citations: &[u64]) {
        let Some(pair) = self.pair() else { return };
        // The primary gameplay entry is written last. Rebuild the link order
        // from the pair rather than assuming that it is the order on disk.
        let ids = pair.sources();
        if ids.len() == citations.len()
            && ids.iter().all(|id| citations.contains(id))
            && choice.chosen().is_none_or(|name| pair.by(name).is_some())
        {
            self.choices.insert(ids, (source, choice));
        }
    }
}

struct Pair<'a, R = Report>([&'a Account<R>; 2]);

impl<R: Version> Pair<'_, R> {
    fn sources(&self) -> Vec<u64> {
        let mut ids = self
            .0
            .iter()
            .filter_map(|entry| entry.source)
            .collect::<Vec<_>>();
        ids.dedup();
        ids
    }

    // Two private corrections can name the same original storyteller.
    // A preference then needs to distinguish the later messenger.
    fn attributed_to<'b>(&self, entry: &'b Account<R>) -> &'b str {
        let teller = entry.report.teller();
        if self.0[0].report.teller() == self.0[1].report.teller() {
            // When the original teller is also the messenger, only the
            // relayed correction came from them. The other amendment was
            // heard from the player. Keep witnessed acts distinct.
            if entry.via.is_none()
                && !entry.direct
                && self.0.iter().any(|a| a.via.as_deref() == Some(teller))
            {
                "you"
            } else {
                entry.via.as_deref().unwrap_or(teller)
            }
        } else {
            teller
        }
    }

    fn by(&self, person: &str) -> Option<&Account<R>> {
        let mut matches = self
            .0
            .iter()
            .copied()
            .filter(|entry| self.attributed_to(entry) == person);
        let first = matches.next()?;
        matches.next().is_none().then_some(first)
    }
}

impl Pair<'_> {
    fn contrast(&self, listener: &str) -> String {
        let [a, b] = self.0;
        let actor = &a.report.actor;
        let item = &a.report.object;
        if let Some(seen) = self.0.iter().find(|a| a.direct) {
            let other = if a.direct { b } else { a };
            let observed = if actor == listener {
                format!("I turned the {item} {}.", seen.direction())
            } else {
                format!("I saw {actor} turn the {item} {}.", seen.direction())
            };
            let account = if other.report.teller == listener {
                format!("You’ve got me saying it went {}.", other.direction())
            } else {
                format!(
                    "You told me {} said it went {}.",
                    other.report.teller,
                    other.direction()
                )
            };
            return format!("{observed} {account}");
        }
        if a.report.teller == *actor && actor != listener && b.report.teller != listener {
            return format!(
                "You told me {actor} says the {item} went {}. In {}’s telling, it went {}.",
                a.direction(),
                b.report.teller,
                b.direction()
            );
        }
        let version = |r: &Account| {
            if r.report.teller == listener {
                "my version".to_string()
            } else {
                format!("{}’s version", r.report.teller)
            }
        };
        format!(
            "You told me {actor} turned the {item} {} in {}, but {} in {}.",
            a.direction(),
            version(a),
            b.direction(),
            version(b)
        )
    }
}

impl Account {
    fn direction(&self) -> &str {
        // A report is written by the player, while the reply addresses them.
        match self.report.direction.as_str() {
            "toward me" => "toward you",
            "toward you" => "toward me",
            d => d,
        }
    }
}

fn response(
    title: &'static str,
    sources: Vec<u64>,
    lines: [String; 2],
) -> Option<AccountComparison> {
    if lines.iter().any(|line| line.len() > 320) {
        return None;
    }
    Some(AccountComparison {
        title,
        sources,
        lines,
    })
}

fn answer(
    mut history: History,
    intent: Intent,
    listener: &str,
    draft: &str,
    known_report: bool,
) -> Option<AccountComparison> {
    if let Intent::Reports(reports) = &intent {
        let first = reports.first()?;
        if !reports
            .iter()
            .all(|r| r.actor == first.actor && r.object == first.object)
        {
            return None;
        }
        let corrected = history.pair().is_some_and(|p| {
            p.by(&first.teller).is_some_and(|old| {
                !old.direct
                    && old.report.actor == first.actor
                    && old.report.object == first.object
                    && oppose(&old.report.direction, &first.direction)
            })
        });
        for report in reports {
            history.add(report.clone(), None, false);
        }
        if history.pair().is_none() {
            // Existing work-account saves use this path for a single report
            // attributed to the helper, including follow-ups about its source.
            if known_report || reports.len() != 1 {
                return None;
            }
            if corrected && first.teller != listener {
                let who = &first.teller;
                let item = &first.object;
                return response(
                    REPORT,
                    vec![],
                    [
                        format!("That changes what you told me about {who}. Both accounts match on the {item} now."),
                        format!("So {who}’s account matches the other one now. What changed?"),
                    ],
                );
            }
            let account = if first.teller == listener {
                "my account".into()
            } else {
                format!("{}’s account", first.teller)
            };
            return response(
                REPORT,
                vec![],
                [
                    format!(
                        "That’s how you remember {account} of the {}. What were the exact words?",
                        first.object
                    ),
                    format!("So that’s {account} as you heard it. What else do you remember?"),
                ],
            );
        }
    }
    let text = normalized(draft);
    let explicit = text.split_whitespace().any(|word| {
        matches!(
            word.trim_matches(|c: char| !c.is_alphabetic()),
            "believe"
                | "trust"
                | "side"
                | "versions"
                | "accounts"
                | "story"
                | "stories"
                | "disagree"
        )
    });
    if !history.continuing
        && !matches!(intent, Intent::Reports(_))
        && (!explicit
            || matches!(
                intent,
                Intent::Decide(_) | Intent::Prefer(_, _) | Intent::RejectBoth
            ))
    {
        return None;
    }
    let Some(pair) = history.pair() else {
        if matches!(intent, Intent::Recall | Intent::Compare) && explicit {
            if let Some(matching) = history.agreement() {
                let item = &matching.0[0].report.object;
                let way = matching.0[0].direction();
                return response(
                    if intent == Intent::Recall { MEMORY } else { REPORT },
                    matching.sources(),
                    [
                        format!("The accounts agree now. Both have the {item} going {way}."),
                        format!("There’s no longer a difference on that point. Both versions say the {item} went {way}."),
                    ],
                );
            }
            return response(
                if intent == Intent::Recall {
                    MEMORY
                } else {
                    CONTRAST
                },
                vec![],
                [
                    "Which two accounts do you mean? Tell me what you heard from each of them."
                        .into(),
                    "I need both versions before I can answer that here.".into(),
                ],
            );
        }
        return None;
    };
    if let Intent::Prefer(ref favored, ref rival) = intent {
        if favored == rival || pair.by(rival).is_none() {
            return None;
        }
    }
    let mut sources = pair.sources();
    let prior = history.choices.get(&sources);
    let current = prior
        .and_then(|(_, chosen)| chosen.chosen())
        .and_then(|name| pair.by(name));
    let object = &pair.0[0].report.object;
    let summary = pair.contrast(listener);
    match intent {
        Intent::Reports(_) | Intent::Compare => {
            if let Some((id, choice)) = prior {
                sources.push(*id);
                let after = match choice {
                    Judgment::Wait => "You left it open.".into(),
                    Judgment::Neither => "You didn’t believe either version.".into(),
                    Judgment::Lean(who) => format!("You were leaning toward {who}."),
                    Judgment::Back(who) => format!("You took {who}’s side."),
                    Judgment::ByContent(_) => return None,
                };
                return response(
                    CONTRAST,
                    sources,
                    [
                        format!("{summary} {after} What do you think now?"),
                        format!("{summary} {after} Has anything changed your mind?"),
                    ],
                );
            }
            if intent != Intent::Compare && draft.trim_end().ends_with('?') {
                return response(
                    CONTRAST,
                    sources,
                    [
                        format!("{summary} Can you tell where they were standing?"),
                        format!("{summary} You can hear them out before you decide."),
                    ],
                );
            }
            if intent == Intent::Compare {
                let [a, b] = pair.0;
                let lines = if a.direct || b.direct {
                    [
                        format!("{summary} You can ask where each of us was standing."),
                        format!("{summary} I can tell you what I saw. It’s your call."),
                    ]
                } else {
                    let version = |account: &Account| {
                        let name = &account.report.teller;
                        let whose = if name == listener {
                            "my".into()
                        } else {
                            format!("{name}’s")
                        };
                        format!("{} in {whose} account", account.direction())
                    };
                    let contrast = format!(
                        "From what you told me, the {object} went {} and {}.",
                        version(a),
                        version(b)
                    );
                    [
                        format!("{contrast} I’d ask where each of them was standing."),
                        format!("{contrast} Did either of them say what they could see?"),
                    ]
                };
                return response(CONTRAST, sources, lines);
            }
            response(
                CONTRAST,
                sources,
                [
                    format!("{summary} Whose version do you trust?"),
                    format!("{summary} We can wait until you’re sure."),
                ],
            )
        }
        Intent::Recall => {
            let lines = match prior {
                Some((id, choice)) => {
                    sources.push(*id);
                    if *choice == Judgment::Neither {
                        [
                            format!("You didn’t believe either version of how the {object} turned."),
                            format!("You said neither account of the {object} convinced you."),
                        ]
                    } else if let Judgment::Lean(who) = choice {
                        let way = current?.direction();
                        [
                            format!("You were leaning toward {who}’s version, where the {object} went {way}."),
                            format!("You said you were leaning toward {who}. That’s the account where the {object} went {way}."),
                        ]
                    } else if let Some(entry) = current {
                        let who = &entry.report.teller;
                        let way = entry.direction();
                        [
                            format!("You backed {who} on the {object}. That was the version where it went {way}."),
                            format!("You went with {who}’s account of the {object} turning {way}."),
                        ]
                    } else {
                        [
                            format!("You left the question about the {object} open."),
                            format!("You wanted to wait before taking a side about the {object}."),
                        ]
                    }
                }
                None => [
                    format!("I’ve heard both versions about the {object}. I haven’t heard you choose."),
                    format!("As far as I know, you’re still weighing the two accounts about the {object}."),
                ],
            };
            response(MEMORY, sources, lines)
        }
        Intent::RejectBoth => response(
            DECISION,
            sources,
            [
                "You don’t believe either account. How do you think it happened?".into(),
                format!(
                    "Neither version convinces you. What do you think happened to the {object}?"
                ),
            ],
        ),
        Intent::Decide(None) => response(
            DECISION,
            sources,
            [
                "Let’s leave it open. What would help you decide?".into(),
                format!("We can come back to the {object}. What would you want to check first?"),
            ],
        ),
        Intent::Decide(Some(who)) | Intent::Prefer(who, _) => {
            let side = pair.by(&who)?;
            let direction = side.direction();
            let lines = if matches!(Judgment::preference(who.clone(), draft), Judgment::Lean(_)) {
                [
                    format!("You’re leaning toward {who}’s version. What gives it the edge?"),
                    format!(
                        "So far, {who} sounds more convincing to you. What might change your mind?"
                    ),
                ]
            } else if let Some(previous) = current.filter(|a| a.report.teller != who) {
                let former = &previous.report.teller;
                [
                    format!("You’ve changed your mind about the {object}, from {former} to {who}. What tipped it?"),
                    format!("You’ve gone from {former} to {who}. So you think the {object} went {direction}."),
                ]
            } else if text.contains(" because ") {
                [
                    format!("That’s why you trust {who}. You think the {object} went {direction}."),
                    format!("I see why you’re taking {who}’s side on the {object}."),
                ]
            } else if listener == who {
                [
                    format!("You’re taking my side on the {object}. What convinced you?"),
                    format!("You’ve picked my version of how the {object} turned. What made the difference?"),
                ]
            } else {
                [
                    format!("You believe {who} about the {object} turning {direction}. What convinced you?"),
                    format!("You’re going with {who}’s account of the {object}. What tipped the balance?"),
                ]
            };
            response(DECISION, sources, lines)
        }
    }
}

/// Rebuild knowledge from the accepted branch. Filter the whole exchange
/// before parsing its words, so a new listener cannot infer an earlier claim
/// or veto a version that was shared with the current group.
pub(super) fn resolve(
    engine: &Engine,
    speaker: &str,
    audience: &BTreeSet<String>,
    draft: &str,
    submitted: Option<&str>,
) -> Option<AccountComparison> {
    if !audience.contains(speaker) || draft.trim().is_empty() {
        return None;
    }
    let listener = &engine.state.actors.get(speaker)?.name;
    let names = engine
        .state
        .actors
        .iter()
        .filter(|(id, _)| *id != &engine.seed.player)
        .map(|(_, actor)| actor.name.as_str())
        .collect::<Vec<_>>();
    let intent = parse(draft, listener, &names);
    if !matches!(intent, Some(Intent::Reports(_))) {
        if let Some(answer) = objects::resolve(
            engine,
            speaker,
            audience,
            draft,
            listener,
            &names,
            intent.as_ref(),
            submitted,
        ) {
            return Some(answer);
        }
    }
    let intent = intent?;
    // “Toward you” changes referent when the addressee changes. Do not
    // carry it between conversations as an absolute direction.
    let shared_direction = |recipient: &str, report: &Report| {
        report.direction != "toward you" || recipient == speaker && audience.len() == 1
    };
    if matches!(&intent, Intent::Reports(reports) if !reports.iter().all(|r| shared_direction(speaker, r)))
    {
        return None;
    }
    let mut history = History::default();
    for turn in engine.receipts() {
        history.continuing = false;
        let Some((id, words, respondent, change)) =
            engine.shared_duty_exchange(turn, audience).filter(|_| {
                turn.events()
                    .iter()
                    .all(|e| audience.is_subset(e.witnesses()))
            })
        else {
            continue;
        };
        let Some(record) = change.gameplay.last() else {
            continue;
        };
        let Some(addressee) = engine.state.actors.get(respondent) else {
            continue;
        };
        let scoped = matches!(record.title.as_str(), REPORT | CONTRAST | DECISION | MEMORY);
        history.continuing = scoped && speaker == respondent;
        if scoped
            || matches!(
                record.title.as_str(),
                "Player report" | "Work account" | "Player claim"
            )
        {
            match parse(words, &addressee.name, &names) {
                Some(Intent::Reports(versions)) => {
                    for version in versions
                        .into_iter()
                        .filter(|r| shared_direction(respondent, r))
                    {
                        history.add(version, Some(id), false);
                    }
                }
                Some(intent) if record.title == DECISION => {
                    let choice = match intent {
                        Intent::Decide(Some(who)) | Intent::Prefer(who, _) => {
                            Judgment::preference(who, words)
                        }
                        Intent::Decide(None) => Judgment::Wait,
                        Intent::RejectBoth => Judgment::Neither,
                        _ => continue,
                    };
                    let links = change
                        .gameplay
                        .iter()
                        .filter_map(|g| g.agreement)
                        .collect::<Vec<_>>();
                    history.remember(id, choice, &links);
                }
                _ => {}
            }
        }
        for step in &change.gameplay {
            if let Some(role) = step.division.as_ref().filter(|r| {
                r.step == "perform"
                    && r.speaker == r.helper
                    && r.helper == addressee.name
                    && !r.answer.is_empty()
                    && r.source == step.source
            }) {
                let task = Engine::work_action_for_helper(&role.helper_task, &role.helper);
                if let Some(direct) =
                    performance(task, &role.helper).filter(|r| shared_direction(respondent, r))
                {
                    history.add(direct, Some(role.source), true);
                }
            }
        }
    }
    let known_report = matches!(&intent, Intent::Reports(reports) if reports.len() == 1)
        && draft.trim().chars().count() <= 160
        && engine
            .duty_topic(draft.trim().trim_end_matches(['.', '!']), listener)
            .is_some_and(|topic| topic.kind == DutyQuestion::Source);
    answer(history, intent, listener, draft, known_report)
}

#[cfg(test)]
mod account_history_tests {
    use super::*;

    const ACTOR: &str = "Mira Lake";
    const SECOND: &str = "Kai Reed";
    const LISTENER: &str = "Jo March";

    fn entry(teller: &str, direction: &str) -> Report {
        Report {
            teller: teller.into(),
            actor: ACTOR.into(),
            object: "drawing".into(),
            direction: direction.into(),
        }
    }

    fn accounts() -> History {
        let mut history = History::default();
        history.add(entry(ACTOR, "left"), Some(1), false);
        history.add(entry(SECOND, "right"), Some(4), false);
        history.continuing = true;
        history
    }

    #[test]
    fn a_messenger_repeating_their_own_story_is_distinct_from_the_players_edit() {
        let edit = Account {
            report: entry(ACTOR, "left"),
            source: Some(4),
            direct: false,
            via: None,
        };
        let forwarded = Account {
            report: entry(ACTOR, "right"),
            source: Some(10),
            direct: false,
            via: Some(ACTOR.into()),
        };
        for pair in [Pair([&edit, &forwarded]), Pair([&forwarded, &edit])] {
            assert_eq!(pair.by(ACTOR).unwrap().source, Some(10));
            assert_eq!(pair.by("you").unwrap().source, Some(4));
            assert!(pair.by(SECOND).is_none());
        }
        let separate = Account {
            via: Some(SECOND.into()),
            ..forwarded.clone()
        };
        let pair = Pair([&edit, &separate]);
        assert_eq!(pair.by(ACTOR).unwrap().source, Some(4));
        assert_eq!(pair.by(SECOND).unwrap().source, Some(10));
        let witnessed = Account {
            direct: true,
            ..edit
        };
        let pair = Pair([&witnessed, &forwarded]);
        assert!(pair.by(ACTOR).is_none() && pair.by("you").is_none());
    }

    #[test]
    fn account_history_requires_independent_opposing_accounts_on_a_single_topic() {
        let mut history = History::default();
        history.add(entry(ACTOR, "left"), Some(1), false);
        history.add(entry(ACTOR, "right"), Some(4), false);
        assert!(history.pair().is_none());
        history.add(entry(SECOND, "right"), Some(7), false);
        assert!(history.pair().is_none());
        history.add(entry(SECOND, "clockwise"), Some(10), false);
        assert!(history.pair().is_none());
        let mut other = entry(SECOND, "left");
        other.object = "compass".into();
        history.add(other, Some(13), false);
        assert!(history.pair().is_none());
        let mut other = entry(SECOND, "left");
        other.actor = LISTENER.into();
        history.add(other, Some(16), false);
        assert!(history.pair().is_none());
    }

    #[test]
    fn account_history_links_two_stories_in_one_message_to_the_same_claim() {
        let mut history = History::default();
        history.add(entry(ACTOR, "left"), Some(1), false);
        history.add(entry(SECOND, "right"), Some(1), false);
        assert_eq!(history.pair().unwrap().sources(), [1]);
        history.remember(4, Judgment::Back(SECOND.into()), &[1]);
        let result = answer(
            history,
            Intent::Recall,
            LISTENER,
            "Who did I believe?",
            false,
        )
        .unwrap();
        assert_eq!(result.sources, [1, 4]);
        assert!(result
            .lines
            .iter()
            .all(|line| line.contains(SECOND) && line.contains("right")));
    }

    #[test]
    fn account_history_reconstructs_reversed_links_and_forgets_superseded_choices() {
        let mut history = accounts();
        history.remember(7, Judgment::Back(ACTOR.into()), &[4, 1]);
        history.remember(10, Judgment::Back(SECOND.into()), &[4, 99]);
        history.remember(13, Judgment::Back(LISTENER.into()), &[1, 4]);
        history.remember(16, Judgment::Wait, &[4, 4]);
        assert_eq!(
            history.choices[&vec![1, 4]],
            (7, Judgment::Back(ACTOR.into()))
        );
        history.add(entry(SECOND, "left"), Some(19), false);
        assert!(history.pair().is_none());
        assert_eq!(history.agreement().unwrap().sources(), [1, 19]);
        history.add(entry(SECOND, "right"), Some(22), false);
        let result = answer(
            history,
            Intent::Recall,
            LISTENER,
            "Who did I believe?",
            false,
        )
        .unwrap();
        assert_eq!(result.sources, [1, 22]);
        assert!(result
            .lines
            .iter()
            .all(|line| !line.contains(ACTOR) && !line.contains(SECOND)));
    }

    #[test]
    fn account_history_correction_is_acknowledged_without_endorsing_it() {
        let result = answer(
            accounts(),
            Intent::Reports(vec![entry(SECOND, "left")]),
            LISTENER,
            "Kai says Mira turned the drawing left.",
            false,
        )
        .unwrap();
        assert_eq!(result.title, REPORT);
        assert!(result.sources.is_empty());
        assert!(result
            .lines
            .iter()
            .all(|line| line.contains("match") && !line.contains("I saw")));
    }

    #[test]
    fn account_history_rejecting_both_is_distinct_from_waiting() {
        let mut history = accounts();
        history.remember(7, Judgment::Wait, &[4, 1]);
        history.remember(10, Judgment::Neither, &[4, 1]);
        let result = answer(
            history,
            Intent::Recall,
            LISTENER,
            "Who did I believe?",
            false,
        )
        .unwrap();
        assert_eq!(result.sources, [1, 4, 10]);
        for line in result.lines {
            assert!(line.contains("neither") || line.contains("didn’t believe either"));
        }
    }

    #[test]
    fn account_history_keeps_a_tentative_preference_tentative() {
        let mut history = accounts();
        let draft = "I’m leaning toward Kai.";
        history.remember(7, Judgment::preference(SECOND.into(), draft), &[4, 1]);
        let result = answer(
            history,
            Intent::Recall,
            LISTENER,
            "Whose side did I take?",
            false,
        )
        .unwrap();
        assert!(result
            .lines
            .iter()
            .all(|line| line.contains("leaning toward Kai") && line.contains("right")));
        assert_eq!(
            Judgment::preference(SECOND.into(), "I trust Kai."),
            Judgment::Back(SECOND.into())
        );
    }

    #[test]
    fn account_history_revision_and_deferral_survive_comparison() {
        let mut history = accounts();
        history.remember(7, Judgment::Back(ACTOR.into()), &[1, 4]);
        let result = answer(
            history,
            Intent::Decide(Some(SECOND.into())),
            LISTENER,
            "I trust Kai instead.",
            false,
        )
        .unwrap();
        assert_eq!(result.sources, [1, 4]);
        assert!(result
            .lines
            .iter()
            .all(|line| line.contains(ACTOR) && line.contains(SECOND)));
        let mut history = accounts();
        history.remember(7, Judgment::Back(ACTOR.into()), &[1, 4]);
        history.remember(10, Judgment::Lean(SECOND.into()), &[4, 1]);
        let result = answer(
            history,
            Intent::Compare,
            LISTENER,
            "Who should I believe?",
            false,
        )
        .unwrap();
        assert_eq!(result.sources, [1, 4, 10]);
        assert!(result
            .lines
            .iter()
            .all(|line| line.contains("leaning toward Kai")));
        let mut history = accounts();
        history.remember(7, Judgment::Back(ACTOR.into()), &[1, 4]);
        history.remember(10, Judgment::Wait, &[1, 4]);
        let result = answer(
            history,
            Intent::Recall,
            LISTENER,
            "Who did I believe?",
            false,
        )
        .unwrap();
        assert_eq!(result.sources, [1, 4, 10]);
        assert!(result
            .lines
            .iter()
            .all(|line| !line.contains(ACTOR) && !line.contains(SECOND)));
    }

    #[test]
    fn account_history_cannot_elevate_a_report_above_a_shared_performance() {
        let mut history = History::default();
        history.add(entry(ACTOR, "left"), Some(5), true);
        history.add(entry(ACTOR, "right"), Some(7), false);
        assert!(history.pair().is_none());
        let result = answer(
            history,
            Intent::Reports(vec![entry(SECOND, "right")]),
            LISTENER,
            "",
            false,
        )
        .unwrap();
        assert_eq!(result.sources, [5]);
        assert!(result
            .lines
            .iter()
            .all(|line| line.contains("I saw Mira Lake") && line.contains("You told me Kai Reed")));
        let result = answer(
            accounts(),
            Intent::Compare,
            LISTENER,
            "Who should I believe?",
            false,
        )
        .unwrap();
        assert!(result
            .lines
            .iter()
            .all(|line| line.contains("what you told me")
                && line.contains("left")
                && line.contains("right")
                && !line.contains("I saw")));
    }

    #[test]
    fn account_history_does_not_guess_an_unrelated_side_or_repeat_an_unshared_judgment() {
        let rival = Intent::Prefer(ACTOR.into(), LISTENER.into());
        assert!(answer(
            accounts(),
            rival,
            LISTENER,
            "I believe Mira over Jo.",
            false
        )
        .is_none());
        let mut history = accounts();
        history.continuing = false;
        assert!(answer(
            history,
            Intent::Decide(Some(SECOND.into())),
            SECOND,
            "I believe you.",
            false
        )
        .is_none());
        assert!(answer(
            History::default(),
            Intent::Recall,
            LISTENER,
            "What did I decide?",
            false
        )
        .is_none());
        let result = answer(
            History::default(),
            Intent::Recall,
            LISTENER,
            "Who did I believe?",
            false,
        )
        .unwrap();
        assert!(result.sources.is_empty());
        assert!(result
            .lines
            .iter()
            .all(|line| !line.contains(ACTOR) && !line.contains(SECOND)));
    }
}
