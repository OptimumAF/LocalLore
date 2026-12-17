//! Studio objects declare what they can do even when the operation has no built-in
//! simulation. A local witness can authorize a bounded trial and attest to its setup.
use super::*;
#[path = "creator_practical_observers.rs"]
mod observers;
use crate::story_authoring::CreatorEndingDecisionV1;
pub(super) use observers::{account as observer_account, observer_trial};

/// A controlled change to a previously witnessed setup. Keep the variable
/// separate from the declared operation: moving a tool establishes a second
/// setup, but supplies no reading of its own.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Variable {
    Orientation,
    EndOn,
    Upright,
    QuarterTurn,
    HalfTurn,
    Distance,
    Height,
    Side,
    LateralPosition,
}

impl Variable {
    fn proposed(w: &[String], recipe: CreatorRecipe) -> Option<Self> {
        if recipe.controlled_trial() {
            // A held control is not a second experimental setting. Consider
            // the requested motion before references to a fixed dimension.
            for clause in w
                .split(|word| matches!(word.as_str(), "and" | "while" | "but" | "then" | "keeping"))
            {
                if any(clause, "fixed constant unchanged stationary steady same") {
                    continue;
                }
                if any(
                    clause,
                    "slide sliding shift shifting move moving nudge translate",
                ) && (any(
                    clause,
                    "sideways laterally across left right along horizontally",
                ) || contains(clause, "side to side"))
                {
                    return Some(Self::LateralPosition);
                }
            }
        }
        if recipe.bound_role_assent() {
            if any(w, "edgewise edgeways endwise")
                || contains(w, "edge on")
                || contains(w, "on edge")
            {
                return Some(Self::EndOn);
            }
            if any(w, "upright vertically vertical") {
                return Some(Self::Upright);
            }
        }
        if any(
            w,
            "rotate rotated rotating twist tilt pivot swivel flip turn",
        ) && (any(
            w,
            "tool object it angle sideways edge quarter half degrees over",
        ) || any(w, "rotate rotating pivot swivel"))
        {
            Some(
                if contains(w, "quarter turn")
                    || contains(w, "ninety degrees")
                    || contains(w, "90 degrees")
                {
                    Self::QuarterTurn
                } else if contains(w, "half turn") {
                    Self::HalfTurn
                } else {
                    Self::Orientation
                },
            )
        } else if any(w, "nearer closer farther further distance spacing") {
            Some(Self::Distance)
        } else if any(w, "raise lower higher height lift elevated") {
            Some(Self::Height)
        } else if contains(w, "other side") || contains(w, "opposite side") {
            Some(Self::Side)
        } else {
            None
        }
    }

    fn settings(self) -> &'static str {
        match self {
            Self::Orientation => "its original angle and the new angle",
            Self::EndOn => "its original angle and edge-on",
            Self::Upright => "its original angle and upright",
            Self::QuarterTurn => "its original angle and a quarter turn from that angle",
            Self::HalfTurn => "its original angle and half a turn from that angle",
            Self::Distance => "the original distance and the changed distance",
            Self::Height => "the original height and the changed height",
            Self::Side => "one side and the other side",
            Self::LateralPosition => {
                "its starting position and its shifted position along the surface"
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Comparison {
    variable: Variable,
    observable: Option<&'static str>,
}

impl Comparison {
    fn settings(self) -> &'static str {
        self.variable.settings()
    }

    fn focus(self) -> String {
        self.observable
            .map(|feature| format!(" We were looking for a difference in {feature}."))
            .unwrap_or_default()
    }
}

// A player can name the tool and the variable in the opening proposal.
// Resolve it through the same keeper and capability checks as a one-position trial.
pub(super) fn initial_comparison(input: &[String], recipe: CreatorRecipe) -> Option<Comparison> {
    if !recipe.initial_setup()
        || !any(input, "compare comparing comparison difference changes")
        || any(input, "borrow lend cancel pretend rehearse promise")
        || negated(input, recipe)
        || ![
            "could we",
            "can we",
            "could you",
            "can you",
            "let s",
            "how about",
            "i propose",
        ]
        .iter()
        .any(|phrase| contains(input, phrase))
    {
        return None;
    }
    Some(Comparison {
        variable: Variable::proposed(input, recipe)?,
        observable: observable(input, recipe),
    })
}

fn observable(words: &[String], recipe: CreatorRecipe) -> Option<&'static str> {
    if !recipe.scoped_trial() {
        return named_feature(words);
    }
    // Controls such as the edge of a stool do not identify the feature
    // being measured. Look inside an explicit observation or comparison.
    let selectors = [
        ["difference", "in"],
        ["change", "in"],
        ["look", "for"],
        ["listen", "for"],
        ["see", "whether"],
        ["check", "whether"],
        ["compare", "the"],
    ];
    for (at, pair) in words.windows(2).enumerate() {
        if !selectors
            .iter()
            .any(|selector| pair.iter().map(String::as_str).eq(*selector))
        {
            continue;
        }
        let remainder = &words[at + 2..];
        let end = remainder
            .iter()
            .take(8)
            .position(|word| {
                matches!(
                    word.as_str(),
                    "using" | "with" | "against" | "at" | "from" | "while" | "by" | "and" | "as"
                )
            })
            .unwrap_or(remainder.len().min(8));
        let feature = &remainder[..end];
        if !any(feature, "reference control landmark") {
            if any(feature, "interval intervals timing tempo rhythm duration") {
                return Some("the timing");
            }
            if let Some(name) = named_feature(feature) {
                return Some(name);
            }
        }
    }
    None
}

fn named_feature(words: &[String]) -> Option<&'static str> {
    [
        ("edge edges outline contour shape silhouette", "the outline"),
        ("brightness intensity contrast", "the contrast"),
        ("width size span", "the width"),
        ("pitch tone sound", "the sound"),
        ("spacing gap clearance", "the spacing"),
    ]
    .into_iter()
    .find_map(|(terms, name)| any(words, terms).then_some(name))
}

fn informative(word: &str) -> bool {
    word.len() >= 3
        && !matches!(
            word,
            "the"
                | "this"
                | "that"
                | "and"
                | "for"
                | "from"
                | "with"
                | "than"
                | "but"
                | "you"
                | "your"
                | "they"
                | "them"
                | "what"
                | "here"
                | "there"
                | "should"
                | "will"
                | "have"
                | "would"
                | "could"
                | "which"
                | "some"
                | "when"
                | "our"
                | "one"
                | "can"
                | "after"
                | "before"
                | "how"
                | "each"
                | "same"
                | "only"
                | "hold"
                | "keep"
                | "use"
                | "using"
                | "see"
                | "something"
                | "does"
                | "then"
                | "out"
                | "back"
        )
}

fn tool_named(input: &[String], t: &Tool) -> bool {
    contains(input, &t.name)
        || words(&t.name)
            .last()
            .is_some_and(|last| informative(&last) && input.contains(&last))
}

fn custom(operation: &str, recipe: CreatorRecipe) -> bool {
    words(operation)
        .next()
        .is_some_and(|first| Method::for_recipe(&first, recipe).is_none())
}

