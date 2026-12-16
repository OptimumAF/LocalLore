//! An attempted signal, its return convention and a certified finding are separate events.
use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Channel {
    Sight,
    Sound,
}

#[derive(Clone, PartialEq, Eq, Debug, Serialize)]
pub struct Signal {
    pub method: String,
    pub channel: Channel,
    pub observation: String,
    pub uncertainty: String,
    pub source: u64,
    pub next: String,
    pub contact: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub briefing: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub briefing_source: Option<u64>,
}

impl Channel {
    fn read(input: &[String]) -> Option<Self> {
        if any(input, "tap taps tapping knock knocking knocks rap raps thump thumps drum drumming rhythm vibrations vibration ringing") {
            return Some(Self::Sound);
        }
        if any(input, "shadow shadows silhouette silhouettes finger fingers gesture gestures wave waving flash flashes flashing flicker flickers palm palms fist fists outline silhouettes blink blinking glint reflection") {
            return Some(Self::Sight);
        }
        None
    }
    fn description(self, input: &[String]) -> &'static str {
        match self {
            Self::Sound => "the tapping pattern",
            Self::Sight if any(input, "finger fingers") && any(input, "two 2 pair") => {
                "the two raised fingers"
            }
            Self::Sight if any(input, "shadow shadows silhouette silhouettes") => "the outline",
            Self::Sight
                if any(
                    input,
                    "flash flashes flashing blink blinking glint flicker reflection",
                ) =>
            {
                "the change in light"
            }
            Self::Sight => "the gesture",
        }
    }
    fn supports(self, facts: &[String]) -> bool {
        match self {
            Self::Sight => any(
                facts,
                "sees see visible sight seeable overlooks window pane hatch opening sightline",
            ),
            Self::Sound => any(
                facts,
                "window pane wall pipe door hatch rail bell hears hear listening audible",
            ),
        }
    }
}

fn receiver_name(facts: &[String]) -> Option<&'static str> {
    [
        "clerk",
        "receiver",
        "attendant",
        "operator",
        "porter",
        "listener",
        "guard",
        "watcher",
    ]
    .into_iter()
    .find(|n| has(facts, n))
}
fn briefing_request(input: &[String], receiver: &str) -> bool {
    // Thinking aloud to the keeper about what a recipient might do doesn't brief them.
    let line = input.join(" ");
    let receiver_addressed = [
        "ask",
        "tell",
        "brief",
        "instruct",
        "teach",
        "show",
        "explain",
        "agree with",
        "arrange with",
        "agree a code with",
        "call to",
    ]
    .iter()
    .any(|verb| {
        [
            format!("{verb} the {receiver}"),
            format!("{verb} the window {receiver}"),
            format!("{verb} our {receiver}"),
            format!("{verb} {receiver}"),
        ]
        .iter()
        .any(|p| phrase(input, p))
    }) || ["to", "with"]
        .iter()
        .any(|prep| line.contains(&format!("{prep} the {receiver}")))
        && any(input, "explain arrange agree teach demonstrate");
    receiver_addressed && !any(input, "might imagine suppose wish later tomorrow")
        && (any(input, "answer echo repeat mirror copy reply return back after once signal show raise tap knock flash fold")
            || phrase(input, "in response"))
}
fn physical_turn(input: &[String], text: &str) -> bool {
    if hypothetical(input, text)
        || reported_speech(input)
        || !affirmative(input)
        || any(
            input,
            "promise plan propose intend suggest would could will ll",
        )
    {
        return false;
    }
    first_person(input)
        || any(input, "i we")
        || input.first().is_some_and(|w| {
            matches!(
                w.as_str(),
                "start" | "turn" | "try" | "tap" | "raise" | "repeat" | "use"
            )
        })
}
fn timed(input: &[String], f: &FollowOn) -> bool {
    has_object(input, &f.object) || any(input, "timed interval countdown grain grains timing timer")
}
fn actual_ability(input: &[String], ability: &str) -> bool {
    let name = words(ability).collect::<Vec<_>>();
    if name.is_empty() {
        return false;
    }
    let name = name.join(" ");
    [
        "i",
        "we",
        "use",
        "using",
        "apply",
        "perform",
        "record with",
        "certify with",
        "mark it with",
        "mark with",
    ]
    .iter()
    .any(|verb| phrase(input, &format!("{verb} {name}")))
}
fn object_or_verb(input: &[String], i: usize) -> bool {
    // Only these actions can create the cue without the similarly named tool.
    // A named or possessed instrument still needs to exist in the room.
    if !matches!(input[i].as_str(), "drum" | "mirror" | "whistle" | "screen") {
        return true;
    }
    let before = i
        .checked_sub(1)
        .and_then(|j| input.get(j))
        .map(String::as_str);
    if matches!(
        before,
        Some(
            "a" | "an"
                | "the"
                | "my"
                | "your"
                | "this"
                | "that"
                | "their"
                | "our"
                | "his"
                | "her"
                | "with"
                | "using"
                | "use"
                | "on"
        )
    ) {
        return true;
    }
    let after = input.get(i + 1).map(String::as_str);
    !matches!(before, None | Some("i" | "we" | "then" | "and" | "to"))
        && !matches!(
            after,
            Some("once" | "twice" | "three" | "softly" | "against" | "on" | "back" | "with")
        )
}

