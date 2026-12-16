use super::*;

pub(in crate::engine) const OFFER: &str = "View check discussed";
pub(in crate::engine) const RELOCATE: &str = "Observer move discussed";
pub(in crate::engine) const ALTERNATIVE: &str = "Observer suggests another spot";
pub(in crate::engine) const ALTERNATIVE_PAUSED: &str = "Observer alternative paused";
pub(in crate::engine) const ATTEMPT: &str = "View checked from position";
pub(in crate::engine) const PAUSED: &str = "View check paused";
pub(in crate::engine) const WAIT_FOR_WITNESS: &str = "Observer check awaits witness";
pub(in crate::engine) const WAIT_FOR_EVENT: &str = "Observer check awaits scene event";
pub(in crate::engine) const DROP_EVENT: &str = "Observer timing condition dropped";
pub(in crate::engine) const WITNESS_READINESS: &str = "Observer witness readiness";
pub(in crate::engine) const ACCOUNT: &str = "Account of the view check";

fn check_question(command: &str) -> Option<(Vec<String>, Vec<String>)> {
    let command = command.trim().strip_suffix('?')?;
    let (preface, question) = command.rsplit_once(['.', '\n']).unwrap_or(("", command));
    let preface = preface.trim().to_lowercase().replace('’', "'");
    if !preface.is_empty()
        && (preface.contains(" and ")
            || !["i'll stay ", "i will stay ", "i'm staying ", "i stay "]
                .iter()
                .any(|lead| preface.starts_with(lead)))
    {
        return None;
    }
    let question: Vec<_> = words(question).collect();
    let [modal, you, rest @ ..] = question.as_slice() else {
        return None;
    };
    if !matches!(modal.as_str(), "can" | "could" | "would" | "will") || you != "you" {
        return None;
    }
    let phrases: &[&[&str]] = &[
        &["check"],
        &["look", "at"],
        &["take", "a", "look", "at"],
        &["look", "for"],
        &["try", "to", "read"],
        &["try", "to", "see"],
    ];
    let lead = phrases.iter().find(|phrase| starts(rest, phrase))?;
    let rest = &rest[lead.len()..];
    let relation = rest
        .iter()
        .position(|word| matches!(word.as_str(), "from" | "while" | "before" | "and"))
        .unwrap_or(rest.len());
    if rest.get(relation).is_none_or(|word| word != "from") {
        return None;
    }
    let detail = &rest[..relation];
    let detail = [
        &["whether", "you", "can", "see"][..],
        &["if", "you", "can", "see"],
        &["whether", "you", "can", "read"],
        &["if", "you", "can", "read"],
    ]
    .into_iter()
    .find_map(|lead| starts(detail, lead).then(|| &detail[lead.len()..]))
    .unwrap_or(detail);
    if detail.is_empty()
        || detail.len() > 10
        || detail.iter().any(|word| {
            matches!(
                word.as_str(),
                "never" | "not" | "unless" | "if" | "whether" | "or" | "pretend"
            )
        })
    {
        return None;
    }
    let context = &rest[relation + 1..];
    let end = context
        .iter()
        .position(|word| matches!(word.as_str(), "before" | "while" | "and" | "so"))
        .unwrap_or(context.len());
    let from = &context[..end];
    if from.is_empty()
        || starts(&context[end..], &["and"]) && !starts(&context[end..], &["and", "tell", "me"])
    {
        return None;
    }
    let subject = detail
        .iter()
        .map(|word| match word.as_str() {
            "my" => "your".into(),
            "your" => "my".into(),
            "me" => "you".into(),
            word => word.to_owned(),
        })
        .collect();
    Some((subject, from.to_vec()))
}

fn directed_check(command: &str) -> Option<(Vec<String>, Vec<String>)> {
    if command.contains(['"', '“', '”', ';']) {
        return None;
    }
    let command = command.trim_end_matches(['.', '?', '!']).trim();
    let (preface, clause) = command.rsplit_once(['.', '\n']).unwrap_or(("", command));
    let preface = preface.trim().to_lowercase().replace('’', "'");
    if !preface.is_empty()
        && (preface.contains(" and ")
            || !["i'll stay ", "i will stay ", "i stay "]
                .iter()
                .any(|prefix| preface.starts_with(prefix)))
    {
        return None;
    }
    let terms: Vec<_> = words(clause).collect();
    let terms = match terms.as_slice() {
        [modal, you, rest @ ..]
            if matches!(modal.as_str(), "can" | "could" | "would" | "will") && you == "you" =>
        {
            rest
        }
        [please, rest @ ..] if please == "please" => rest,
        rest => rest,
    };
    let (hold, action) = if terms
        .first()
        .is_some_and(|verb| matches!(verb.as_str(), "stay" | "remain" | "keep"))
    {
        let boundary = terms.iter().position(|word| word == "and")?;
        let position = &terms[1..boundary];
        let position = if starts(position, &["your", "seat"])
            || starts(position, &["your", "place"])
        {
            &position[..0]
        } else {
            match position {
                [link, rest @ ..] if matches!(link.as_str(), "at" | "in" | "by" | "beside") => rest,
                rest if starts(rest, &["where", "you", "are"])
                    || starts(rest, &["there"])
                    || starts(rest, &["here"]) =>
                {
                    rest
                }
                _ => return None,
            }
        };
        let hold = if position.is_empty() {
            vec!["there".into()]
        } else {
            position.to_vec()
        };
        (Some(hold), &terms[boundary + 1..])
    } else {
        (None, terms)
    };
    let actions: &[&[&str]] = &[
        &["check"],
        &["look", "at"],
        &["look", "for"],
        &["take", "a", "look", "at"],
        &["see", "if", "you", "can", "make", "out"],
        &["try", "to", "read"],
        &["try", "to", "see"],
        &["try", "to", "make", "out"],
        &["make", "out"],
        &["inspect"],
        &["read"],
    ];
    let lead = actions.iter().find(|lead| starts(action, lead))?;
    let target = &action[lead.len()..];
    let end = target
        .iter()
        .position(|word| matches!(word.as_str(), "from" | "while" | "before" | "and" | "now"))
        .unwrap_or(target.len());
    let mut subject = &target[..end];
    let tests: &[&[&str]] = &[
        &["whether", "you", "can", "see"],
        &["if", "you", "can", "see"],
        &["whether", "you", "can", "read"],
        &["if", "you", "can", "read"],
        &["whether", "you", "can", "make", "out"],
        &["if", "you", "can", "make", "out"],
    ];
    let visual_test = tests.iter().find(|prefix| starts(subject, prefix));
    if let Some(prefix) = visual_test {
        subject = &subject[prefix.len()..];
    }
    if subject.is_empty()
        || subject.len() > 12
        || subject.iter().any(|word| {
            matches!(
                word.as_str(),
                "if" | "whether" | "never" | "not" | "unless" | "pretend" | "or"
            )
        })
    {
        return None;
    }
    let tail = &target[end..];
    if starts(tail, &["and"]) && !starts(tail, &["and", "tell", "me"]) {
        return None;
    }
    let source = if starts(tail, &["from"]) {
        let place: Vec<_> = tail[1..]
            .iter()
            .take_while(|word| !matches!(word.as_str(), "while" | "before" | "and" | "now" | "so"))
            .cloned()
            .collect();
        if place.is_empty() {
            return None;
        }
        if starts(&place, &["there"]) {
            hold.unwrap_or(place)
        } else {
            place
        }
    } else if let Some(place) = hold {
        place
    } else if visual_test.is_some() || *lead != ["check"] && starts(tail, &["while", "i"]) {
        vec!["there".into()]
    } else {
        return None;
    };
    let subject = subject
        .iter()
        .map(|word| match word.as_str() {
            "my" => "your".into(),
            "your" => "my".into(),
            "me" => "you".into(),
            word => word.to_owned(),
        })
        .collect();
    Some((subject, source))
}

#[derive(Debug, PartialEq, Eq)]
struct RelocatedCheck {
    subject: String,
    destination: Vec<String>,
    other_view: Option<Vec<String>>,
}

fn relative_view(place: &[String]) -> bool {
    [&["there"][..], &["here"], &["where", "you", "are"]]
        .iter()
        .any(|lead| starts(place, lead))
}