fn operation<'a>(input: &[String], tool: &'a Tool) -> Option<&'a str> {
    let mut choices = tool
        .declared
        .iter()
        .map(|declared| {
            let keywords = tokens(declared);
            let full = contains(input, declared);
            let verb = keywords.first().is_some_and(|w| input.contains(w));
            let shared = keywords
                .iter()
                .filter(|w| informative(w) && input.iter().any(|i| noun_key(i) == noun_key(w)))
                .count();
            (
                usize::from(full) * 10 + usize::from(verb) * 3 + shared,
                declared.as_str(),
            )
        })
        .collect::<Vec<_>>();
    choices.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
    let &(score, winner) = choices.first()?;
    (score > 0 && choices.get(1).is_none_or(|(next, _)| *next < score)).then_some(winner)
}

/// Prefer an identified position or material over a noun merely repeated in
/// the player's explanation. Both the player and listener must know it.
fn reference(
    input: &[String],
    tool: &Tool,
    sources: &[&str],
    recipe: CreatorRecipe,
) -> Option<String> {
    let excluded: BTreeSet<_> = words(&tool.name)
        .chain(tool.declared.iter().flat_map(|s| words(s)))
        .collect();
    let placements =
        "at in on beneath beside under above along against across below behind around near from";
    let positions: Vec<Vec<_>> = sources.iter().map(|s| tokens(s)).collect();
    if recipe.counted_references() {
        // An explicit pair of surfaces belongs to the named tool. "Both"
        // alone can occur anywhere in the opening and is never a location.
        let name = tokens(&tool.name);
        for (at, pair) in input.windows(3).enumerate() {
            if matches!(pair[0].as_str(), "both" | "two")
                && matches!(pair[1].as_str(), "edges" | "ends" | "sides")
                && pair[2] == "of"
                && at > 0
                && placements.split_whitespace().any(|p| p == input[at - 1])
            {
                let object = &input[at + 3..];
                let object = match object {
                    [article, tail @ ..] if article == "the" => tail,
                    _ => object,
                };
                if !name.is_empty() && object.starts_with(&name) {
                    return Some(format!("two {} of the {}", pair[1], name.join(" ")));
                }
            }
        }
    }
    if recipe.prepares_comparison() && any(input, "reference mark against") {
        // The reference can be a visible part of a shared object. Confirm
        // the object from the scene, with no claim about a measured result.
        let mut references = input.windows(2).enumerate().filter_map(|(at, phrase)| {
            if phrase[1] != "of"
                || !matches!(phrase[0].as_str(), "edge" | "side" | "corner" | "end")
            {
                return None;
            }
            let mut name = &input[at + 2..];
            if name.first().is_some_and(|word| word == "the") {
                name = &name[1..];
            }
            (1..=name.len().min(3)).rev().find_map(|len| {
                let candidate = &name[..len];
                (candidate.iter().all(|word| !excluded.contains(word))
                    && candidate.last().is_some_and(|word| informative(word))
                    && positions
                        .iter()
                        .any(|words| words.windows(len).any(|part| part == candidate)))
                .then(|| format!("{} of the {}", phrase[0], candidate.join(" ")))
            })
        });
        if let Some(named) = references.next() {
            if references.all(|other| other == named) {
                return Some(named);
            }
        }
    }
    for (at, _) in input
        .iter()
        .enumerate()
        .filter(|(_, w)| placements.split_whitespace().any(|p| p == *w))
    {
        let tail: Vec<_> = input[at + 1..]
            .iter()
            .skip_while(|w| {
                matches!(
                    w.as_str(),
                    "the" | "a" | "my" | "our" | "his" | "your" | "her"
                )
            })
            .take_while(|w| {
                !matches!(
                    w.as_str(),
                    "and" | "but" | "with" | "until" | "then" | "the" | "as" | "while" | "to"
                )
            })
            .take(5)
            .cloned()
            .collect();
        for length in (1..=tail.len().min(4)).rev() {
            for candidate in tail.windows(length) {
                if recipe.counted_references()
                    && candidate.last().is_some_and(|last| {
                        matches!(last.as_str(), "both" | "either" | "each" | "two")
                    })
                {
                    continue;
                }
                if !candidate
                    .last()
                    .is_some_and(|last| informative(last) && !excluded.contains(last))
                    || candidate.iter().any(|w| excluded.contains(w))
                {
                    continue;
                }
                if positions
                    .iter()
                    .any(|s| s.windows(length).any(|part| part == candidate))
                {
                    return Some(candidate.join(" "));
                }
            }
        }
    }
    None
}

/// After both parties have agreed, the go-ahead can be one sentence in a
/// longer turn. A later description of what will happen does not undo a cue.
fn present_cue(text: &str, plan: &Plan, tool: &Tool, n: &Participants<'_>) -> bool {
    let future_only = |w: &[String]| {
        future_or_conditional(w)
            || any(
                w,
                "later tomorrow someday maybe rehearse imagine promise discuss",
            )
            || contains(w, "not yet")
    };
    // A conflicting stop or choice is a reason to leave the proposal pending.
    let all = tokens(text);
    if negated(&all, n.recipe)
        || any(&all, "cancel stop postpone wait unless instead")
        || contains(&all, "or should")
        || contains(&all, "or would")
    {
        return false;
    }
    clauses(text).any(|sentence| {
        let sentence = sentence.trim();
        if sentence.ends_with('?') || sentence.starts_with(['“', '"', '‘', '\'', '(']) {
            return false;
        }
        let addressed = if n.recipe.mixed_trial_cues() {
            sentence
                .split_once(',')
                .filter(|(name, _)| {
                    n.speaker_name.eq_ignore_ascii_case(name.trim())
                        || words(n.speaker_name)
                            .next()
                            .is_some_and(|first| first.eq_ignore_ascii_case(name.trim()))
                })
                .map_or(sentence, |(_, cue)| cue.trim())
        } else {
            sentence
        };
        let w = tokens(addressed);
        if w.is_empty() || future_only(&w) || states_intention(&w) {
            return false;
        }
        let simple = matches!(w[0].as_str(), "now" | "go" | "begin" | "start" | "proceed")
            && (w.len() == 1
                || w[1..].iter().all(|part| {
                    words(n.speaker_name).any(|name| name == *part)
                        || matches!(
                            part.as_str(),
                            "ahead"
                                | "now"
                                | "then"
                                | "please"
                                | "with"
                                | "it"
                                | "the"
                                | "trial"
                                | "method"
                        )
                }));
        let immediate = w
            .first()
            .is_some_and(|word| matches!(word.as_str(), "i" | "we" | "please" | "let"))
            && ((any(&w, "run try perform start begin proceed signal cue call")
                && (tool_named(&w, tool)
                    || any(&w, "it now go cue trial method pass signal")
                    || contains(&w, "my mark")))
                || plan
                    .declared
                    .as_ref()
                    .is_some_and(|op| words(op).next().is_some_and(|verb| w.contains(&verb)))
                    && (tool_named(&w, tool) || any(&w, "it")));
        let resume_comparison = plan.comparison.is_some()
            && (contains(&w, "go ahead")
                || contains(&w, "carry on")
                || contains(&w, "go on")
                || contains(&w, "back to it")
                || contains(&w, "let s do it")
                || contains(&w, "let s compare")
                    && !(n.recipe.prepares_comparison() && text.contains('?'))
                || (any(&w, "run make resume do") && any(&w, "comparison experiment")));
        let agreed_action = n.recipe.mixed_trial_cues()
            && matches!(w[0].as_str(), "run" | "perform" | "start" | "begin")
            && any(&w, "agreed")
            && (any(&w, "trial test check experiment")
                || any(&w, "measurement")
                    && plan
                        .declared
                        .as_deref()
                        .is_some_and(|op| words(op).next().as_deref() == Some("measure")));
        simple || immediate || resume_comparison || agreed_action
    })
}