fn named_medium(t: &[String]) -> (bool, bool) {
    let audible = any(t, "sound heard hearing audible acoustic tap taps tapping knock knocks knocking beat beats rhythm vibration vibrations ringing whistle") || phrase(t,"spoken reply");
    let visible = any(t, "sight visible visual shadow shadows silhouette silhouettes finger fingers signaled gesture gestures flash flashes light blink outline reflected");
    (audible, visible)
}

fn starts_new_trial(t: &[String], f: &FollowOn) -> bool {
    // Certifying what was already heard is distinct from sending another signal.
    let starts_clock =
        has_object(t, &f.object) && any(t, "start restart flip turn invert run begin");
    starts_clock
        || [
            "i tap",
            "we tap",
            "i knock",
            "i drum",
            "i raise",
            "i cast",
            "i flash",
            "i show",
            "i signal",
            "i send",
            "i whistle",
            "i repeat",
        ]
        .iter()
        .any(|p| phrase(t, p))
}
fn requested_tool_is_missing(t: &[String], facts: &[String], contextual: bool) -> Option<String> {
    [
        "mirror",
        "torch",
        "lantern",
        "flashlight",
        "laser",
        "whistle",
        "transmitter",
        "radio",
        "drum",
        "lamp",
        "prism",
        "rope",
        "pipe",
        "rail",
        "cable",
        "curtain",
        "screen",
    ]
    .iter()
    .find(|item| {
        !has(facts, item)
            && t.iter()
                .enumerate()
                .any(|(i, w)| w == **item && (!contextual || object_or_verb(t, i)))
    })
    .map(|s| s.to_string())
}
fn recipient_convention(text: &str) -> String {
    let line = text.trim().trim_end_matches(['.', '!', '?']);
    format!("“{line}”")
}
pub(super) fn resolve(
    m: &Meeting<'_>,
    f: &mut FollowOn,
    state: &mut CreatorState,
    text: &str,
    turn: &mut GameplayTurn,
) -> bool {
    if !m.present
        || (!matches!(f.loan, Loan::Carried | Loan::Together) && f.finding_source.is_none())
        || f.breach.is_some()
    {
        return false;
    }
    let t = words(text).collect::<Vec<_>>();
    let mentions = |s: &str| any(&t, s);
    let prior = f.signal.as_ref();
    let refers=mentions("signal reply pattern arrangement convention code repeat again observation finding contact countercheck") || phrase(&t,&m.course.ability) && mentions("this that it what");
    let contextual = m.recipe.contextual_signal_tools();
    let (audible, visible) = named_medium(&t);
    let explicit = if contextual && audible && !visible {
        Some(Channel::Sound)
    } else if contextual && visible && !audible {
        Some(Channel::Sight)
    } else {
        Channel::read(&t)
    };
    let channel = explicit.or_else(|| {
        if refers {
            prior.map(|s| s.channel)
        } else {
            None
        }
    });
    let Some(channel) = channel else {
        if mentions("signal")
            && mentions("send make use give run try attempt")
            && !hypothetical(&t, text)
        {
            receipt(
                turn,
                K::Lead,
                "Signal needs clarification",
                "What should the receiver see or hear when you send the signal?",
                m.source,
                None,
            );
            return true;
        }
        return false;
    };
    let method_context=timed(&t,f) || mentions("signal watch listen reply answer return compare match response signal receiver clerk echo code") || refers;
    if !method_context {
        return false;
    }
    let rule = m.rule;
    let places = m
        .engine
        .seed
        .initial_world
        .as_ref()
        .map(|o| &o.accepted.locations);
    let place = places
        .into_iter()
        .flatten()
        .find(|l| l.name.eq_ignore_ascii_case(&rule.place));
    let facts = words(
        &[
            rule.problem.as_str(),
            rule.evidence.as_str(),
            rule.limit.as_str(),
            place.map_or("", |p| p.description.as_str()),
        ]
        .join(" "),
    )
    .collect::<Vec<_>>();
    let receiver = receiver_name(&facts);
    let saved = prior.filter(|s| s.channel == channel);
    let source = m.source;
    let mut signal = Signal {
        method: text.to_owned(),
        channel,
        observation: String::new(),
        uncertainty: String::new(),
        source,
        next: String::new(),
        contact: false,
        briefing: saved.and_then(|s| s.briefing.clone()),
        briefing_source: saved.and_then(|s| s.briefing_source),
    };
    let addressed = receiver.is_some_and(|r| briefing_request(&t, r));
    let supported = channel.supports(&facts);
    let participating = physical_turn(&t, text);
    let ability = participating && actual_ability(&t, &m.course.ability);
    if !addressed
        && !participating
        && !refers
        && !mentions("could can what how would propose suggested suggest plan")
    {
        return false;
    }
    if f.finding_source.is_some() && (participating || addressed) {
        receipt(
            turn,
            K::Lead,
            "Assignment already measured",
            &format!(
                "That run is already recorded. {} {}",
                f.finding.as_deref().unwrap_or(""),
                f.next
            ),
            source,
            None,
        );
        linked(turn, m.speaker, m.basis(f.finding_source));
        return true;
    }
    if f.loan == Loan::Together && !m.audience.contains(&m.keeper) {
        receipt(
            turn,
            K::Setback,
            "Keeper needed",
            &format!(
                "{} is keeping the {}. Bring them into the run.",
                f.keeper, f.object
            ),
            source,
            None,
        );
        return true;
    }
    let refers_to_saved = ability && saved.is_some_and(|s| s.contact)
        || saved.is_some() && mentions("again repeat arrangement agreed run retry");
    if participating && !addressed && !timed(&t, f) && !refers_to_saved {
        receipt(
            turn,
            K::Lead,
            "Signal needs clarification",
            &format!(
                "Do you want to try {} on its own, or time the return with the {}?",
                channel.description(&t),
                f.object
            ),
            source,
            None,
        );
        return true;
    }
    // A diagnostic question does not replace an observed result or the player's draft method.
    if !addressed && !participating {
        let reply = if let Some(previous) = saved.filter(|s| m.basis(Some(s.source)).is_some()) {
            format!(
                "{} {} {}",
                previous.observation, previous.uncertainty, previous.next
            )
        } else if supported {
            format!("I could check {} from this side. How will the far side know what to send back before the {} finishes?",channel.description(&t),f.object)
        } else {
            "We haven't established a path for that signal to the other side. Where would someone receive it?".into()
        };
        receipt(turn, K::Proposed, "Signal proposed", &reply, source, None);
        if let Some(old) = saved {
            linked(turn, m.speaker, m.basis(Some(old.source)));
        }
        return true;
    }
    // A new medium is another trial, never an alternate description of a
    // verified result. Do not let "certify the sound" manufacture a sound.
    let recording_prior = contextual && ability && !starts_new_trial(&t, f);
    if recording_prior && (audible && visible || !saved.is_some_and(|s| s.contact)) {
        let question = if audible && visible {
            "Which return do you want to enter: the one heard or the one seen?"
        } else {
            "Which observed return do you want to enter? We have no confirmed contact from that channel."
        };
        receipt(
            turn,
            K::Lead,
            "Signal needs clarification",
            question,
            source,
            None,
        );
        return true;
    }
    let missing_tool = requested_tool_is_missing(&t, &facts, contextual);
    let beyond = mentions("beyond vessel offshore")
        && mentions("fog mist distance distant")
        && any(&facts, "fog mist obscured");
    if let Some(tool) = missing_tool {
        signal.observation = format!(
            "There isn't a {tool} listed at {}. We haven't sent anything with it.",
            rule.place
        );
        signal.next = "Use something within reach, or bring the missing equipment here.".into();
    } else if beyond || !supported {
        signal.observation = if beyond {
            "The far end disappears in the fog. From here you can't distinguish a reply.".into()
        } else {
            "From here you can't establish that this signal reaches anyone on the other side."
                .into()
        };
        signal.next = "Find a closer receiver or change how you carry the signal.".into();
    } else if addressed {
        let receiver = receiver.unwrap_or("receiver");
        signal.briefing = Some(text.to_owned());
        signal.briefing_source = Some(source);
        signal.observation=format!("At the receiving point the {receiver} agrees to give the reply you described. The timing run hasn't started.");
        signal.next = format!("Run the {} and watch for the agreed response.", f.object);
        receipt(
            turn,
            K::Agreed,
            "Signal arrangement",
            &signal.observation,
            source,
            None,
        );
        if let Some(effect) = turn.effects.last_mut() {
            effect.detail = format!(
                "{} Return convention: {}",
                signal.observation,
                recipient_convention(text)
            );
        }
        f.next = signal.next.clone();
        f.signal = Some(signal);
        return true;
    } else if ability
        && saved.is_some_and(|s| s.contact)
        && (recording_prior || Channel::read(&t).is_none())
    {
        let observed = saved.unwrap();
        signal = observed.clone();
        signal.source = source;
    } else {
        let observer = if f.loan == Loan::Together {
            format!("{} starts the {} beside you.", f.keeper, f.object)
        } else {
            format!("You start the {}.", f.object)
        };
        let convention = signal.briefing.as_ref();
        let teller = receiver.unwrap_or("receiver");
        let means = channel.description(&t);
        signal.observation=match (channel,convention) {
            (Channel::Sight,None)=>format!("{observer} You can make out {means} on your side. The interval ends without a distinct answering shape from the far side."),
            (Channel::Sound,None)=>format!("{observer} You feel the pattern strike the surface. As the interval ends, you hear no separately timed return."),
            (Channel::Sight,Some(_))=>format!("{observer} You show {means}. A figure at the receiving point gives the agreed sign before time runs out. You can distinguish the answering motion from your own."),
            (Channel::Sound,Some(_))=>format!("{observer} You finish the tapping pattern and lift your hand clear. The agreed taps come from the other side during the interval.")
        };
        signal.contact = convention.is_some();
        signal.next = if signal.contact {
            format!(
                "Decide whether to enter the timed contact with {} or seek stronger proof.",
                m.course.ability
            )
        } else {
            format!(
                "Arrange a return sign with the {teller}, or choose a different way to reach them."
            )
        };
    }
    signal.uncertainty = if signal.contact {
        "The answer establishes contact at the receiving point. The identity or business of anyone farther away remains open.".into()
    } else {
        "There is no confirmed return from a receiver.".into()
    };
    let observation = format!("{} {}", signal.observation, signal.uncertainty);
    let basis = signal.briefing_source;
    if ability && signal.contact {
        if !state
            .stats
            .iter()
            .any(|s| s.id == m.course.effort_stat && s.value > s.min)
        {
            receipt(
                turn,
                K::Setback,
                "More effort needed",
                "The observation stands. You need more effort to certify the check.",
                source,
                None,
            );
            return true;
        }
        let consequence = if f.loan == Loan::Together {
            &rule.supervised_result
        } else {
            &rule.independent_result
        };
        let finding = format!("{observation} {} {consequence}", rule.limit);
        f.approach = Some(format!(
            "{} Agreement: {}",
            signal.method,
            signal.briefing.as_deref().unwrap_or("")
        ));
        if m.record_finding(state, f, turn, finding, "Signal recorded")
            .is_none()
        {
            return false;
        }
        signal.next = f.next.clone();
    } else {
        f.next = signal.next.clone();
        receipt(
            turn,
            K::Performed,
            "Signal observed",
            &format!("{observation} {}", signal.next),
            source,
            f.agreement,
        );
        if let Some(effect) = turn.effects.last_mut() {
            effect.detail = format!("Method: “{text}” {observation}");
        }
    }
    linked(turn, m.speaker, m.basis(basis));
    f.signal = Some(signal);
    true
}