fn moving_observer(command: &str) -> Option<RelocatedCheck> {
    if command.contains(['"', '“', '”', ';']) {
        return None;
    }
    let command = command.trim().trim_end_matches(['.', '?', '!']);
    let command = if let Some((condition, next)) = command.split_once(',') {
        let condition = condition.trim().to_lowercase().replace('’', "'");
        if ![
            "only if it would help",
            "if it helps",
            "if you’re willing",
            "if you're willing",
            "if you don't mind",
            "if you can",
        ]
        .contains(&condition.as_str())
        {
            return None;
        }
        next.trim()
    } else {
        command
    };
    let terms: Vec<_> = words(command).collect();
    let action = match terms.as_slice() {
        [modal, you, rest @ ..]
            if matches!(modal.as_str(), "can" | "could" | "would" | "will") && you == "you" =>
        {
            rest
        }
        [please, rest @ ..] if please == "please" => rest,
        rest => rest,
    };
    let split = action.iter().position(|word| word == "and")?;
    let movement = &action[..split];
    let verbs: &[&[&str]] = &[
        &["move"],
        &["walk"],
        &["step"],
        &["go"],
        &["head"],
        &["cross"],
        &["take", "a", "step"],
        &["switch", "to"],
    ];
    let verb = verbs.iter().find(|lead| starts(movement, lead))?;
    let mut rest = &movement[verb.len()..];
    if rest
        .first()
        .is_some_and(|word| matches!(word.as_str(), "over" | "across" | "back"))
    {
        rest = &rest[1..];
    }
    let destination = match rest {
        [] => Vec::new(),
        [aside] if aside == "aside" => Vec::new(),
        [link, place @ ..] if matches!(link.as_str(), "to" | "by" | "beside" | "near") => {
            place.to_vec()
        }
        place if *verb == ["switch", "to"] => place.to_vec(),
        _ => return None,
    };
    let mut body = action[split + 1..].join(" ");
    if let Some(rest) = body
        .strip_prefix("see whether ")
        .or_else(|| body.strip_prefix("see if "))
    {
        body = format!("check whether {rest}");
    }
    if !words(&body).any(|word| word == "from") {
        body.push_str(" from there");
    }
    let (subject, from) = directed_check(&body)?;
    let other_view = (!destination.is_empty()
        && !relative_view(&from)
        && anchor_terms(&destination) != anchor_terms(&from))
    .then(|| from.clone());
    let destination = if destination.is_empty() && !relative_view(&from) {
        from
    } else {
        destination
    };
    Some(RelocatedCheck {
        subject: subject.join(" "),
        destination,
        other_view,
    })
}

fn anchor_terms(place: &[String]) -> &[String] {
    if place
        .first()
        .is_some_and(|word| matches!(word.as_str(), "the" | "a" | "an"))
    {
        &place[1..]
    } else {
        place
    }
}

fn offer(
    title: &'static str,
    subject: String,
    line: String,
    decline: String,
    basis: Option<u64>,
) -> PositionChoice {
    let mut choice = PositionChoice::lead(title, line, basis);
    choice.options[0].1 = true;
    choice.options.push((decline, false));
    choice.view_check = Some(ViewCheck {
        subject,
        performed: false,
        hold_after_agreement: false,
        prerequisite: None,
        scene_condition: None,
    });
    choice
}

fn confirms_move(command: &str, destination: &str) -> bool {
    if command.contains(['?', '"', '“', '”', ';']) {
        return false;
    }
    let input: Vec<_> = words(command).collect();
    let introductions: &[&[&str]] = &[&["go", "ahead", "and"], &["please"], &["now"]];
    let input = introductions
        .iter()
        .find_map(|lead| starts(&input, lead).then(|| &input[lead.len()..]))
        .unwrap_or(&input);
    let [verb, tail @ ..] = input else {
        return false;
    };
    if !matches!(
        verb.as_str(),
        "move" | "step" | "walk" | "come" | "go" | "head"
    ) {
        return false;
    }
    let tail = if starts(tail, &["over"]) {
        &tail[1..]
    } else {
        tail
    };
    let [relation, place @ ..] = tail else {
        return false;
    };
    if !matches!(relation.as_str(), "to" | "near" | "beside" | "by") {
        return false;
    }
    let place = if place
        .last()
        .is_some_and(|word| word == "now" || word == "please")
    {
        &place[..place.len() - 1]
    } else {
        place
    };
    let anchor = words(destination).collect::<Vec<_>>();
    anchor_terms(place) == anchor_terms(&anchor)
}

fn confirms_destination(command: &str, destination: &str) -> bool {
    if command.contains(['?', '"', '“', '”', ';', '\n']) {
        return false;
    }
    let input: Vec<_> = words(command).collect();
    let place: Vec<_> = words(destination).collect();
    let noun = anchor_terms(&place);
    let input = [&["by"][..], &["beside"], &["at"]]
        .iter()
        .find_map(|lead| starts(&input, lead).then(|| &input[lead.len()..]))
        .unwrap_or(&input);
    let input = anchor_terms(input);
    if !input.starts_with(noun) {
        return false;
    }
    let response = &input[noun.len()..];
    [
        &["is", "fine"][..],
        &["works"],
        &["works", "for", "me"],
        &["sounds", "good"],
        &["is", "enough"],
    ]
    .iter()
    .any(|answer| response.len() == answer.len() && starts(response, answer))
}

fn reply_words(text: &str) -> Option<Vec<String>> {
    (!text.contains(['?', '"', '“', '”', ';', '\n'])).then(|| words(text).collect())
}

fn exact_reply(input: &[String], choices: &[&[&str]]) -> bool {
    choices
        .iter()
        .any(|choice| input.len() == choice.len() && starts(input, choice))
}

fn accepts_observer_alternative(command: &str, destination: &str) -> bool {
    let Some(terms) = reply_words(command) else {
        return false;
    };
    let brief: &[&[&str]] = &[
        &["yes"],
        &["okay"],
        &["sure"],
        &["that", "works"],
        &["that", "works", "for", "me"],
        &["that", "sounds", "good"],
        &["that", "s", "fine"],
        &["let", "s", "use", "your", "spot"],
        &["let", "s", "try", "that"],
        &["let", "s", "use", "that", "spot"],
    ];
    if exact_reply(&terms, brief) || confirms_destination(command, destination) {
        return true;
    }
    let [affirmation, place @ ..] = terms.as_slice() else {
        return false;
    };
    if !matches!(affirmation.as_str(), "yes" | "yeah" | "okay" | "sure") {
        return false;
    }
    let place = if place
        .first()
        .is_some_and(|term| matches!(term.as_str(), "by" | "at" | "beside"))
    {
        &place[1..]
    } else {
        place
    };
    anchor_terms(place) == anchor_terms(&words(destination).collect::<Vec<_>>())
}

fn briefly_puts_off_alternative(command: &str) -> bool {
    let Some(terms) = reply_words(command) else {
        return false;
    };
    exact_reply(
        &terms,
        &[
            &["not", "yet"],
            &["later"],
            &["maybe", "later"],
            &["hold", "off"],
            &["let", "s", "wait"],
        ],
    )
}

fn accepts_and_delays(command: &str, destination: &str, target: &str) -> bool {
    if command.contains(['?', '"', '“', '”']) {
        return false;
    }
    let lower = command.to_ascii_lowercase();
    let split = lower
        .find(" but ")
        .map(|i| (&command[..i], &command[i + 5..]))
        .or_else(|| command.split_once(['.', '\n', ';']));
    let Some((left, right)) = split else {
        return false;
    };
    let left = left.trim().trim_end_matches(',');
    let right = right.trim();
    let acceptance = |line: &str| {
        accepts_observer_alternative(line, destination)
            || words(line).eq(["your", "spot", "works"].into_iter().map(String::from))
            || words(line).eq(["the", "spot", "you", "suggested", "works"]
                .into_iter()
                .map(String::from))
    };
    let wait = |line: &str| {
        let terms = words(line).collect::<Vec<_>>();
        let wait_for_a_cue: &[&[&str]] = &[
            &["stay", "here", "until", "i", "give", "you", "the", "word"],
            &["wait", "until", "i", "say", "go"],
            &["wait", "until", "i", "ask"],
            &["hold", "off", "until", "i", "say", "go"],
            &["wait", "for", "my", "cue"],
        ];
        if exact_reply(&terms, wait_for_a_cue) {
            return true;
        }
        if terms.iter().any(|word| {
            matches!(
                word.as_str(),
                "until" | "after" | "before" | "if" | "unless"
            )
        }) {
            return false;
        }
        let ordinary_wait: &[&[&str]] = &[
            &["wait", "a", "moment"],
            &["give", "me", "a", "minute"],
            &["give", "me", "a", "moment"],
            &["please", "wait"],
            &["wait", "for", "now"],
            &["not", "right", "now"],
            &["hold", "off", "for", "now"],
            &["hold", "off", "on", "the", "check", "for", "now"],
            &["hold", "off", "on", "checking", "for", "now"],
        ];
        briefly_puts_off_alternative(line)
            || exact_reply(&terms, ordinary_wait)
            || asks_to_hold(line, target)
    };
    acceptance(left) && wait(right) || wait(left) && acceptance(right)
}