/// Identify the tool and proposed holder separately from a cue in the next
/// clause. A named recipient is not evidence that a transfer happened.
fn leave_with_holder(sentence: &str, tool: &Tool, speaker: &str) -> Option<bool> {
    let input = tokens(sentence);
    let leave = input.iter().position(|word| word == "leave")?;
    let rest = &input[leave + 1..];
    let at = rest
        .iter()
        .position(|word| matches!(word.as_str(), "with" | "in"))?;
    let object = &rest[..at];
    if !(object.len() == 1 && object[0] == "it" || tool_named(object, tool)) {
        return None;
    }
    let recipient = &rest[at + 1..];
    if rest[at] == "in" {
        return contains(recipient, "your hands").then_some(true);
    }
    let first = recipient.first()?;
    Some(first == "you" || words(speaker).any(|name| name == *first))
}

/// Timing alone ("now", "later") does not make a question a request about the trial.
/// Keep the current setup until the player directs the work or changes its terms.
fn requested_verb(w: &[String]) -> Option<&str> {
    w.windows(3)
        .find(|p| {
            matches!(
                p[0].as_str(),
                "can" | "could" | "would" | "will" | "shall" | "should" | "may"
            ) && matches!(p[1].as_str(), "i" | "we" | "you")
        })
        .map(|p| p[2].as_str())
}

fn asks_for_cue(w: &[String]) -> bool {
    let trial = any(w, "trial method setup cue signal");
    let action = any(w, "begin start proceed perform run wait ready give call");
    trial && action
        || requested_verb(w).is_some_and(|verb| {
            matches!(verb, "begin" | "start" | "proceed" | "wait")
                && (w.len() <= 4 || trial || contains(w, "do it"))
        })
}

fn asks_to_change_trial(w: &[String]) -> bool {
    contains(w, "what if")
        || contains(w, "how about")
        || requested_verb(w).is_some_and(|verb| {
            matches!(
                verb,
                "try"
                    | "use"
                    | "hold"
                    | "put"
                    | "test"
                    | "help"
                    | "compare"
                    | "position"
                    | "change"
                    | "move"
                    | "keep"
                    | "borrow"
                    | "lend"
            )
        })
}

/// Resolve an operator request by the active tool's authored verbs as well as
/// the common trial vocabulary. A mere mention of its operation is not a cue.
fn changes_declared_trial(
    input: &[String],
    recipe: CreatorRecipe,
    pending: Option<&Plan>,
    available: &[Tool],
    named: &[&Tool],
) -> bool {
    if asks_to_change_trial(input) {
        return true;
    }
    let (Some(plan), Some(verb)) = (pending, requested_verb(input)) else {
        return false;
    };
    recipe.situated_requests()
        && available.iter().any(|tool| {
            tool.name == plan.tool
                && (named.is_empty() || named.contains(&tool))
                && tool
                    .declared
                    .iter()
                    .any(|op| words(op).next().as_deref() == Some(verb))
        })
}

fn asks_about_result(w: &[String], plan: &Plan) -> bool {
    let seeking_evidence=any(w,"tell report learned learn conclude conclusion found find witnessed saw happened establish established evidence show prove infer claim confirmed remember");
    let names_trial = any(w, "trial experiment result finding firsthand test")
        || words(&plan.subject).chain(words(&plan.tool)).any(|name| {
            informative(&name) && w.iter().any(|word| noun_key(word) == noun_key(&name))
        });
    seeking_evidence && names_trial
}

pub(super) fn finding(plan: &Plan, n: &Participants<'_>) -> String {
    if let Some(view) = &plan.observer {
        let action = plan.declared.as_deref().unwrap_or_default().to_lowercase();
        if n.recipe.contact_trials() && plan.destination.is_some() {
            return format!("I used the {} at the {} to {action}. Did you hear anything from the {}?",plan.tool,plan.subject,view.position);
        }
        return format!("From the {}, I used the {} to {}. That's the position I can describe. You watched from the {}. What did it look like from there?", plan.subject, plan.tool, action, view.position);
    }
    if let Some(change) = plan.comparison {
        return format!("We tried the {} at {} using the {} as our reference. We used both positions to {}.{} I can show a visitor those two setups. I have no independent reading of the difference, so I wouldn't promise them the same result from another position.",
            plan.tool, change.settings(), plan.subject,
            plan.declared.as_deref().unwrap_or_default().to_lowercase(), change.focus());
    }
    if n.recipe.trial_follow_through() {
        return format!("We held the {} at the {} to {}. I can answer for our setup at that position. We'd need someone at the other position to say what they saw.",
            plan.tool, plan.subject, plan.declared.as_deref().unwrap_or_default().to_lowercase());
    }
    format!("{} witnessed the trial at the {}. We held the {} in position to {}. We can vouch for the setup at that position. We still need a separate observation to establish what someone elsewhere would experience.",
        n.speaker_name, plan.subject, plan.tool, plan.declared.as_deref().unwrap_or_default().to_lowercase())
}

/// Questions about another position are not readings of the instrument here.
/// Use an authored, audience-visible observation only if it answers the
/// requested activity and place. A person mentioned near a door is not a count.
fn scene_inquiry(input: &[String], sources: &[&str], plan: &Plan) -> Option<(bool, String)> {
    let at = input.iter().position(|word| {
        matches!(
            word.as_str(),
            "who" | "how" | "is" | "are" | "did" | "does" | "can" | "what" | "has" | "have"
        )
    })?;
    let question = &input[at..];
    let count = contains(question, "how many");
    let counting_people = any(question, "people persons visitors parents children families hands spectators customers guests crew stewards families voices") || any(question, "waiting queued gathered arrived");
    if count && !counting_people {
        return None;
    }
    let sound = any(question, "hear heard sound noise sounds voices");
    let people = any(question, "waiting gathered gathering arrived arriving queued queue crowd outside anyone someone everybody");
    if !(count || sound || people)
        || any(
            question,
            "should propose rotate borrow lend permission promise",
        )
        || asks_for_cue(question)
    {
        return None;
    }
    let loc = question.iter().rposition(|word| {
        matches!(
            word.as_str(),
            "by" | "near"
                | "outside"
                | "beyond"
                | "at"
                | "behind"
                | "through"
                | "from"
                | "under"
                | "inside"
        )
    });
    let site = loc.and_then(|idx| {
        let tail = &question[idx + 1..];
        let phrase = tail
            .iter()
            .skip_while(|w| matches!(w.as_str(), "the" | "a" | "our" | "that" | "those"))
            .take_while(|w| {
                !matches!(
                    w.as_str(),
                    "while"
                        | "as"
                        | "now"
                        | "yet"
                        | "before"
                        | "and"
                        | "for"
                        | "to"
                        | "or"
                        | "who"
                        | "is"
                        | "are"
                )
            })
            .take(4)
            .cloned()
            .collect::<Vec<_>>();
        (!phrase.is_empty()).then(|| phrase.join(" "))
    });
    if site.is_none() && !people && !sound {
        return None;
    }
    if site.is_none() && !sound && !any(question, "who waiting arrived outside queued") {
        return None;
    }
    let clause = site.as_ref().and_then(|site| {
        sources
            .iter()
            .flat_map(|s| s.split_inclusive(['.', '!', '?']))
            .map(str::trim)
            .find(|sentence| {
                let w = tokens(sentence);
                contains(&w, site)
                    && sentence.chars().count() <= 200
                    && !sentence.contains('?')
                    && !any(&w, "may might if wants will could")
                    && (if sound {
                        any(&w, "heard audible rings ringing knocks knocking voices")
                    } else {
                        any(&w, "waiting queued gathered arrived")
                    })
                    && (!count
                        || w.iter().any(|w| w.parse::<u32>().is_ok())
                        || any(
                            &w,
                            "one two three four five six seven eight nine ten nobody none",
                        ))
            })
    });
    if let Some(clause) = clause {
        return Some((
            true,
            format!("The account I have is this: {clause} I haven't made a fresh check."),
        ));
    }
    let place = site
        .map(|s| format!(" at the {s}"))
        .unwrap_or_else(|| " there".to_owned());
    let limit = if sound {
        format!("I haven't checked what can be heard{place}.")
    } else if count {
        format!("I don't have a head count{place}.")
    } else {
        format!("I don't know who is waiting{place}.")
    };
    Some((
        false,
        format!(
            "{limit} I can speak for our check with the {} here.",
            plan.tool
        ),
    ))
}

#[allow(clippy::too_many_arguments)]
pub(super) fn compare(
    state: &mut CreatorState,
    n: &Participants<'_>,
    sources: &[&str],
    available: &[Tool],
    text: &str,
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    use CreatorGameplayKind as K;
    let input = tokens(text);
    if text.trim_start().starts_with(['“', '"', '‘', '\'', '('])
        || any(&input, "promise rehearse imagine pretend cancel abandon")
    {
        return false;
    }
    let question = text.contains('?')
        || input.first().is_some_and(|w| {
            matches!(
                w.as_str(),
                "what" | "who" | "how" | "can" | "will" | "would" | "could" | "shall"
            )
        });
    let borrowing = any(&input, "borrow lend loan");
    let retell =
        contains(&input, "i heard") || contains(&input, "i told") || any(&input, "yesterday");
    let pending = state
        .practical
        .pending
        .as_ref()
        .filter(|p| p.method == Method::Declared && p_is_known(p, n));
    let named: Vec<_> = available.iter().filter(|t| tool_named(&input, t)).collect();

    let changes_trial = changes_declared_trial(&input, n.recipe, pending, available, &named);
    // The player can refer back to their trial in a different conversation.
    // Resolve the referenced work first. Looking up the speaker's latest work
    // instead can silently substitute a different check for the one asked about.
    let named_trial = || {
        state
            .practical
            .finished
            .iter()
            .rev()
            .find(|past| contains(&input, &past.plan.tool))
    };
    // Reporting a completed check to someone else still asks about this speaker's
    // evidence. The intended recipient does not become a witness to this turn.
    let referring_to_trial = !named.is_empty()
        || named_trial().is_some()
        || any(&input, "trial experiment test check inspection");
    let reporting = n.recipe.report_to_others()
        && report_about_work(&input)
        && (referring_to_trial
            || any(
                &input,
                "comparison setup attempt demonstration result findings",
            ));
    let testimony = contains(&input, "vouch for")
        || any(&input, "witness witnessed firsthand")
        || any(&input, "personally") && any(&input, "see saw hear heard observe observed");
    if n.recipe.attestation()
        && question
        && !borrowing
        && any(&input, "you your")
        && (testimony && referring_to_trial || reporting)
        && !changes_trial
    {
        let trial = named_trial().or_else(|| {
            state
                .practical
                .finished
                .iter()
                .rev()
                .find(|past| named.iter().all(|tool| tool.name == past.plan.tool))
        });
        if let Some(past) = trial.filter(|past| shared_trial_account(past, n)) {
            let reply = if past.plan.operator == n.listener {
                observers::account(past, n).unwrap_or_else(|| past.result.clone())
            } else if n.recipe.practical_witness_readback() {
                trial_readback(past, n)
            } else {
                format!("I saw the {} used at the {}. I can speak for that setup. I can't say what someone elsewhere saw.",
                    past.plan.tool, past.plan.subject)
            };
            note(turn, K::Lead, "Firsthand trial account", reply, source);
            turn.effects.last_mut().unwrap().conduct = Some(conduct::Conduct {
                kind: conduct::ConductKind::AccountRecalled,
                observer: n.listener.into(),
                basis: past.source,
                account: None,
                goal: None,
            });
        } else {
            let reply = if trial.is_some_and(|p| p.plan.audience.contains(n.listener)) {
                "I'd want permission before repeating a private account to this group."
            } else if reporting {
                "I couldn’t give them an eyewitness account. I’d ask someone who ran the check to show us before we promise anything."
            } else {
                "I don't have a firsthand account of that check. I'd need to hear from someone who saw it."
            };
            note(
                turn,
                K::Lead,
                "Firsthand account unavailable",
                reply.into(),
                source,
            );
        }
        return true;
    }
    let previous = state
        .practical
        .finished
        .iter()
        .rev()
        .find(|past| past.plan.method == Method::Declared && p_is_known(&past.plan, n));
    let basis = pending.or_else(|| previous.map(|past| &past.plan));
    if let Some((plan, tool)) = basis.and_then(|plan| {
        available
            .iter()
            .find(|tool| tool.name == plan.tool)
            .map(|tool| (plan, tool))
    }) {
        if n.recipe.scene_inquiry() && question && !borrowing && !changes_trial {
            if let Some((known, reply)) = scene_inquiry(&input, sources, plan) {
                note(
                    turn,
                    K::Lead,
                    if known {
                        "Shared scene account"
                    } else {
                        "Observation still needed"
                    },
                    reply,
                    source,
                );
                return true;
            }
        }
        let change = Variable::proposed(&input, n.recipe);
        let refers = tool_named(&input, tool)
            || any(&input, "it angle orientations positions")
            || pending.is_some() && changes_trial;
        let explicit_change = change.is_some()
            && refers
            && (changes_trial || !question || any(&input, "try shall could will ll compare"));
        let comparing = contains(&input, "before and after")
            || contains(&input, "side by side")
            || any(&input, "compare comparison baseline repeat");
        let reporting = asks_about_result(&input, plan)
            || any(&input, "changed difference conclude establish")
            || contains(&input, "tell a parent")
            || contains(&input, "tell the parents");
        if !borrowing
            && !negated(&input, n.recipe)
            && !retell
            && (explicit_change || comparing && plan.comparison.is_some() && !reporting)
            && named.iter().all(|t| t.name == plan.tool)
        {
            if let Some(change) = change.or(plan.comparison.map(|c| c.variable)) {
                let mut revised = plan.clone();
                let comparison = Comparison {
                    variable: change,
                    observable: observable(&input, n.recipe)
                        .or_else(|| plan.comparison.and_then(|c| c.observable)),
                };
                revised.comparison = Some(comparison);
                if let Some(site) = reference(&input, tool, sources, n.recipe) {
                    revised.subject = site;
                }
                revised.audience = n.social.audience.clone();
                revised.source = source;
                revised.revised = true;
                if n.recipe.prepares_comparison() {
                    if let Some(use_named) = operation(&input, tool)
                        .filter(|value| contains(&input, value) && custom(value, n.recipe))
                    {
                        revised.declared = Some(use_named.into());
                    }
                }
                if revised.declared.is_none() {
                    revised.declared = operation(&input, tool).map(str::to_owned).or_else(|| {
                        previous
                            .filter(|p| p.plan.tool == tool.name)
                            .and_then(|p| p.plan.declared.clone())
                    });
                }
                if revised.declared.is_some() {
                    let reply = format!("Keep the {} as our reference. I'll use the {} at {}. Give me a cue and I'll check both with you.{} We can report the comparison even if it doesn't settle the cause.", revised.subject, tool.name, change.settings(), comparison.focus());
                    state.practical.pending = Some(revised);
                    note(turn, K::Agreed, "Comparison agreed", reply, source);
                    return true;
                }
            }
        }
        if question && reporting && !changes_trial && !borrowing {
            if let Some(past) = previous.filter(|past| past.plan.comparison.is_some()) {
                note(
                    turn,
                    K::Lead,
                    "Witness recalls trial",
                    past.result.clone(),
                    source,
                );
                turn.effects.last_mut().unwrap().conduct = Some(conduct::Conduct {
                    kind: conduct::ConductKind::AccountRecalled,
                    observer: n.listener.into(),
                    basis: past.source,
                    account: None,
                    goal: None,
                });
                return true;
            }
            if let (Some(_), Some(comparison)) = (pending, plan.comparison) {
                note(turn, K::Lead, "Comparison pending", format!("I've only seen the first setup. Give me the cue to compare {} with the {} before we make a claim.", comparison.settings(), plan.tool), source);
                return true;
            }
        }
    }
    false
}
fn due(keeper: &str, tool: &Tool) -> String {
    format!(
        "{keeper} controls the {}. Ask them to witness a trial here or agree to other terms.",
        tool.name
    )
}