fn timing_clause(command: &str) -> Option<Vec<String>> {
    let terms: Vec<_> = words(command).collect();
    let when = terms
        .iter()
        .position(|word| matches!(word.as_str(), "after" | "once" | "until" | "when"))?;
    let after = &terms[when + 1..];
    (!after.is_empty()).then(|| after.to_vec())
}

fn accepting_timing_clause(command: &str, destination: &str) -> Option<Vec<String>> {
    let lower = command.to_ascii_lowercase();
    let split = lower
        .find(" but ")
        .map(|i| (&command[..i], &command[i + 5..]))
        .or_else(|| command.split_once(['.', '\n', ';']));
    let (first, second) = split?;
    let first = first.trim().trim_end_matches(',');
    let second = second.trim();
    if !accepts_observer_alternative(first, destination) {
        return None;
    }
    timing_clause(second)
}

fn scene_condition(clause: &[String]) -> String {
    let terms: Vec<_> = clause.iter().map(String::as_str).collect();
    for ending in [
        &["before", "you", "look"][..],
        &["before", "you", "check"],
        &["before", "you", "move"],
    ] {
        if let Some(condition) = terms.strip_suffix(ending) {
            if !condition.is_empty() {
                return condition.join(" ");
            }
        }
    }
    terms.join(" ")
}

pub(in crate::engine) fn address_scene_condition(condition: &str) -> String {
    if let Some(verb_phrase) = condition
        .strip_prefix("i am ")
        .or_else(|| condition.strip_prefix("i m "))
    {
        format!("you are {verb_phrase}")
    } else if let Some(verb_phrase) = condition.strip_prefix("i ") {
        format!("you {verb_phrase}")
    } else {
        condition.to_owned()
    }
}

pub(in crate::engine) fn asks_about_scene_condition(command: &str, condition: &str) -> bool {
    if !command.ends_with('?') {
        return false;
    }
    let terms: Vec<_> = words(command).collect();
    if exact_reply(
        &terms,
        &[
            &["what", "are", "you", "waiting", "for"],
            &["are", "you", "still", "waiting"],
            &["has", "it", "happened", "yet"],
        ],
    ) {
        return true;
    }
    terms
        .iter()
        .any(|term| matches!(term.as_str(), "yet" | "already" | "whether" | "happened"))
        && words(condition).any(|term| term.len() >= 4 && terms.contains(&term))
}

/// Recognize a player's decision to stay with a condition already on record.
pub(in crate::engine) fn continues_scene_wait(command: &str, condition: &str) -> bool {
    let command = command.trim().trim_end_matches(['.', '!']);
    if command.contains(['?', '"', '“', '”', ';', '.', '\n']) {
        return false;
    }
    let input: Vec<_> = words(command).collect();
    let leads: &[&[&str]] = &[
        &["i", "wait"],
        &["i", "ll", "wait"],
        &["i", "will", "wait"],
        &["we", "wait"],
        &["we", "ll", "wait"],
        &["let", "s", "wait"],
        &["i", "stay"],
        &["i", "ll", "stay"],
    ];
    let Some(lead) = leads.iter().find(|lead| starts(&input, lead)) else {
        return false;
    };
    let rest = input[lead.len()..]
        .iter()
        .map(String::as_str)
        .skip_while(|word| matches!(*word, "here" | "quietly" | "put"))
        .collect::<Vec<_>>();
    let expected = words(condition).collect::<Vec<_>>();
    if let Some(event) = rest.strip_prefix(&["until"]) {
        return event == expected;
    }
    let Some(event) = rest.strip_prefix(&["for"]) else {
        return false;
    };
    // "Wait for the bell to ring" names the same event as "the bell rings".
    let [subject @ .., "to", verb] = event else {
        return false;
    };
    let Some((action, name)) = expected.split_last() else {
        return false;
    };
    !subject.is_empty()
        && subject == name
        && (action.as_str() == *verb || action.strip_suffix('s') == Some(*verb))
}

fn performed_condition(condition: &[String], operation: &str, tool: &str) -> bool {
    let terms = condition.iter().map(String::as_str).collect::<Vec<_>>();
    let Some(rest) = terms.strip_prefix(&["i"]) else {
        return false;
    };
    let checked = rest.strip_prefix(&["finish"]).unwrap_or(rest);
    let Some(at) = checked.iter().position(|term| *term == "with") else {
        return false;
    };
    let (verb, object) = (&checked[..at], &checked[at + 1..]);
    let verb = verb.strip_prefix(&["the"]).unwrap_or(verb);
    let object = object.strip_prefix(&["the"]).unwrap_or(object);
    !verb.is_empty()
        && !object.is_empty()
        && words(operation).eq(verb.iter().copied())
        && words(tool).eq(object.iter().copied())
}

pub(in crate::engine) fn releases_scene_condition(command: &str) -> bool {
    if command.contains(['?', '"', '“', '”']) {
        return false;
    }
    let terms: Vec<_> = words(command).collect();
    exact_reply(
        &terms,
        &[
            &["drop", "that", "timing", "condition"],
            &["drop", "the", "timing", "condition"],
            &["don", "t", "wait", "for", "that", "anymore"],
            &["we", "don", "t", "need", "to", "wait", "for", "that"],
        ],
    )
}

fn event_gate(condition: String, source: u64) -> PositionChoice {
    let addressed = address_scene_condition(&condition);
    let mut choice = PositionChoice::lead(
        WAIT_FOR_EVENT,
        format!("I’ll wait until {addressed}. I haven’t made the check."),
        Some(source),
    );
    choice.view_check = Some(ViewCheck {
        subject: condition,
        performed: false,
        hold_after_agreement: false,
        prerequisite: None,
        scene_condition: None,
    });
    choice
}

fn offer_effect(effect: &CreatorGameplayEffect) -> bool {
    matches!(effect.title.as_str(), OFFER | RELOCATE)
}

fn unambiguous_resume(command: &str) -> bool {
    if command.contains(['?', '"', '“', '”', ';']) {
        return false;
    }
    let terms: Vec<_> = words(command).collect();
    let terms = if starts(&terms, &["please"]) {
        &terms[1..]
    } else {
        &terms
    };
    let cues: &[&[&str]] = &[
        &["go", "ahead"],
        &["look", "now"],
        &["take", "that", "look"],
        &["take", "a", "look", "now"],
        &["do", "that", "check"],
        &["try", "that", "look"],
    ];
    cues.iter().any(|cue| {
        starts(terms, cue)
            && terms[cue.len()..]
                .iter()
                .all(|word| matches!(word.as_str(), "now" | "please"))
    })
}

fn check_cue(
    command: &str,
    target: &str,
    immediately_after_offer: bool,
    followthrough: bool,
) -> bool {
    if command.ends_with('?') || command.contains(['"', '“', '”']) {
        return false;
    }
    let input: Vec<_> = words(command).collect();
    if input.iter().any(|word| {
        matches!(
            word.as_str(),
            "if" | "not" | "wait" | "never" | "instead" | "hold" | "later" | "stop"
        )
    }) {
        return false;
    }
    let explicit = [
        &["check"][..],
        &["look", "at"],
        &["look", "for"],
        &["take", "a", "look"],
    ]
    .iter()
    .any(|lead| starts(&input, lead) || starts(&input, &["please"]) && starts(&input[1..], lead));
    let general = starts(&input, &["go", "ahead"]) || starts(&input, &["try", "it"]);
    let names_check = words(target)
        .filter(|word| word.len() > 3)
        .any(|word| input.iter().any(|part| part == &word));
    let other_action = input
        .iter()
        .position(|word| word == "and")
        .is_some_and(|at| {
            general && !starts(&input[at + 1..], &["check"]) && !starts(&input[at + 1..], &["look"])
        });
    (explicit || general)
        && (names_check || immediately_after_offer)
        && (!followthrough || !other_action)
}