#[allow(clippy::too_many_arguments)]
/// After a scope check, a bare assent still answers that offer. A new
/// instruction may change what the player wants and needs its own handling.
fn accepts_confirmed_handoff(text: &str, speaker: &str, plan: &Plan, answers_offer: bool) -> bool {
    let text = text
        .split_once(',')
        .filter(|(name, _)| {
            name.trim().eq_ignore_ascii_case(speaker)
                || speaker
                    .split_whitespace()
                    .next()
                    .is_some_and(|first| name.trim().eq_ignore_ascii_case(first))
        })
        .map_or(text, |(_, rest)| rest);
    let input = tokens(text);
    let bare = [
        "go ahead",
        "yes",
        "yes please",
        "please do",
        "i accept",
        "agreed",
        "absolutely",
    ];
    if bare.contains(&input.join(" ").as_str()) {
        return answers_offer;
    }
    if any(&input, "unsigned without after before wait later") {
        return false;
    }
    let instruction = input
        .iter()
        .skip_while(|word| matches!(word.as_str(), "yes" | "please"))
        .map(String::as_str)
        .collect::<Vec<_>>();
    if !matches!(
        instruction.as_slice(),
        ["sign", ..] | ["go", "ahead", "and", "sign", ..]
    ) || !any(&input, "account report note handoff it")
    {
        return false;
    }
    input
        .iter()
        .enumerate()
        .filter(|(_, word)| matches!(word.as_str(), "at" | "from" | "about"))
        .all(|(at, _)| {
            contains(&input[at + 1..], &plan.subject)
                || starts(&input[at + 1..], &["what", "you", "checked"])
        })
}