fn asks_for_account(input: &[String], result_questions: bool) -> bool {
    let account = input.iter().any(|word| {
        matches!(
            word.as_str(),
            "say"
                | "tell"
                | "share"
                | "report"
                | "find"
                | "see"
                | "establish"
                | "learn"
                | "happen"
                | "happened"
        ) || result_questions
            && matches!(word.as_str(), "show" | "reveal" | "demonstrate" | "confirm")
    });
    (starts(input, &["what"]) && account || starts(input, &["did", "you", "check"]))
        && (mentions(input, &["your".into(), "check".into()])
            || mentions(input, &["you".into(), "check".into()])
            || mentions(input, &["you".into(), "checked".into()])
            || mentions(input, &["you".into(), "looked".into()])
            || input
                .windows(2)
                .any(|words| words[1] == "s" && input.iter().any(|word| word == "check")))
}

fn asks_to_hold(command: &str, target: &str) -> bool {
    if command.ends_with('?') || command.contains(['"', '“', '”']) {
        return false;
    }
    let input: Vec<_> = words(command).collect();
    let hold = [
        &["leave"][..],
        &["hold", "off"],
        &["wait"],
        &["not", "yet"],
        &["no", "need", "to", "check"],
        &["let", "s", "wait"],
        &["let", "s", "leave"],
    ]
    .iter()
    .any(|lead| starts(&input, lead));
    hold && (input
        .iter()
        .any(|word| matches!(word.as_str(), "sightline" | "look" | "check" | "view"))
        || words(target).any(|word| word.len() > 3 && input.contains(&word)))
}

fn asked_while_holding(input: &[String]) -> Option<(&[String], &[String])> {
    let head: &[&[&str]] = &[
        &["can", "you", "see", "if"],
        &["can", "you", "see", "whether"],
        &["could", "you", "see", "if"],
        &["do", "you", "know", "if"],
        &["do", "you", "know", "whether"],
    ];
    let prefix = head.iter().find(|prefix| starts(input, prefix))?;
    let input = &input[prefix.len()..];
    let start = input
        .iter()
        .position(|word| word == "from")
        .unwrap_or(input.len());
    let subject = &input[..start];
    if subject.is_empty()
        || subject.len() > 12
        || subject
            .iter()
            .any(|word| matches!(word.as_str(), "and" | "then" | "or" | "if" | "unless"))
    {
        return None;
    }
    let place = input.get(start + 1..).unwrap_or_default();
    Some((place, subject))
}