#[allow(
    clippy::too_many_arguments,
    reason = "Keep the existing gameplay resolver interface and its borrowed inputs."
)]
pub(super) fn resolve(
    state: &mut CreatorState,
    origin: &InitialWorldOriginV1,
    n: &Participants<'_>,
    sources: &[&str],
    available: &[Tool],
    text: &str,
    source: u64,
    turn: &mut GameplayTurn,
) -> bool {
    use CreatorGameplayKind as K;
    let input = tokens(text);
    let named: Vec<_> = available
        .iter()
        .filter(|t| !t.declared.is_empty() && tool_named(&input, t))
        .collect();
    let pending = state
        .practical
        .pending
        .as_ref()
        .filter(|p| p.method == Method::Declared && p_is_known(p, n));
    let changes_trial = changes_declared_trial(&input, n.recipe, pending, available, &named);
    let question = text.contains('?')
        || input.first().is_some_and(|w| {
            matches!(
                w.as_str(),
                "can" | "could" | "would" | "may" | "what" | "which" | "who" | "how"
            )
        });
    let borrowing = any(&input, "borrow lend loan take")
        && (question || any(&input, "permission like want ask"));
    let request = question || any(&input, "propose suggest invite allow together please");
    let personal = contains(&input, "i ask")
        || contains(&input, "i would like")
        || contains(&input, "i d like");
    let retell = any(
        &input,
        "pretend rehearse imagine remember yesterday said promised",
    ) || contains(&input, "i told")
        || contains(&input, "i heard");
    if retell && !(n.recipe.open_trial_conversation() && question)
        || text.trim_start().starts_with(['“', '"', '‘', '\'', '('])
    {
        return false;
    }
    let here = scene(origin, n.location)
        .map(|p| p.name.as_str())
        .unwrap_or("this place");
    if (!named.is_empty() || pending.is_some())
        && (any(&input, "promise rehearse pretend imagine")
            || contains(&input, "i plan to")
            || contains(&input, "i intend to"))
    {
        note(
            turn,
            K::Lead,
            "Trial discussed",
            "We can talk it through. I'll wait until you give the cue before recording a trial."
                .into(),
            source,
        );
        return true;
    }
    if named.len() > 1 && request {
        note(
            turn,
            K::Lead,
            "Choose a tool",
            format!(
                "Which one do you mean: {}?",
                named
                    .iter()
                    .map(|t| t.name.as_str())
                    .collect::<Vec<_>>()
                    .join(" or ")
            ),
            source,
        );
        return true;
    }
    // Consent belongs to the particular offer. Its event must still be the
    // latest turn for an unqualified yes to refer to it.
    let latest_handoff = n.social.engine.receipts().last().and_then(|receipt| {
        receipt
            .events()
            .iter()
            .filter(|e| {
                e.witnesses().contains(n.listener) && n.social.audience.is_subset(e.witnesses())
            })
            .find_map(|e| match e.outcome() {
                Effect::CreatorDialogue(fx) => {
                    fx.gameplay.iter().find_map(|g| match g.title.as_str() {
                        "Witness offers a handoff"
                        | "Crew offers a hand"
                        | "Witness reopens the handoff" => Some((g.source, None)),
                        "Handoff scope confirmed" => g
                            .conduct
                            .as_ref()
                            .filter(|account| account.observer == n.listener)
                            .map(|account| (account.basis, Some(g.agreement.is_some()))),
                        _ => None,
                    })
                }
                _ => None,
            })
    });
    let last_offer = latest_handoff.map(|(source, _)| source);
    let confirmed_scope =
        latest_handoff.and_then(|(source, strict)| strict.map(|strict| (source, strict)));
    let report_topic = any(&input, "report account handoff findings")
        && any(&input, "share sign carry pass take tell release send");
    let discussing_handoff = n.recipe.deliberative_handoffs()
        && (question
            || future_or_conditional(&input)
            || text.contains(['"', '“', '”'])
            || input.iter().take(3).any(|word| {
                matches!(
                    word.as_str(),
                    "said"
                        | "says"
                        | "asked"
                        | "asks"
                        | "told"
                        | "reported"
                        | "suggested"
                        | "suggests"
                        | "proposed"
                )
            }));
    if n.recipe.explicit_handoffs() && !discussing_handoff {
        let refuse = input.first().is_some_and(|w| w == "no")
            || contains(&input, "between us")
            || contains(&input, "keep it private")
            || negated(&input, n.recipe) && report_topic;
        let reopen = report_topic
            && !refuse
            && (request
                || any(&input, "actually reconsider now please ready")
                || contains(&input, "i want"));
        if let Some(past) = state.practical.finished.iter_mut().rev().find(|f| {
            f.plan.method == Method::Declared
                && f.signed.is_none()
                && p_is_known(&f.plan, n)
                && (refuse
                    && f.offered
                    && (last_offer == f.offered_at && last_offer.is_some()
                        || report_topic
                        || contains(&input, "between us"))
                    || reopen && f.kept_private)
        }) {
            past.kept_private = refuse;
            past.offered = !refuse;
            past.offered_at = (!refuse).then_some(source);
            past.handoff_sources.push(source);
            if refuse {
                turn.ending_decision = Some(CreatorEndingDecisionV1::WitnessKeepsPrivate);
                note(
                    turn,
                    K::Declined,
                    "Witness keeps the account private",
                    "I'll keep the account between us. I'll leave it out of the handoff.".into(),
                    source,
                );
            } else {
                note(turn,K::Proposed,"Witness reopens the handoff",format!("You asked me to keep this between us. Shall I now sign and share the account of the {} at the {}?",past.plan.tool,past.plan.subject),source);
            }
            return true;
        }
    }
    if n.recipe.trial_follow_through()
        && !question
        && !discussing_handoff
        && !future_or_conditional(&input)
    {
        let assent = any(&input, "yes agreed absolutely")
            || contains(&input, "please do")
            || contains(&input, "go ahead")
            || contains(&input, "i accept");
        let referring =
            any(&input, "take carry sign enter share") && any(&input, "account handoff report");
        let affirmative =
            assent && input.len() <= 4 || referring && (assent || any(&input, "please"));
        if !negated(&input, n.recipe) && !any(&input, "but unless instead maybe") {
            let mut checked_scopes = BTreeMap::new();
            for event in n
                .social
                .engine
                .receipts()
                .iter()
                .flat_map(|receipt| receipt.events())
            {
                let Effect::CreatorDialogue(dialogue) = event.outcome() else {
                    continue;
                };
                for scope in dialogue
                    .gameplay
                    .iter()
                    .filter(|effect| effect.title == "Handoff scope confirmed")
                {
                    let Some(account) = scope
                        .conduct
                        .as_ref()
                        .filter(|account| account.observer == n.listener)
                    else {
                        continue;
                    };
                    if scope.agreement != Some(account.basis) {
                        continue;
                    }
                    let visible = event.witnesses().contains(n.listener)
                        && n.social.audience.is_subset(event.witnesses());
                    checked_scopes
                        .entry(account.basis)
                        .and_modify(|seen| *seen |= visible)
                        .or_insert(visible);
                }
            }
            if let Some(past) = state.practical.finished.iter_mut().rev().find(|f| {
                f.plan.method == Method::Declared
                    && f.offered
                    && !f.kept_private
                    && (!n.recipe.explicit_handoffs()
                        || referring
                        || last_offer.is_some()
                            && (f.offered_at == last_offer || f.offered_at.is_none()))
                    && confirmed_scope.is_none_or(|(source, _)| f.offered_at == Some(source))
                    && match f
                        .offered_at
                        .and_then(|source| checked_scopes.get(&source).copied())
                    {
                        Some(visible) => {
                            visible
                                && accepts_confirmed_handoff(
                                    text,
                                    n.speaker_name,
                                    &f.plan,
                                    f.offered_at == last_offer,
                                )
                        }
                        None => {
                            affirmative
                                && confirmed_scope.is_none_or(|_| {
                                    input
                                        .iter()
                                        .rposition(|word| matches!(word.as_str(), "at" | "from"))
                                        .is_none_or(|at| {
                                            contains(&input[at + 1..], &f.plan.subject)
                                        })
                                })
                        }
                    }
                    && f.signed.is_none()
                    && p_is_known(&f.plan, n)
            }) {
                past.signed = Some(source);
                turn.ending_decision = Some(CreatorEndingDecisionV1::WitnessSigns);
                note(turn,K::Fulfilled,"Witness signs the handoff",format!(
                    "I'll take the account. I've signed for our use of the {} at the {}. Anyone reading my copy can see which position we checked and what still needs an observer.",
                    past.plan.tool,past.plan.subject),source);
                if let Some(effect) = turn.effects.last_mut() {
                    effect.conduct = Some(conduct::Conduct {
                        kind: conduct::ConductKind::AccountRecalled,
                        observer: n.listener.into(),
                        basis: past.source,
                        account: None,
                        goal: None,
                    });
                }
                return true;
            }
        }
    }
    if n.recipe.asks_about_finished_work()
        && question
        && !borrowing
        && !changes_trial
        && any(&input, "tell share say report offer describe")
        && ["you checked", "you tested", "you observed", "you tried"]
            .iter()
            .any(|phrase| contains(&input, phrase))
    {
        let mut witnessed = state.practical.finished.iter().filter(|past| {
            past.plan.method == Method::Declared
                && shared_trial_account(past, n)
                && named.iter().all(|tool| tool.name == past.plan.tool)
        });
        // An indirect reference can recall one witnessed setup. Do not
        // choose between several possible accounts on the player’s behalf.
        if let Some(past) = witnessed.next().filter(|_| witnessed.next().is_none()) {
            note(
                turn,
                K::Lead,
                "Witness recalls trial",
                if n.recipe.practical_witness_readback() {
                    trial_readback(past, n)
                } else {
                    format!("We can describe what we checked. {}", past.result)
                },
                source,
            );
            if let Some(effect) = turn.effects.last_mut() {
                effect.conduct = Some(conduct::Conduct {
                    kind: conduct::ConductKind::AccountRecalled,
                    observer: n.listener.into(),
                    basis: past.source,
                    account: None,
                    goal: None,
                });
            }
            return true;
        }
    }
    if n.recipe.reported_trial_accounts()
        && question
        && !borrowing
        && !changes_trial
        && any(&input, "witness witnessed firsthand personally")
        && state.practical.finished.iter().any(|past| {
            let engine = n.social.engine;
            let named_tool = contains(&input, &past.plan.tool)
                || n.recipe.accepts_trial_object_alias()
                    && engine.refers_to_trial_object(&input, &past.plan.tool);
            if past.plan.method != Method::Declared || !named_tool {
                return false;
            }
            let player = &engine.seed().player;
            if n.recipe.verified_trial_witness_limits() {
                // The plan records its addressed audience. The player is a witness
                // in the committed event, rather than an addressee in that plan.
                engine
                    .receipts()
                    .iter()
                    .flat_map(|receipt| receipt.events())
                    .any(|event| {
                        event.sequence() == past.source
                            && event.witnesses().contains(player)
                            && !event.witnesses().contains(n.listener)
                    })
            } else {
                past.plan.audience.contains(player) && !past.plan.audience.contains(n.listener)
            }
        })
    {
        note(
            turn,
            K::Lead,
            "Firsthand account unavailable",
            "I didn't witness that check. I'd ask someone who was there before relying on it."
                .into(),
            source,
        );
        return true;
    }
    let gratitude = n.recipe.deliberative_handoffs()
        && !discussing_handoff
        && starts(&input, &["thank", "you"])
        && !any(&input, "but instead");
    let small_talk = !question
        && input.len() < 12
        && (gratitude
            || input
                .first()
                .is_some_and(|w| matches!(w.as_str(), "hello" | "thanks" | "morning" | "cheers")))
        && !any(&input, "please need want");
    let open_question = n.recipe.open_trial_conversation() && pending.is_some() && question;
    // Report what this audience saw in a completed attempt. A different trial
    // still waiting on a cue provides no observation to report.
    if open_question && !changes_trial && !asks_for_cue(&input) {
        if let Some(past) = state.practical.finished.iter().rev().find(|past| {
            past.plan.method == Method::Declared
                && shared_trial_account(past, n)
                && asks_about_result(&input, &past.plan)
        }) {
            note(
                turn,
                K::Lead,
                "Witness recalls trial",
                trial_readback(past, n),
                source,
            );
            if let Some(effect) = turn.effects.last_mut() {
                effect.conduct = Some(conduct::Conduct {
                    kind: conduct::ConductKind::AccountRecalled,
                    observer: n.listener.into(),
                    basis: past.source,
                    account: None,
                    goal: None,
                });
            }
            return true;
        }
    }
    let recollecting = question
        && any(
            &input,
            "did witnessed saw learn learned remember happened result found",
        );
    if small_talk || recollecting {
        if let Some(past) = state.practical.finished.iter_mut().rev().find(|f| {
            f.plan.method == Method::Declared
                && f.plan.location == n.location
                && shared_trial_account(f, n)
                && (small_talk && !f.offered && !f.kept_private && f.plan.operator == n.listener
                    || recollecting
                        && (named.iter().any(|t| t.name == f.plan.tool)
                            || any(&input, "trial result firsthand witnessed")))
        }) {
            if small_talk {
                past.offered = true;
                past.offered_at = Some(source);
                past.handoff_sources.push(source);
                note(turn,K::Proposed,"Witness offers a handoff",format!(
                    "Before you go, let me put my name to the check at the {}. I saw what we tried with the {}. Want me to carry that account into our next job?",
                    past.plan.subject, past.plan.tool),source);
            } else {
                note(
                    turn,
                    K::Lead,
                    "Witness recalls trial",
                    trial_readback(past, n),
                    source,
                );
            }
            if let Some(effect) = turn.effects.last_mut() {
                effect.conduct = Some(conduct::Conduct {
                    kind: conduct::ConductKind::AccountRecalled,
                    observer: n.listener.into(),
                    basis: past.source,
                    account: None,
                    goal: None,
                });
            }
            return true;
        }
        if recollecting {
            return false;
        }
    }
    if let Some(plan) = pending {
        if open_question
            && !borrowing
            && !changes_trial
            && !asks_for_cue(&input)
            && !available
                .iter()
                .find(|tool| tool.name == plan.tool)
                .is_some_and(|tool| present_cue(text, plan, tool, n))
        {
            return false;
        }
        let tool = available.iter().find(|t| t.name == plan.tool);
        let mut cancel = contains(&input, "never mind") || any(&input, "cancel abandon");
        let mut keeper_clause = None;
        if n.recipe.keeper_cue() || n.recipe.checked_title_tools() {
            for sentence in clauses(text) {
                let holder = tool.and_then(|t| leave_with_holder(sentence, t, n.speaker_name));
                if let Some(operator) = holder {
                    // If the turn also proposes another holder, keep the
                    // agreement pending until the custody terms are settled.
                    keeper_clause = Some(keeper_clause.unwrap_or(true) && operator);
                } else if contains(&tokens(sentence), "leave it") {
                    cancel = true;
                }
            }
        } else {
            cancel |= contains(&input, "leave it");
        }
        if cancel {
            state.practical.pending = None;
            note(
                turn,
                K::Declined,
                "Trial set aside",
                "All right. The object stays where it is.".into(),
                source,
            );
            return true;
        }
        let about_cue = any(
            &input,
            "run start begin proceed cue signal call now wait trial",
        );
        if negated(&input, n.recipe) && !question {
            if n.recipe.trial_follow_through() && about_cue {
                note(
                    turn,
                    K::Lead,
                    "Trial held",
                    format!(
                        "I haven't started. The {} stays here until you give a fresh cue.",
                        plan.tool
                    ),
                    source,
                );
                return true;
            }
            return false;
        }
        if let Some(tool) = tool.filter(|t| named.is_empty() || named.contains(t)) {
            if let Some(with_operator) = keeper_clause {
                let held = state
                    .custody
                    .iter()
                    .find(|c| c.display_name.eq_ignore_ascii_case(&tool.name) && c.quantity > 0);
                let operator_holds_tool = held.map_or_else(
                    || {
                        tool.keeper
                            .and_then(|role| origin.accepted.characters.get(role.index()))
                            .is_some_and(|keeper| keeper.name == n.speaker_name)
                    },
                    |item| item.holder_id == n.listener,
                );
                if !with_operator || !operator_holds_tool {
                    note(turn, K::Lead, "Confirm the holder", format!(
                        "Who will hold the {} for our check? Let's settle that before we start.", tool.name), source);
                } else if present_cue(text, plan, tool, n) {
                    let agreed_plan = plan.clone();
                    finish(state, n, sources, tool, agreed_plan, source, turn);
                } else {
                    note(
                        turn,
                        K::Lead,
                        "Keeper retains custody",
                        format!(
                            "I'll keep hold of the {}. I'll wait for your cue.",
                            tool.name
                        ),
                        source,
                    );
                }
                return true;
            }
            let op = operation(&input, tool);
            let reference = reference(&input, tool, sources, n.recipe);
            let directed = input.first().is_some_and(|w| {
                matches!(
                    w.as_str(),
                    "i" | "we" | "let" | "please" | "yes" | "go" | "start"
                )
            });
            let performing = if n.recipe.trial_follow_through() {
                present_cue(text, plan, tool, n)
            } else {
                directed
                    && !request
                    && !states_intention(&input)
                    && !future_or_conditional(&input)
                    && !any(&input, "promise discuss describe")
                    && (any(
                        &input,
                        "run try perform start begin proceed signal cue call repeat",
                    ) || op.is_some())
            };
            if n.recipe.trial_follow_through()
                && about_cue
                && (!open_question || asks_for_cue(&input))
                && !performing
                && !borrowing
                && op.is_none()
                && (future_or_conditional(&input) || question || any(&input, "wait later tomorrow"))
            {
                note(turn,K::Lead,"Awaiting the cue",format!("I'm ready with the {}. I'll hold the trial until you actually give the cue.",plan.tool),source);
                return true;
            }
            if borrowing {
                note(
                    turn,
                    K::Declined,
                    "Keeper retains custody",
                    format!(
                        "I need the {} here. I'll keep hold of it and work the trial with you. {}",
                        tool.name,
                        if plan.revised {
                            "Give me the cue when you're ready."
                        } else {
                            "Which position shall we use?"
                        }
                    ),
                    source,
                );
                return true;
            }
            let setting_position = input.first().is_some_and(|w| {
                matches!(
                    w.as_str(),
                    "at" | "on" | "under" | "near" | "beside" | "behind"
                )
            }) || !named.is_empty()
                || any(
                    &input,
                    "it there trial method hold put keep position steady use mark",
                );
            let selected_use = n.recipe.prepares_comparison()
                && plan.declared.is_none()
                && !question
                && op.is_some_and(|operation| tokens(operation) == input);
            if reference.is_some() && setting_position
                || performing
                || op.is_some() && request
                || selected_use
            {
                let mut plan = plan.clone();
                if let Some(operation) = op {
                    if custom(operation, n.recipe) {
                        plan.declared = Some(operation.into());
                    }
                }
                if let Some(site) = reference {
                    plan.subject = site;
                    plan.revised = true;
                }
                if plan.declared.is_none() {
                    note(
                        turn,
                        K::Lead,
                        "Choose a use",
                        format!(
                            "I'll keep the {} here. Which do you want to try: {}?",
                            tool.name,
                            tool.declared.join(" or ").to_lowercase()
                        ),
                        source,
                    );
                    state.practical.pending = Some(plan);
                } else if performing {
                    finish(state, n, sources, tool, plan, source, turn);
                } else {
                    let action = plan.declared.as_deref().unwrap_or_default();
                    let reply = if let Some(comparison) = plan
                        .comparison
                        .filter(|_| n.recipe.initial_setup() && plan.revised)
                    {
                        format!("I'll keep the {} at the {} to {}. We'll compare {}.{} Give me the cue when you're ready.", tool.name, plan.subject, action.to_lowercase(), comparison.settings(), comparison.focus())
                    } else if plan.revised {
                        format!("I'll keep the {} at the {} for “{action}”. Give me the cue when you're ready. We're checking that position alone.",tool.name,plan.subject)
                    } else {
                        format!("I can help try “{action}” with the {}. Where in {here} should I make the observation?",tool.name)
                    };
                    state.practical.pending = Some(plan);
                    note(turn, K::Agreed, "Trial agreed", reply, source);
                }
                return true;
            }
        }
    }
    let [tool] = named.as_slice() else {
        return false;
    };
    if !tool.declared.iter().any(|op| custom(op, n.recipe)) {
        return false;
    }
    let proposed = operation(&input, tool).filter(|op| custom(op, n.recipe));
    let opening_comparison = initial_comparison(&input, n.recipe);
    let using_tool = starts(&input, &["i", "use"])
        || starts(&input, &["i", "try"])
        || starts(&input, &["we", "use"]);
    if !borrowing
        && proposed.is_none()
        && opening_comparison.is_none()
        && !using_tool
        && !(request && (any(&input, "use help hold work try test available") || personal))
    {
        return false;
    }
    if !borrowing && proposed.is_none() && using_tool && !question {
        note(
            turn,
            K::Setback,
            "Operation unverified",
            format!(
                "I know the {} can {}. I can't establish that it will do what you describe.",
                tool.name,
                tool.declared.join(" or ").to_lowercase()
            ),
            source,
        );
        return true;
    }
    if !borrowing
        && question
        && input
            .first()
            .is_some_and(|w| matches!(w.as_str(), "who" | "why" | "where" | "what" | "how"))
        && !contains(&input, "what if")
        && !any(&input, "about trying suggest propose")
    {
        if proposed.is_some() || any(&input, "use uses capable affordance") {
            note(
                turn,
                K::Lead,
                "Available uses",
                format!(
                    "Here the {} can {}. We haven't established a result just by discussing it.",
                    tool.name,
                    tool.declared.join(" or ").to_lowercase()
                ),
                source,
            );
            return true;
        }
        return false;
    }
    if negated(&input, n.recipe) && !question {
        return false;
    }
    if !request && !personal && !input.first().is_some_and(|w| w == "i" || w == "we") {
        return false;
    }
    let keeper = tool
        .keeper
        .and_then(|r| origin.accepted.characters.get(r.index()))
        .map(|a| a.name.as_str());
    let held = state
        .custody
        .iter()
        .find(|c| c.display_name.eq_ignore_ascii_case(&tool.name) && c.quantity > 0);
    if let Some(owner) = keeper
        .filter(|owner| *owner != n.speaker_name && held.is_none_or(|c| c.holder_id != n.player))
    {
        note(
            turn,
            K::Setback,
            "Keeper's decision",
            due(owner, tool),
            source,
        );
        return true;
    }
    let reference = reference(&input, tool, sources, n.recipe);
    let plan = Plan {
        tool: tool.name.clone(),
        subject: reference.clone().unwrap_or_else(|| here.into()),
        method: Method::Declared,
        declared: proposed.map(str::to_owned),
        destination: None,
        location: n.location.into(),
        operator: n.listener.into(),
        audience: n.social.audience.clone(),
        approved: true,
        revised: reference.is_some(),
        source,
        partner: None,
        support: None,
        comparison: opening_comparison,
        observer: None,
    };
    if borrowing || proposed.is_none() {
        let keeper_held = keeper.is_some() && held.is_none_or(|c| c.holder_id != n.player);
        let permissions = if keeper_held {
            format!(
                "I need the {} to stay here. I'll hold it for you at {here}.",
                tool.name
            )
        } else {
            format!("We can try the {} here at {here}.", tool.name)
        };
        let uses = tool.declared.join(" or ").to_lowercase();
        let reply = if let Some(comparison) = opening_comparison {
            format!("{permissions} We can keep the {} as our reference and compare {}. Should I use the {} to {uses}?", plan.subject, comparison.settings(), tool.name)
        } else {
            format!("{permissions} We can {uses}. Which use do you want to try, and where?")
        };
        state.practical.pending = Some(plan);
        note(
            turn,
            if borrowing && keeper_held {
                K::Declined
            } else {
                K::Lead
            },
            if borrowing {
                "Use offered in place"
            } else {
                "Available uses"
            },
            reply,
            source,
        );
        return true;
    }
    if !request
        && !personal
        && !states_intention(&input)
        && !future_or_conditional(&input)
        && plan.revised
        && (keeper.is_none() || held.is_some_and(|c| c.holder_id == n.player))
    {
        finish(state, n, sources, tool, plan, source, turn);
        return true;
    }
    let op = proposed.unwrap();
    let reply = if let Some(comparison) = opening_comparison {
        format!(
            "I'll use the {} to {} at {}. We'll compare {}.{} Give me the cue when you're ready.",
            tool.name,
            op.to_lowercase(),
            plan.subject,
            comparison.settings(),
            comparison.focus()
        )
    } else if let Some(site) = reference {
        format!("I'll work the {} with you at the {site}. We can try “{op}” there; I can answer for that position alone. Give me the cue when you're ready.",tool.name)
    } else {
        format!("I can work the {} with you to try “{op}”. Where in {here} can we both check what happens?",tool.name)
    };
    state.practical.pending = Some(plan);
    note(turn, K::Proposed, "Supervised trial offered", reply, source);
    true
}