impl Engine {
    fn readiness_witness<'a>(
        &'a self,
        audience: &BTreeSet<String>,
        observer: &str,
        clause: &[String],
    ) -> Option<(&'a str, &'a str)> {
        let mut matches = self.state.actors.iter().filter_map(|(id, actor)| {
            if id == observer || id == &self.seed.player || !actor.alive || !audience.contains(id) {
                return None;
            }
            let terms: Vec<_> = words(&actor.name).collect();
            let tail = clause
                .strip_prefix(terms.as_slice())
                .or_else(|| (clause.first()? == terms.first()?).then_some(&clause[1..]))?;
            let readiness: &[&[&str]] = &[
                &["tells", "you", "to"],
                &["says", "to", "start"],
                &["says", "go", "ahead"],
                &["says", "she", "s", "ready"],
                &["says", "he", "s", "ready"],
                &["says", "they", "re", "ready"],
                &["says", "they", "are", "ready"],
                &["says", "it", "s", "okay"],
                &["says", "it", "is", "okay"],
            ];
            exact_reply(tail, readiness).then_some((id.as_str(), actor.name.as_str()))
        });
        let found = matches.next()?;
        matches.next().is_none().then_some(found)
    }

    fn scene_event_gate(
        &self,
        agreement: u64,
    ) -> Option<(&CreatorGameplayEffect, &BTreeSet<String>)> {
        self.receipts()
            .iter()
            .rev()
            .flat_map(|receipt| receipt.events().iter().rev())
            .find_map(|event| {
                let Effect::CreatorDialogue(dialogue) = event.outcome() else {
                    return None;
                };
                let gate = dialogue.gameplay.iter().find(|effect| {
                    matches!(effect.title.as_str(), WAIT_FOR_EVENT | DROP_EVENT)
                        && effect.agreement == Some(agreement)
                })?;
                Some((gate, event.witnesses()))
            })
            .filter(|(gate, _)| gate.title == WAIT_FOR_EVENT)
    }

    fn witnessed_scene_event(
        &self,
        gate: &CreatorGameplayEffect,
        audience: &BTreeSet<String>,
        room: &str,
        recipe: CreatorRecipe,
    ) -> Option<u64> {
        self.witnessed_condition_since(&gate.detail, gate.source, audience, room, recipe)
    }

    pub(in crate::engine) fn witnessed_condition_since(
        &self,
        condition: &str,
        source: u64,
        audience: &BTreeSet<String>,
        room: &str,
        recipe: CreatorRecipe,
    ) -> Option<u64> {
        let terms: Vec<_> = words(condition).collect();
        let elapsed = exact_reply(
            &terms,
            &[
                &["a", "moment", "passes"],
                &["a", "beat", "passes"],
                &["time", "passes"],
                &["some", "time", "passes"],
                &["we", "wait", "a", "moment"],
            ],
        );
        let arrival = (|| {
            let verb = terms.iter().position(|term| {
                matches!(
                    term.as_str(),
                    "reach" | "reaches" | "arrive" | "arrives" | "get" | "gets"
                )
            })?;
            let (name, destination) = (&terms[..verb], &terms[verb + 1..]);
            let destination = if starts(destination, &["at"]) || starts(destination, &["to"]) {
                &destination[1..]
            } else {
                destination
            };
            let actor = if starts(name, &["i"]) && name.len() == 1 {
                &self.seed.player
            } else {
                let mut people = self.state.actors.iter().filter(|(_, person)| {
                    let full: Vec<_> = words(&person.name).collect();
                    !name.is_empty()
                        && (name == full || name.len() == 1 && name.first() == full.first())
                });
                let (id, _) = people.next()?;
                if people.next().is_some() {
                    return None;
                }
                id
            };
            Some((
                actor,
                self.valid_observer_anchor(room, audience, destination)?,
            ))
        })();
        self.receipts().iter().rev().flat_map(|receipt| receipt.events().iter().rev())
            .take_while(|event| event.sequence() > source)
            .filter(|event| audience.is_subset(event.witnesses()))
            .find(|event| {
                if elapsed && matches!(event.outcome(), Effect::TimeAdvanced { .. }) { return true; }
                if recipe.witnessed_wait_continuations()
                    && audience.contains(&self.seed.player)
                    && matches!(event.outcome(), Effect::CreatorDialogue(dialogue) if dialogue.gameplay.iter()
                        .filter(|mark| mark.kind == crate::engine::CreatorGameplayKind::Performed)
                        .filter_map(|mark| mark.practical.as_ref())
                        .any(|work| performed_condition(&terms, &work.operation, &work.tool)))
                {
                    return true;
                }
                let Some((actor, anchor)) = arrival.as_ref() else { return false };
                matches!(event.outcome(), Effect::CreatorDialogue(dialogue)
                    if dialogue.gameplay.iter().any(|effect| effect.position.as_ref().is_some_and(|position|
                        position.room == room && position.anchor == *anchor
                            && position.actors.iter().any(|participant| participant == *actor))))
            }).map(|event| event.sequence())
    }

    pub(crate) fn observer_event_for_player(
        &self,
        agreement: u64,
        observer: &str,
    ) -> Option<(String, u64, bool)> {
        let (gate, witnesses) = self.scene_event_gate(agreement)?;
        let (id, actor) = self
            .state
            .actors
            .iter()
            .find(|(id, actor)| actor.name == observer && witnesses.contains(*id))?;
        let audience = BTreeSet::from([self.seed.player.clone(), id.clone()]);
        witnesses.contains(&self.seed.player).then(|| {
            (
                address_scene_condition(&gate.detail),
                gate.source,
                self.witnessed_scene_event(
                    gate,
                    &audience,
                    &actor.location,
                    CreatorRecipe::for_seed(&self.seed),
                )
                .is_some(),
            )
        })
    }

    fn readiness_gate(
        &self,
        agreement: u64,
    ) -> Option<(&CreatorGameplayEffect, &BTreeSet<String>)> {
        self.receipts()
            .iter()
            .rev()
            .flat_map(|receipt| receipt.events().iter().rev())
            .find_map(|event| {
                let Effect::CreatorDialogue(dialogue) = event.outcome() else {
                    return None;
                };
                let gate = dialogue.gameplay.iter().find(|effect| {
                    effect.title == WAIT_FOR_WITNESS && effect.agreement == Some(agreement)
                })?;
                Some((gate, event.witnesses()))
            })
    }

    pub(crate) fn waits_for_observer_witness(&self, agreement: u64) -> Option<&str> {
        let (gate, original_audience) = self.readiness_gate(agreement)?;
        (original_audience.contains(&self.seed.player)
            && !self.readiness_recorded(gate, original_audience))
        .then_some(gate.detail.as_str())
    }

    fn readiness_recorded(
        &self,
        gate: &CreatorGameplayEffect,
        audience: &BTreeSet<String>,
    ) -> bool {
        let Some((id, _)) = self
            .state
            .actors
            .iter()
            .find(|(_, person)| person.name == gate.detail)
        else {
            return false;
        };
        self.receipts()
            .iter()
            .rev()
            .find_map(|receipt| {
                let (_, addressed, _) = receipt.request().intent.addressed_dialogue()?;
                if addressed != id {
                    return None;
                }
                receipt.events().iter().find_map(|event| {
                    let Effect::CreatorDialogue(dialogue) = event.outcome() else {
                        return None;
                    };
                    dialogue
                        .gameplay
                        .iter()
                        .find(|effect| {
                            effect.title == WITNESS_READINESS
                                && effect.agreement == Some(gate.source)
                        })
                        .map(|effect| {
                            effect.kind == CreatorGameplayKind::Agreed
                                && audience.is_subset(event.witnesses())
                        })
                })
            })
            .unwrap_or(false)
    }

    fn readiness_reply(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        command: &str,
    ) -> Option<PositionChoice> {
        let input: Vec<_> = words(command).collect();
        let asks = [
            &["are", "you", "ready", "for"][..],
            &["is", "it", "okay", "for"],
            &["are", "you", "comfortable", "with"],
        ]
        .iter()
        .any(|prefix| starts(&input, prefix));
        if !asks
            || !command.ends_with('?')
            || !input
                .iter()
                .any(|term| matches!(term.as_str(), "check" | "look" | "start"))
        {
            return None;
        }
        let me = self.state.actors.get(speaker)?;
        let mut observers = self.state.actors.iter().filter_map(|(id, actor)| {
            if id == speaker
                || id == &self.seed.player
                || !actor.alive
                || actor.location != me.location
                || !audience.contains(id)
                || !words(&actor.name)
                    .next()
                    .is_some_and(|name| input.contains(&name))
            {
                return None;
            }
            let basis = self
                .latest_scene_position(id, audience)
                .map(|(_, source)| source);
            let (check, _, _) = self.pending_view_check(id, audience, basis)?;
            let (gate, witnesses) = self.readiness_gate(check.source)?;
            (me.name == gate.detail && audience.is_subset(witnesses))
                .then_some((actor, check, gate))
        });
        let (observer, check, gate) = observers.next()?;
        if observers.next().is_some() {
            return None;
        }
        Some(offer(
            WITNESS_READINESS,
            check.detail.clone(),
            format!(
                "I’m ready for {} to check {}. They can start when you give the cue.",
                observer.name, check.detail
            ),
            format!(
                "I’d like {} to wait a little longer before that check.",
                observer.name
            ),
            Some(gate.source),
        ))
    }

    fn current_alternative(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        basis: Option<u64>,
    ) -> Option<&CreatorGameplayEffect> {
        for receipt in self.receipts().iter().rev() {
            if receipt
                .events()
                .iter()
                .any(|event| self.view_check_room_changed(speaker, event.outcome()))
            {
                break;
            }
            let Some((_, addressed, _)) = receipt.request().intent.addressed_dialogue() else {
                continue;
            };
            if addressed != speaker {
                continue;
            }
            for event in receipt.events() {
                let Effect::CreatorDialogue(dialogue) = event.outcome() else {
                    continue;
                };
                if let Some(effect) = dialogue
                    .gameplay
                    .iter()
                    .find(|effect| effect.title == ALTERNATIVE)
                {
                    return (effect.agreement == basis && audience.is_subset(event.witnesses()))
                        .then_some(effect);
                }
                if dialogue.gameplay.iter().any(|effect| {
                    offer_effect(effect)
                        || effect.title == ATTEMPT
                        || matches!(
                            effect.kind,
                            CreatorGameplayKind::Agreed
                                | CreatorGameplayKind::Performed
                                | CreatorGameplayKind::Proposed
                                | CreatorGameplayKind::GoalStarted
                        )
                }) {
                    return None;
                }
            }
        }
        None
    }

    fn view_check_room_changed(&self, speaker: &str, outcome: &Effect) -> bool {
        matches!(outcome, Effect::Moved { actor, .. } if actor == speaker || actor == &self.seed.player)
            || matches!(outcome, Effect::CreatorDialogue(dialogue) if dialogue.gameplay.iter().any(|effect|
                effect.position.as_ref().is_some_and(|pos| pos.actors.iter().any(|id| id == speaker))))
    }

    fn continue_observer_alternative(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        command: &str,
        basis: Option<u64>,
        own_view: &str,
        recipe: CreatorRecipe,
    ) -> Option<PositionChoice> {
        let effect = self.current_alternative(speaker, audience, basis)?;
        let (subject, destination) = effect.detail.rsplit_once(" from ")?;
        let clause = recipe
            .witness_timing()
            .then(|| accepting_timing_clause(command, destination))
            .flatten();
        let gate = clause
            .as_ref()
            .and_then(|clause| self.readiness_witness(audience, speaker, clause))
            .map(|(_, name)| name);
        let delayed = recipe.observer_agreement_holds()
            && accepts_and_delays(command, destination, &effect.detail);
        let condition = clause
            .as_deref()
            .filter(|_| recipe.observer_event_timing() && gate.is_none() && !delayed)
            .map(scene_condition);
        if clause.is_some() && gate.is_none() && !delayed && condition.is_none() {
            return Some(PositionChoice::lead(
                ALTERNATIVE_PAUSED,
                "I’ll stay where I am. What should tell me that it’s time for the check?".into(),
                Some(effect.source),
            ));
        }
        if gate.is_some()
            || delayed
            || condition.is_some()
            || accepts_observer_alternative(command, destination)
        {
            let mut offer = self.relocated_check_offer(
                speaker,
                audience,
                RelocatedCheck {
                    subject: subject.into(),
                    destination: words(destination).collect(),
                    other_view: None,
                },
                basis,
                true,
            )?;
            let checking_from_here = offer.label == OFFER;
            if let Some(witness) = gate {
                let check = offer.view_check.as_mut()?;
                check.prerequisite = Some(witness.to_owned());
                offer.options[0].0 = format!("I can check {subject} from {destination}. I’ll wait to hear that {witness} is ready before I start.");
            } else if let Some(condition) = condition {
                let check = offer.view_check.as_mut()?;
                let addressed = address_scene_condition(&condition);
                offer.options[0].0 = format!(
                    "I can check {subject} from {destination}. I’ll wait until {addressed}."
                );
                check.scene_condition = Some(condition);
            } else if delayed {
                let check = offer.view_check.as_mut()?;
                check.hold_after_agreement = true;
                offer.options[0].0 = if checking_from_here {
                    format!("I can check {subject} from {destination}. I’ll wait until you give me the cue.")
                } else {
                    format!("I can go to {destination} to check {subject}. I’ll stay here until you give me the cue.")
                };
            }
            return Some(offer);
        }
        let mut pause = if briefly_puts_off_alternative(command) {
            PositionChoice::lead(
                ALTERNATIVE_PAUSED,
                format!("We can leave {destination} open. I haven’t made that check."),
                Some(effect.source),
            )
        } else {
            self.hold_view_check(speaker, audience, command, effect, own_view, recipe)?
        };
        pause.label = ALTERNATIVE_PAUSED;
        Some(pause)
    }

    fn offered_alternative(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        command: &str,
        basis: Option<u64>,
    ) -> Option<PositionChoice> {
        let receipt = self.receipts().last()?;
        let (_, addressed, _) = receipt.request().intent.addressed_dialogue()?;
        if addressed != speaker {
            return None;
        }
        let effect = receipt
            .events()
            .iter()
            .filter(|event| audience.is_subset(event.witnesses()))
            .find_map(|event| {
                let Effect::CreatorDialogue(dialogue) = event.outcome() else {
                    return None;
                };
                dialogue
                    .gameplay
                    .iter()
                    .find(|effect| effect.title == ALTERNATIVE)
            })?;
        let (subject, destination) = effect.detail.rsplit_once(" from ")?;
        if effect.agreement != basis || !confirms_destination(command, destination) {
            return None;
        }
        self.relocated_check_offer(
            speaker,
            audience,
            RelocatedCheck {
                subject: subject.into(),
                destination: words(destination).collect(),
                other_view: None,
            },
            basis,
            true,
        )
    }

    fn position_for_move_request(
        &self,
        audience: &BTreeSet<String>,
        requested: &[String],
    ) -> Vec<String> {
        let beside_me = ["beside".to_owned(), "me".to_owned()];
        if let Some(anchor) = requested.strip_suffix(beside_me.as_slice()) {
            let player = self.latest_scene_position(&self.seed.player, audience);
            if let Some((position, _)) = player.filter(|(pos, _)| {
                anchor.is_empty()
                    || anchor_terms(anchor) == anchor_terms(&words(&pos.anchor).collect::<Vec<_>>())
            }) {
                return words(&position.anchor).collect();
            }
        }
        requested.to_vec()
    }

    fn valid_observer_anchor(
        &self,
        room: &str,
        audience: &BTreeSet<String>,
        position: &[String],
    ) -> Option<String> {
        let noun = anchor_terms(position);
        if noun.is_empty()
            || noun.len() > 6
            || noun.iter().any(|word| {
                matches!(
                    word.as_str(),
                    "here"
                        | "there"
                        | "another"
                        | "other"
                        | "my"
                        | "your"
                        | "not"
                        | "elsewhere"
                        | "anywhere"
                )
            })
        {
            return None;
        }
        let origin = self.seed.initial_world.as_ref()?;
        if origin
            .accepted
            .locations
            .iter()
            .any(|place| noun == words(&place.name).collect::<Vec<_>>())
        {
            // Room travel has its own authorization and route rules.
            return None;
        }
        let index = room.rsplit_once('-')?.1.parse::<usize>().ok()?;
        let here = origin.accepted.locations.get(index)?;
        let mentions_anchor = |text: &str| mentions(&words(text).collect::<Vec<_>>(), noun);
        let authored = mentions_anchor(&here.description)
            || origin.creator_rules.as_ref().is_some_and(|rules| {
                rules.practical_objects.iter().any(|tool| {
                    tool.place
                        .as_deref()
                        .is_some_and(|place| place.eq_ignore_ascii_case(&here.name))
                        && mentions_anchor(&tool.name)
                })
            });
        let witnessed = audience.iter().any(|actor| {
            self.latest_scene_position(actor, audience)
                .is_some_and(|(saved, _)| {
                    saved.room == room
                        && anchor_terms(&words(&saved.anchor).collect::<Vec<_>>()) == noun
                })
        });
        (authored || witnessed).then(|| format!("the {}", noun.join(" ")))
    }

    fn relocated_check_offer(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        request: RelocatedCheck,
        basis: Option<u64>,
        retained_alternative: bool,
    ) -> Option<PositionChoice> {
        let room = &self.state.actors.get(speaker)?.location;
        let RelocatedCheck {
            subject,
            destination,
            other_view,
        } = request;
        if let Some(view) = other_view {
            return Some(PositionChoice::lead(
                UNKNOWN,
                format!(
                    "I heard two positions: {} and {}. Which should I check from?",
                    destination.join(" "),
                    view.join(" ")
                ),
                basis,
            ));
        }
        let Some(anchor) = self.valid_observer_anchor(room, audience, &destination) else {
            let alternate = destination
                .iter()
                .position(|word| word == "of")
                .and_then(|idx| {
                    self.valid_observer_anchor(room, audience, &destination[idx + 1..])
                });
            let line = if let Some(alternate) = alternate {
                let line = format!("I know where {alternate} is, but I don’t have a position at the end you mean. Would beside {alternate} work instead?");
                if retained_alternative {
                    let mut choice = PositionChoice::lead(ALTERNATIVE, line, basis);
                    choice.view_check = Some(ViewCheck {
                        subject: format!("{subject} from {alternate}"),
                        performed: false,
                        hold_after_agreement: false,
                        prerequisite: None,
                        scene_condition: None,
                    });
                    return Some(choice);
                }
                line
            } else if destination.is_empty() {
                format!("Where should I stand to check {subject}?")
            } else {
                format!("I haven’t established a spot called {} here. Which known spot should I check {subject} from?", destination.join(" "))
            };
            return Some(PositionChoice::lead(UNKNOWN, line, basis));
        };
        if retained_alternative
            && self
                .latest_scene_position(speaker, audience)
                .is_some_and(|(position, _)| position.anchor == anchor)
        {
            let line = format!(
                "I’m already at {anchor}. I can check {subject} from here when you’re ready."
            );
            return Some(offer(
                OFFER,
                subject,
                line,
                "I’d like to wait before making the check.".to_owned(),
                basis,
            ));
        }
        Some(offer(RELOCATE, format!("{subject} from {anchor}"),
            format!("I can go to {anchor} to check {subject}. Let me know when you’re ready for me to move."),
            "I’d rather stay here for now. Could we do the check from where I am?".to_string(), basis))
    }

    fn hold_view_check(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        command: &str,
        effect: &CreatorGameplayEffect,
        own_view: &str,
        recipe: CreatorRecipe,
    ) -> Option<PositionChoice> {
        let pause = format!("I’ll wait before checking {}.", effect.detail);
        if asks_to_hold(command, &effect.detail) {
            return Some(PositionChoice::lead(
                PAUSED,
                format!("{pause} We can leave that open while you decide."),
                Some(effect.source),
            ));
        }
        if !recipe.directed_view_checks() {
            return None;
        }
        let (hold, question) = command.split_once(['.', '\n'])?;
        let question = question.trim();
        if !asks_to_hold(hold, &effect.detail) || !question.ends_with('?') {
            return None;
        }
        let terms: Vec<_> = words(question).collect();
        let answer = if let Some((place, subject)) = asked_while_holding(&terms) {
            let own = place.is_empty()
                || [
                    &["your", "spot"][..],
                    &["here"],
                    &["where", "you", "are"],
                    &["your", "side"],
                    &["there"],
                ]
                .iter()
                .any(|words| starts(place, words))
                || words(own_view).eq(place.iter().cloned());
            own.then(|| {
                format!(
                    "From {own_view}, I haven’t confirmed whether {}.",
                    subject.join(" ")
                )
            })
        } else if [
            &["where", "are", "you", "standing"][..],
            &["where", "am", "i"],
            &["where", "are", "we", "standing"],
        ]
        .iter()
        .any(|prefix| starts(&terms, prefix))
        {
            self.local_position_choice(speaker, audience, question, recipe)
                .filter(|choice| choice.label == CURRENT)?
                .options
                .into_iter()
                .next()
                .map(|(line, _)| line)
        } else {
            None
        }?;
        Some(PositionChoice::lead(
            PAUSED,
            format!("{pause} {answer}"),
            Some(effect.source),
        ))
    }

    fn pending_view_check(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        basis: Option<u64>,
    ) -> Option<(&CreatorGameplayEffect, usize, bool)> {
        let mut uninterrupted_agreement = true;
        for (index, receipt) in self.receipts().iter().rev().enumerate() {
            if receipt
                .events()
                .iter()
                .any(|event| self.view_check_room_changed(speaker, event.outcome()))
            {
                break;
            }
            let Some((_, addressed, _)) = receipt.request().intent.addressed_dialogue() else {
                continue;
            };
            if addressed != speaker {
                continue;
            }
            for event in receipt.events() {
                let Effect::CreatorDialogue(dialogue) = event.outcome() else {
                    continue;
                };
                if let Some(effect) = dialogue
                    .gameplay
                    .iter()
                    .find(|effect| offer_effect(effect) || effect.title == ATTEMPT)
                {
                    return (offer_effect(effect)
                        && effect.kind == CreatorGameplayKind::Agreed
                        && effect.agreement == basis
                        && audience.is_subset(event.witnesses()))
                    .then_some((effect, index, uninterrupted_agreement));
                }
                if dialogue.gameplay.iter().any(|effect| {
                    effect.title == ALTERNATIVE
                        || matches!(
                            effect.kind,
                            CreatorGameplayKind::Agreed
                                | CreatorGameplayKind::Performed
                                | CreatorGameplayKind::Proposed
                                | CreatorGameplayKind::GoalStarted
                        )
                }) {
                    uninterrupted_agreement = false;
                }
            }
        }
        None
    }

    pub(crate) fn open_view_check_for_player(&self) -> Option<(&CreatorGameplayEffect, &str)> {
        if !CreatorRecipe::for_seed(&self.seed).directed_view_checks() {
            return None;
        }
        let player = self.state.actors.get(&self.seed.player)?;
        self.state
            .actors
            .iter()
            .filter(|(id, actor)| {
                **id != self.seed.player && actor.alive && actor.location == player.location
            })
            .filter_map(|(id, actor)| {
                let audience = BTreeSet::from([self.seed.player.clone(), id.clone()]);
                let basis = self
                    .latest_scene_position(id, &audience)
                    .map(|(_, seq)| seq);
                let agreement = self
                    .pending_view_check(id, &audience, basis)
                    .map(|(check, _, _)| check);
                let provisional = CreatorRecipe::for_seed(&self.seed)
                    .bound_observer_replies()
                    .then(|| self.current_alternative(id, &audience, basis))
                    .flatten();
                let check = agreement
                    .into_iter()
                    .chain(provisional)
                    .max_by_key(|check| check.source)?;
                Some((check, actor.name.as_str()))
            })
            .max_by_key(|(check, _)| check.source)
    }

    fn view_check_account(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        command: &str,
        recipe: CreatorRecipe,
    ) -> Option<PositionChoice> {
        if !command.ends_with('?') {
            return None;
        }
        let input: Vec<_> = words(command).collect();
        if !asks_for_account(&input, recipe.observer_result_questions()) {
            return None;
        }
        let named = self.state.actors.iter().find(|(id, person)| {
            *id != &self.seed.player
                && words(&person.name)
                    .next()
                    .is_some_and(|first| mentions(&input, &[first, "s".into(), "check".into()]))
        });
        let performer = named.map_or(speaker, |(id, _)| id);
        for receipt in self.receipts().iter().rev() {
            let Some((_, addressed, _)) = receipt.request().intent.addressed_dialogue() else {
                continue;
            };
            if addressed != performer {
                continue;
            }
            let Some((effect, event)) = receipt.events().iter().find_map(|event| {
                let Effect::CreatorDialogue(dialogue) = event.outcome() else {
                    return None;
                };
                dialogue
                    .gameplay
                    .iter()
                    .find(|effect| {
                        matches!(effect.title.as_str(), ATTEMPT | OFFER)
                            || recipe.observer_reply_readback()
                                && matches!(effect.title.as_str(), ALTERNATIVE | RELOCATE)
                    })
                    .map(|effect| (effect, event))
            }) else {
                continue;
            };
            if !audience.is_subset(event.witnesses()) {
                let line = if recipe.directed_view_checks() && !event.witnesses().contains(speaker)
                {
                    "I wasn’t there for that check. Ask someone who saw it."
                } else {
                    "I don't have an account I can give this audience."
                };
                return Some(PositionChoice::lead(ACCOUNT, line.into(), None));
            }
            let line = if effect.title == ATTEMPT {
                let checked = effect
                    .detail
                    .strip_prefix("I checked ")?
                    .split_once(". ")?
                    .0;
                if performer == speaker {
                    format!("We can say I checked {checked} and couldn’t confirm a clear view. Your view is still yours to report.")
                } else {
                    let name = &self.state.actors.get(performer)?.name;
                    format!("I heard {name} say they checked {checked} and couldn’t confirm a clear view. That’s the result I heard from them.")
                }
            } else if effect.title == ALTERNATIVE {
                if performer == speaker {
                    format!(
                        "I suggested checking {}. I haven’t moved or made that check.",
                        effect.detail
                    )
                } else {
                    let name = &self.state.actors.get(performer)?.name;
                    format!("I heard {name} suggest checking {}. I haven’t heard a result from that spot.", effect.detail)
                }
            } else if effect.kind == CreatorGameplayKind::Agreed {
                if performer == speaker {
                    format!(
                        "I agreed to check {}, but I haven’t done it yet.",
                        effect.detail
                    )
                } else {
                    let name = &self.state.actors.get(performer)?.name;
                    format!(
                        "I heard {name} agree to check {}. I haven’t heard a result.",
                        effect.detail
                    )
                }
            } else {
                "There’s no check result I can speak to yet.".to_owned()
            };
            return Some(PositionChoice::lead(ACCOUNT, line, Some(event.sequence())));
        }
        None
    }

    pub(super) fn requested_view_check(
        &self,
        speaker: &str,
        audience: &BTreeSet<String>,
        command: &str,
        room: &str,
        recipe: CreatorRecipe,
    ) -> Option<PositionChoice> {
        let followthrough = recipe.view_check_followthrough();
        let directed = recipe.directed_view_checks();
        if recipe.witness_timing() {
            if let Some(readiness) = self.readiness_reply(speaker, audience, command) {
                return Some(readiness);
            }
        }
        if followthrough {
            if let Some(account) = self.view_check_account(speaker, audience, command, recipe) {
                return Some(account);
            }
        }
        let position = self.latest_scene_position(speaker, audience);
        let basis = position.map(|(_, source)| source);
        let own_view = position.map_or_else(
            || "where I am".to_owned(),
            |(position, _)| position.anchor.clone(),
        );
        if recipe.relocated_view_checks() {
            if recipe.bound_observer_replies() {
                if let Some(reply) = self.continue_observer_alternative(
                    speaker, audience, command, basis, &own_view, recipe,
                ) {
                    return Some(reply);
                }
            } else if recipe.observer_alternatives() {
                if let Some(reply) = self.offered_alternative(speaker, audience, command, basis) {
                    return Some(reply);
                }
            }
            let explicit = if recipe.observer_alternatives() {
                command
                    .split_once(['.', '\n'])
                    .and_then(|(reply, next)| {
                        if recipe.bound_observer_replies() {
                            let proposal = self.current_alternative(speaker, audience, basis)?;
                            let (_, destination) = proposal.detail.rsplit_once(" from ")?;
                            if !accepts_observer_alternative(reply, destination) {
                                return None;
                            }
                        } else {
                            self.offered_alternative(speaker, audience, reply, basis)?;
                        }
                        let person = self.state.actors.get(speaker)?;
                        Some(strip_address(next, &person.name))
                    })
                    .unwrap_or(command)
            } else {
                command
            };
            if let Some(request) = moving_observer(explicit) {
                return self.relocated_check_offer(
                    speaker,
                    audience,
                    request,
                    basis,
                    recipe.observer_alternatives(),
                );
            }
        }
        if let Some((subject, asked_from)) =
            check_question(command).or_else(|| directed.then(|| directed_check(command)).flatten())
        {
            let explicit_own_view = [
                &["here"][..],
                &["there"],
                &["where", "you", "are"],
                &["where", "you", "stand"],
                &["your", "side"],
                &["your", "spot"],
            ]
            .iter()
            .any(|preface| starts(&asked_from, preface));
            let position_matches = position.is_some_and(|(pos, _)| {
                let anchor: Vec<_> = words(&pos.anchor).collect();
                let bare = anchor.strip_prefix(&["the".into()]).unwrap_or(&anchor);
                mentions(&asked_from, bare)
            });
            let same_room = {
                let here: Vec<_> = words(room).collect();
                asked_from == here
                    || asked_from.strip_prefix(&["the".into()]) == Some(here.as_slice())
            };
            if !explicit_own_view && !position_matches && !same_room {
                if recipe.observer_alternatives() {
                    let destination = self.position_for_move_request(audience, &asked_from);
                    return self.relocated_check_offer(
                        speaker,
                        audience,
                        RelocatedCheck {
                            subject: subject.join(" "),
                            destination,
                            other_view: None,
                        },
                        basis,
                        true,
                    );
                }
                return Some(PositionChoice::lead(VIEW,
                    format!("I can check from {own_view}. If you want another position, where should I go?"), basis));
            }

            let subject = subject.join(" ");
            let line = format!(
                "I can check {subject} from {own_view}. Tell me when you’re ready for me to look."
            );
            let decline = format!(
                "I’d rather wait. From {own_view}, I can only give you my own view of {subject}."
            );
            return Some(offer(OFFER, subject, line, decline, basis));
        }

        let seen_pause = self.receipts().last().and_then(|receipt| {
            let (_, addressed, _) = receipt.request().intent.addressed_dialogue()?;
            if addressed != speaker {
                return None;
            }
            receipt
                .events()
                .iter()
                .filter(|event| audience.is_subset(event.witnesses()))
                .find_map(|event| {
                    let Effect::CreatorDialogue(dialogue) = event.outcome() else {
                        return None;
                    };
                    dialogue
                        .gameplay
                        .iter()
                        .find(|effect| effect.title == PAUSED)?
                        .agreement
                })
        });
        let (effect, index, no_new_commitment) =
            self.pending_view_check(speaker, audience, basis)?;
        let room = &self.state.actors.get(speaker)?.location;
        let scene_gate = recipe
            .observer_event_timing()
            .then(|| self.scene_event_gate(effect.source))
            .flatten();
        let seen_trigger = scene_gate.and_then(|(gate, witnesses)| {
            audience
                .is_subset(witnesses)
                .then(|| self.witnessed_scene_event(gate, audience, room, recipe))
                .flatten()
        });
        if let Some((gate, witnesses)) = scene_gate {
            let waiting = recipe.witnessed_wait_continuations()
                && continues_scene_wait(command, &gate.detail);
            if audience.is_subset(witnesses)
                && (waiting || asks_about_scene_condition(command, &gate.detail))
            {
                let line = if seen_trigger.is_some() {
                    "I saw what we were waiting for. I haven’t made the check yet.".to_owned()
                } else {
                    let addressed = address_scene_condition(&gate.detail);
                    if waiting {
                        format!("I’ll wait with you. I still need to witness that {addressed} before I look.")
                    } else {
                        format!("I haven’t seen it happen. I’ll wait until {addressed}.")
                    }
                };
                return Some(PositionChoice::lead(ACCOUNT, line, Some(effect.source)));
            }
            if audience.is_subset(witnesses) && releases_scene_condition(command) {
                return Some(PositionChoice::lead(
                    DROP_EVENT,
                    "All right. That condition is off. Tell me when you want me to check.".into(),
                    Some(effect.source),
                ));
            }
        }
        if followthrough {
            if let Some(pause) =
                self.hold_view_check(speaker, audience, command, effect, &own_view, recipe)
            {
                return Some(pause);
            }
        }
        let recent_cue = index == 0 || followthrough && seen_pause == Some(effect.source);
        let on_trigger = seen_trigger.is_some_and(|trigger| {
            self.receipts().last().is_some_and(|receipt| {
                receipt.events().iter().any(|event| {
                    audience.is_subset(event.witnesses())
                        && (event.sequence() == trigger
                            || matches!(event.outcome(), Effect::CreatorDialogue(dialogue)
                    if dialogue.gameplay.iter().any(|line| line.title == ACCOUNT
                        && line.agreement == Some(effect.source))))
                })
            })
        });
        let said_resume = directed
            && (no_new_commitment || on_trigger)
            && unambiguous_resume(command)
            && self
                .witnessed_division(speaker, audience)
                .is_none_or(|work| work.step != "accept");
        let named_move = recipe.observer_move_cues()
            && effect.title == RELOCATE
            && effect
                .detail
                .rsplit_once(" from ")
                .is_some_and(|(_, anchor)| confirms_move(command, anchor));
        let ordinary_cue = check_cue(command, &effect.detail, recent_cue, followthrough);
        // A future cue can look like an immediate one until its timing phrase.
        if recipe.witness_timing() && !command.ends_with('?') {
            if let Some(clause) = timing_clause(command) {
                let terms = words(command).collect::<Vec<_>>();
                let suggests_cue = [
                    &["go", "ahead"][..],
                    &["check"],
                    &["look"],
                    &["please", "check"],
                    &["move"],
                    &["please", "move"],
                    &["wait"],
                    &["hold", "off"],
                ]
                .iter()
                .any(|lead| starts(&terms, lead));
                if named_move || said_resume || ordinary_cue || suggests_cue {
                    if let Some((_, witness)) = self.readiness_witness(audience, speaker, &clause) {
                        let mut gate = PositionChoice::lead(
                            WAIT_FOR_WITNESS,
                            format!(
                                "I’ll stay here until {witness} says they’re ready for the check."
                            ),
                            Some(effect.source),
                        );
                        gate.view_check = Some(ViewCheck {
                            subject: witness.to_owned(),
                            performed: false,
                            hold_after_agreement: false,
                            prerequisite: None,
                            scene_condition: None,
                        });
                        return Some(gate);
                    }
                    if recipe.observer_event_timing() {
                        return Some(event_gate(scene_condition(&clause), effect.source));
                    }
                    return Some(PositionChoice::lead(
                        PAUSED,
                        "I’ll stay where I am. What should tell me that it’s time for the check?"
                            .into(),
                        Some(effect.source),
                    ));
                }
            }
        }
        if !named_move && !said_resume && !ordinary_cue {
            return None;
        }
        if recipe.witness_timing() {
            if let Some((gate, witnesses)) = self.readiness_gate(effect.source) {
                if !audience.is_subset(witnesses) || !self.readiness_recorded(gate, audience) {
                    return Some(PositionChoice::lead(
                        PAUSED,
                        format!("I’m still waiting to hear that {} is ready.", gate.detail),
                        Some(effect.source),
                    ));
                }
            }
        }
        if let Some((gate, witnesses)) = scene_gate {
            if !audience.is_subset(witnesses) {
                return Some(PositionChoice::lead(
                    PAUSED,
                    "I’m holding that check for now.".into(),
                    Some(effect.source),
                ));
            }
            if seen_trigger.is_none() {
                let addressed = address_scene_condition(&gate.detail);
                return Some(PositionChoice::lead(
                    PAUSED,
                    format!("I haven’t seen it happen. I’ll wait until {addressed}."),
                    Some(effect.source),
                ));
            }
        }
        let (subject, position) = if effect.title == RELOCATE {
            let (subject, anchor) = effect.detail.rsplit_once(" from ")?;
            let room = &self.state.actors.get(speaker)?.location;
            let destination = words(anchor).collect::<Vec<_>>();
            let anchor = self.valid_observer_anchor(room, audience, &destination)?;
            (
                subject,
                Some(ScenePosition {
                    room: room.clone(),
                    anchor,
                    actors: vec![speaker.to_owned()],
                }),
            )
        } else {
            (effect.detail.as_str(), None)
        };
        let view = position
            .as_ref()
            .map_or(own_view.as_str(), |position| position.anchor.as_str());
        let mut choice = PositionChoice::lead(ATTEMPT, format!(
            "I checked {subject} from {view}. I can’t confirm a clear view from here. What can you make out where you are?"
        ), Some(effect.source));
        choice.position = position;
        choice.view_check = Some(ViewCheck {
            subject: subject.to_owned(),
            performed: true,
            hold_after_agreement: false,
            prerequisite: None,
            scene_condition: None,
        });
        Some(choice)
    }
}
