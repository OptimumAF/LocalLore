//! Claims attributed to a cast member and the player's stance on those claims.
//! A direction here is part of the story the player is telling.

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Report {
    pub(super) teller: String,
    pub(super) actor: String,
    pub(super) object: String,
    pub(super) direction: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Intent {
    Reports(Vec<Report>),
    Compare,
    Decide(Option<String>),
    RejectBoth,
    Prefer(String, String),
    Recall,
}

pub(super) fn person<'a>(text: &str, speaker: &'a str, names: &[&'a str]) -> Option<&'a str> {
    if text == "you" {
        return Some(speaker);
    }
    let mut found = names.iter().copied().filter(|name| {
        let full = name.to_lowercase();
        full == text || full.split_whitespace().next() == Some(text)
    });
    let unique = found.next()?;
    found.next().is_none().then_some(unique)
}

// Accept one short explanation as part of the player's own line. Never
// promote it to independent testimony or swallow a second instruction.
fn explained_choice(text: &str) -> Option<&str> {
    let Some((stance, reason)) = text.split_once(" because ") else { return Some(text) };
    let words = reason.split_whitespace().collect::<Vec<_>>();
    match words.as_slice() {
        ["of", "the" | "my" | "our" | "his" | "her" | "their" | "your", "angle" | "view" | "position" | "timing" | "evidence" | "light" | "glare" | "distance"]
        | ["she" | "he" | "they" | "you", "was" | "were", "closer" | "nearer" | "there" | "watching"]
        | ["she" | "he" | "they" | "you", "had", "a" | "the", "better" | "clearer" | "best", "view" | "angle"]
        | ["she" | "he" | "they" | "you", "saw", "it", "firsthand" | "personally"] => Some(stance),
        _ => None,
    }
}

fn choice(text: &str, speaker: &str, names: &[&str]) -> Option<Intent> {
    let body = text.trim_end_matches('?').trim();
    match body {
        "who do you believe"
        | "who do you trust"
        | "who's lying"
        | "who is lying"
        | "who can i believe"
        | "who can i trust"
        | "who do you think is right"
        | "who should i believe"
        | "who do i believe"
        | "who should i trust"
        | "who's telling the truth"
        | "who is telling the truth"
        | "who's right"
        | "who is right"
        | "why do they disagree"
        | "what did each of them say"
        | "what did they each say"
        | "what did they both say"
        | "compare their stories"
        | "compare their accounts"
        | "what are the two versions"
        | "what's the difference"
        | "how do their stories differ"
        | "whose story should i believe" => return Some(Intent::Compare),
        "who did i believe in the end"
        | "who did i back"
        | "who did i go with"
        | "who did i believe"
        | "who did i trust"
        | "who did i pick"
        | "who did i choose"
        | "who did i side with"
        | "whose side did i take"
        | "whose side am i on"
        | "whose story did i believe"
        | "what did i decide"
        | "did i take a side"
        | "did i pick a side"
        | "did i decide" => return Some(Intent::Recall),
        _ => {}
    }
    if text.contains(['?', '"']) {
        return None;
    }
    match body {
        "i believe neither"
        | "i trust neither"
        | "i believe neither of them"
        | "i trust neither of them"
        | "i don't believe either of them"
        | "i don't trust either of them"
        | "i don't believe either"
        | "i don't trust either"
        | "i think they're both wrong"
        | "i think they are both wrong"
        | "they're both wrong"
        | "they are both wrong"
        | "neither of them is telling the truth"
        | "i don't buy either story"
        | "i believe neither account"
        | "i believe neither story" => return Some(Intent::RejectBoth),
        "i'm not sure who to believe"
        | "i need time to think"
        | "i'm not ready to decide"
        | "i'm still thinking it over"
        | "i haven't made up my mind"
        | "i'm not taking a side"
        | "i need more evidence"
        | "i'm not picking sides"
        | "i can't pick a side"
        | "neither yet"
        | "i'm not choosing yet"
        | "i'm still torn"
        | "i can't tell who to believe"
        | "i'm not ready to choose"
        | "i am not ready to choose"
        | "i'm still undecided"
        | "i'm undecided"
        | "i haven't decided"
        | "i haven't decided yet"
        | "i can't decide"
        | "i can't choose"
        | "i need more time to decide"
        | "i'm staying neutral"
        | "i'm not taking sides"
        | "i won't take sides"
        | "i don't know who to believe"
        | "i'm on the fence"
        | "i'm holding off"
        | "neither of them"
        | "neither for now"
        | "neither"
        | "i take it back"
        | "i take back my choice"
        | "no one yet" => {
            return Some(Intent::Decide(None));
        }
        _ => {}
    }
    let body = explained_choice(body)?;
    let chosen = if let Some(target) = [
        "i believe ",
        "i trust ",
        "i still believe ",
        "i still trust ",
        "i'm backing ",
        "i'll side with ",
        "i'll back ",
        "i back ",
        "i'm with ",
        "i side with ",
        "i'm siding with ",
        "i choose ",
        "i'll go with ",
        "i'm going with ",
        "i think i'll go with ",
        "i'm leaning toward ",
        "i'm leaning towards ",
        "i'm leaning more toward ",
        "i'll trust ",
        "i'll believe ",
        "i'm inclined to believe ",
        "i'm inclined to trust ",
    ]
    .iter()
    .find_map(|prefix| body.strip_prefix(prefix))
    {
        let target = target
            .strip_suffix(" for now")
            .or_else(|| target.strip_suffix(" instead"))
            .unwrap_or(target);
        if let Some((first, other)) = target
            .split_once(" over ")
            .or_else(|| target.split_once(", not "))
            .or_else(|| target.split_once(" rather than "))
        {
            let preferred = person(first, speaker, names)?;
            let rival = person(other, speaker, names)?;
            return (preferred != rival).then(|| Intent::Prefer(preferred.into(), rival.into()));
        }
        ["'s story", "'s version", "'s account", "'s word", "'s side"]
            .iter()
            .find_map(|end| target.strip_suffix(end))
            .unwrap_or(target)
    } else if let Some(target) = body.strip_prefix("i find ") {
        target.strip_suffix(" more believable").or_else(|| target.strip_suffix(" more convincing"))?
    } else if let Some(target) = body.strip_prefix("i think ") {
        target
            .strip_suffix(" is right")
            .or_else(|| target.strip_suffix(" is telling the truth"))
            .or_else(|| convincing_source(target))?
    } else if let Some(target) =
        body.strip_prefix("i'll take ").or_else(|| body.strip_prefix("i'm taking "))
    {
        target.strip_suffix("'s side").or_else(|| target.strip_suffix("'s word for it"))?
    } else {
        body.strip_suffix(" has my vote")
            .or_else(|| body.strip_suffix(" gets my vote"))
            .or_else(|| convincing_source(body))?
    };
    Some(Intent::Decide(Some(person(chosen, speaker, names)?.into())))
}

fn convincing_source(text: &str) -> Option<&str> {
    let text = text.strip_suffix(" to me").unwrap_or(text);
    let who = [
        " sounds more convincing",
        " sounds more believable",
        " seems more credible",
        " makes more sense",
    ]
    .iter()
    .find_map(|ending| text.strip_suffix(ending))?;
    ["'s version", "'s account", "'s story"]
        .iter()
        .find_map(|suffix| who.strip_suffix(suffix))
        .or(Some(who))
}

fn direction(text: &str) -> Option<(&str, &'static str)> {
    let (rest, last) = text.rsplit_once(' ').unwrap_or(("", text));
    let head = |tail: &str| rest.strip_suffix(tail).map(str::trim_end);
    match last {
        "left" | "right" => Some((
            head(" to the").or_else(|| head(" to")).unwrap_or(rest),
            if last == "left" { "left" } else { "right" },
        )),
        "clockwise" if rest.ends_with(" counter") || rest.ends_with(" anti") => {
            Some((head(" counter").or_else(|| head(" anti"))?, "counterclockwise"))
        }
        "clockwise" => Some((rest, "clockwise")),
        "counterclockwise" | "counter-clockwise" | "anticlockwise" | "anti-clockwise" => {
            Some((rest, "counterclockwise"))
        }
        "you" | "me" => Some((
            head(" toward").or_else(|| head(" towards")).or_else(|| head(" to"))?,
            if last == "me" { "toward me" } else { "toward you" },
        )),
        "way" if rest.ends_with(" my") => Some((head(" my")?, "toward me")),
        "way" if rest.ends_with(" your") => Some((head(" your")?, "toward you")),
        _ => None,
    }
}

fn object(text: &str) -> Option<String> {
    let target = text
        .strip_prefix("the ")
        .or_else(|| text.strip_prefix("a "))
        .or_else(|| text.strip_prefix("an "))
        .unwrap_or(text);
    let terms = target.split_whitespace().collect::<Vec<_>>();
    if !(1..=3).contains(&terms.len())
        || terms.iter().any(|word| {
            !word.chars().all(|c| c.is_alphanumeric() || c == '-')
                || matches!(
                    *word,
                    "but"
                        | "and"
                        | "please"
                        | "unless"
                        | "was"
                        | "were"
                        | "turn"
                        | "rotate"
                        | "said"
                        | "says"
                        | "might"
                        | "could"
                        | "will"
                        | "may"
                        | "not"
                        | "never"
                        | "if"
                        | "maybe"
                        | "possibly"
                        | "before"
                        | "after"
                        | "instead"
                        | "or"
                        | "then"
                        | "when"
                        | "without"
                        | "to"
                        | "toward"
                        | "towards"
                        | "it"
                        | "again"
                        | "by"
                        | "as"
                        | "he"
                        | "she"
                        | "they"
                        | "i"
                        | "you"
                        | "we"
                        | "my"
                        | "your"
                        | "left"
                        | "right"
                        | "clockwise"
                        | "counterclockwise"
                )
        })
    {
        return None;
    }
    Some(target.into())
}

/// Only completed directional turns can be compared to a reported turn.
/// The caller has already stripped helper-specific prefixes from the task.
pub(super) fn performance(task: &str, helper: &str) -> Option<Report> {
    let lower = task.trim().trim_end_matches(['.', '!']).to_lowercase();
    let (verb, rest) = lower.split_once(' ')?;
    if !matches!(verb, "turn" | "rotate") {
        return None;
    }
    let (item, way) = direction(rest)?;
    Some(Report {
        teller: helper.into(),
        actor: helper.into(),
        object: object(item)?,
        direction: way.into(),
    })
}

// Keep the two clauses together. Only an explicit teller can supply the
// second version. “She” and “it” can carry over within this sentence.
fn report(text: &str, speaker: &str, names: &[&str], previous: Option<&Report>) -> Option<Report> {
    let text = text.trim_end_matches([',', '.', '!', ';']);
    let (source, claim) = [
        " told me ",
        " tells me ",
        " said ",
        " says ",
        " claims ",
        " claimed ",
        " insists ",
        " insisted ",
        " reports ",
        " reported ",
        " swears ",
        " swore ",
        " saw ",
        " watched ",
    ]
    .iter()
    .find_map(|verb| {
        let (who, claim) = text.split_once(verb.trim_end())?;
        let claim = claim.strip_prefix(' ').or_else(|| claim.strip_prefix(", "))?;
        Some((who, claim))
    })
    .or_else(|| text.strip_prefix("i heard ")?.split_once(" say "))
    .or_else(|| text.strip_prefix("according to ")?.split_once(", "))?;
    let teller = person(source, speaker, names)?;
    let claim = claim.strip_prefix("that ").unwrap_or(claim);
    let quote = claim.strip_prefix('"').and_then(|q| q.strip_suffix('"'));
    let claim = quote.unwrap_or(claim).trim_end_matches(['.', '!']);
    let (action, way) = direction(claim)?;
    // In a direct quote “me” would refer to the quoted speaker.
    if quote.is_some() && matches!(way, "toward me" | "toward you") {
        return None;
    }
    let (actor, item) = if action.is_empty() {
        let prior = previous?;
        (prior.actor.clone(), prior.object.clone())
    } else {
        let (subject, item) = [" turned ", " rotated ", " turn ", " rotate "]
            .iter()
            .find_map(|verb| action.split_once(verb))?;
        let actor = match subject {
            "i" if quote.is_some() => teller,
            "she" | "he" | "they" if quote.is_none() => previous.map_or(teller, |r| r.actor.as_str()),
            _ => person(subject, speaker, names)?,
        };
        let item = match item {
            "it" => previous?.object.clone(),
            _ => object(item)?,
        };
        (actor.to_owned(), item)
    };
    Some(Report { teller: teller.into(), actor, object: item, direction: way.into() })
}

pub(super) fn parse(text: &str, speaker: &str, names: &[&str]) -> Option<Intent> {
    if text.len() > 512 || text.contains(['\r', '\n']) {
        return None;
    }
    let lower = text.to_lowercase().replace('’', "'").replace(['“', '”'], "\"");
    let normalized = lower.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut body = normalized.trim_end_matches(['.', '!']);
    if let Some((address, rest)) = body.split_once(", ") {
        if person(address, speaker, names) == Some(speaker) {
            body = rest;
        }
    }
    for lead in [
        "on second thought",
        "on second thoughts",
        "i changed my mind",
        "i've changed my mind",
        "actually",
        "no",
        "wait",
        "okay",
        "well",
        "honestly",
        "for now",
        "i think",
        "after all",
    ] {
        if let Some(tail) = body.strip_prefix(lead).and_then(|s| s.strip_prefix([',', '.'])) {
            body = tail.trim_start();
            break;
        }
    }
    if let Some(intent) = choice(body, speaker, names) {
        return Some(intent);
    }
    // A comparison may be attached to a complete disagreement. A rising
    // inflection on either individual statement is still a question.
    let pair_only = body.ends_with('?');
    if pair_only {
        let (statements, ask) = body.rsplit_once(". ").or_else(|| body.rsplit_once("; "))?;
        if choice(ask, speaker, names) != Some(Intent::Compare) {
            return None;
        }
        body = statements;
    }
    if body.contains('?') {
        return None;
    }
    let pair = [" but ", " whereas ", " while ", " and ", "; ", ". ", ", "]
        .iter()
        .filter_map(|separator| body.split_once(separator))
        .chain(body.find("\" ").map(|position| (&body[..position + 1], &body[position + 2..])))
        .find_map(|(first, second)| {
            let a = report(first, speaker, names, None)?;
            let b = report(second, speaker, names, Some(&a))?;
            Some(vec![a, b])
        });
    if let Some(reports) = pair {
        return Some(Intent::Reports(reports));
    }
    if pair_only {
        return None;
    }
    Some(Intent::Reports(vec![report(body, speaker, names, None)?]))
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAST: &[&str] = &["Cleo Moss", "Bo Wren", "Eli Fen", "Juni Fen"];

    fn read(line: &str) -> Option<Intent> {
        parse(line, "Bo Wren", CAST)
    }

    #[test]
    fn a_report_has_a_teller_and_an_actor() {
        let turns = [
            Report {
                teller: "Cleo Moss".into(),
                actor: "Cleo Moss".into(),
                object: "drawing".into(),
                direction: "left".into(),
            },
            Report {
                teller: "Eli Fen".into(),
                actor: "Cleo Moss".into(),
                object: "drawing".into(),
                direction: "right".into(),
            },
        ];
        for line in [
            "Cleo says she turned the drawing left, but Eli says she turned it right.",
            "Cleo says she turned the drawing left, but Eli says she turned it right. Who should I believe?",
            "Cleo Moss told me that she rotated the drawing to the left. Eli Fen claims Cleo turned the drawing to the right.",
            "Bo, Cleo said, “I turned the drawing left.” Eli says right.",
            "Cleo said she turned the drawing left; Eli says she rotated it right!",
            "According to Cleo, she turned the drawing left, whereas Eli said Cleo turned it right.",
        ] {
            assert_eq!(read(line), Some(Intent::Reports(turns.to_vec())), "{line}");
        }
        assert_eq!(
            read("Cleo says she turned the drawing left."),
            Some(Intent::Reports(vec![turns[0].clone()]))
        );
        assert_eq!(
            read("Eli says Cleo turned the drawing right."),
            Some(Intent::Reports(vec![turns[1].clone()]))
        );
    }

    #[test]
    fn concrete_performance_needs_one_complete_direction_and_task() {
        let actual = performance("rotate the drawing to the left", "Cleo Moss").unwrap();
        assert_eq!(read("Cleo says she turned the drawing left"), Some(Intent::Reports(vec![actual])));
        for bad in [
            "point the drawing left",
            "turn the drawing left or right",
            "turn it left",
            "rotate the drawing right if ready",
            "don't turn the drawing left",
        ] {
            assert_eq!(performance(bad, "Cleo Moss"), None, "{bad}");
        }
    }

    #[test]
    fn reports_resolve_the_cast_and_keep_direction_separate() {
        let names = ["Fern Vale", "Sol Fen", "Pip Arden"];
        for (claim, expected) in [
            ("I heard Pip say Fern rotated the paper swatch counter-clockwise.", "counterclockwise"),
            ("Pip told me that Fern turned the paper swatch towards me.", "toward me"),
            ("Sol, Pip reports Fern turned the paper swatch clockwise.", "clockwise"),
            ("Pip says Fern turned the paper swatch your way.", "toward you"),
        ] {
            let Some(Intent::Reports(reports)) = parse(claim, "Sol Fen", &names) else {
                panic!("{claim}")
            };
            assert_eq!(
                reports,
                [Report {
                    teller: "Pip Arden".into(),
                    actor: "Fern Vale".into(),
                    object: "paper swatch".into(),
                    direction: expected.into()
                }]
            );
        }
    }

    #[test]
    fn a_new_choice_can_reverse_or_withdraw_a_prior_one() {
        for (phrase, chosen) in [
            ("I believe Cleo", "Cleo Moss"),
            ("I trust Bo", "Bo Wren"),
            ("I’m leaning toward Eli.", "Eli Fen"),
            ("I believe you.", "Bo Wren"),
            ("On second thought, I'm going with Bo.", "Bo Wren"),
            ("I changed my mind. I believe Cleo.", "Cleo Moss"),
            ("Actually, I’ll take Eli’s word for it.", "Eli Fen"),
            ("I side with Juni Fen", "Juni Fen"),
            ("I think Eli is right.", "Eli Fen"),
            ("Bo, I believe Cleo’s version.", "Cleo Moss"),
            ("Cleo has my vote!", "Cleo Moss"),
        ] {
            assert_eq!(read(phrase), Some(Intent::Decide(Some(chosen.into()))), "{phrase}");
        }
        assert_eq!(
            read("I trust Bo over Cleo."),
            Some(Intent::Prefer("Bo Wren".into(), "Cleo Moss".into()))
        );
        for draft in [
            "I’m not ready to choose.",
            "I haven't decided yet",
            "I need more evidence.",
            "I don’t know who to believe.",
        ] {
            assert_eq!(read(draft), Some(Intent::Decide(None)), "{draft}");
        }
    }

    #[test]
    fn a_brief_reason_does_not_become_a_report_or_a_second_choice() {
        let vote = Some(Intent::Decide(Some("Cleo Moss".into())));
        assert_eq!(read("I believe Cleo because she was closer."), vote);
        assert_eq!(read("I still trust Cleo because she had a better view."), vote);
        assert_eq!(
            parse(
                "I trust Pip because of the angle.",
                "Sol Fen",
                &["Pip Arden", "Sol Fen", "Fern Vale"]
            ),
            Some(Intent::Decide(Some("Pip Arden".into())))
        );
        for text in [
            "I believe Cleo because she wasn't closer.",
            "I believe Cleo because of the angle?",
            "I believe Cleo because she was closer. I choose Eli.",
            "I believe Cleo because she was closer if she was there.",
            "I believe Cleo because she was closer, but I trust Eli.",
            "I believe Cleo because she was closer. Turn the drawing right.",
            "I believe Cleo because she was closer and tell Bo.",
            "I trust Eli because of the angle unless Cleo was closer.",
            "I believe Cleo because I might have seen what happened.",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn rejecting_both_differs_from_holding_off() {
        for text in [
            "I don’t believe either of them.",
            "I believe neither",
            "I trust neither.",
            "I think they’re both wrong.",
            "Neither of them is telling the truth.",
            "I don’t trust either of them.",
            "I don’t buy either story.",
        ] {
            assert_eq!(read(text), Some(Intent::RejectBoth), "{text}");
        }
        for text in ["Neither for now.", "I'm not ready to choose.", "I'm staying neutral."] {
            assert_eq!(read(text), Some(Intent::Decide(None)), "{text}");
        }
        for text in [
            "What if I believe neither?",
            "I trust neither?",
            "I don't believe Cleo.",
            "I don't think they're both wrong.",
            "I believe neither, unless Cleo comes back.",
            "I think they're both wrong. Tell Cleo to move.",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn credibility_judgments_require_a_single_known_source() {
        for (text, name) in [
            ("Cleo sounds more convincing.", "Cleo Moss"),
            ("Eli’s version makes more sense to me.", "Eli Fen"),
            ("I find Cleo more believable.", "Cleo Moss"),
            ("I think Eli Fen's account sounds more convincing.", "Eli Fen"),
        ] {
            assert_eq!(read(text), Some(Intent::Decide(Some(name.into()))), "{text}");
        }
        for text in [
            "She sounds more convincing.",
            "Eli's version makes more sense to me?",
            "Cleo sounds more convincing if you squint.",
            "I don't find Cleo more believable.",
            "I find Cleo more believable, but I trust Eli.",
            "Cleo sounds more convincing. Go left.",
        ] {
            assert_eq!(read(text), None, "{text}");
        }
    }

    #[test]
    fn questions_keep_the_choice_open() {
        for draft in [
            "Who should I believe?",
            "Who do I believe?",
            "Why do they disagree?",
            "What did each of them say?",
        ] {
            assert_eq!(read(draft), Some(Intent::Compare), "{draft}");
        }
        for draft in ["Who did I believe?", "Whose side did I take?", "What did I decide?"] {
            assert_eq!(read(draft), Some(Intent::Recall), "{draft}");
        }
    }

    #[test]
    fn ambiguity_denials_instructions_and_hypotheticals_stay_out() {
        for draft in [
            "I trust Cleo over Pip",
            "Cleo didn’t say she turned the drawing left.",
            "I trust nobody but Cleo?",
            "I don't trust Cleo.",
            "If I trusted Cleo, I'd ask her.",
            "I believe Cleo turned the drawing right.",
            "If I said I believe Bo",
            "I trust Bo, or maybe Eli.",
            "I trust Cleo to handle this.",
            "I think Bo should go first.",
            "I think I'll ask Bo.",
            "Cleo would have said she turned the drawing left.",
            "What if Cleo says she rotated the drawing left?",
            "I told Eli she turned the drawing left.",
            "I saw Cleo turn the drawing left.",
            "Cleo turned the drawing right.",
            "Cleo told me she didn't turn the drawing right.",
            "Cleo says she turned the drawing left or right.",
            "Cleo says she might have turned the drawing left.",
            "Cleo says she turned the drawing left, but Eli disagrees.",
            "Cleo says she turned it left.",
            "Eli said I turned the drawing right.",
            "Eli says Cleo turned the drawing right?",
            "Cleo told me to turn the drawing left.",
            "I would believe Bo.",
            "Cleo says she turned the drawing right if I believe her.",
            "Cleo says she turned the drawing left. Who should I believe?",
            "Cleo says she turned the drawing left? Eli says right. Who should I believe?",
            "Cleo says she turned the drawing left but Eli says right. Who did I believe?",
        ] {
            assert_eq!(read(draft), None, "{draft}");
        }
        assert_eq!(parse("I believe Eli", "Bo Wren", &["Eli Fen", "Eli Hyde"]), None);
        assert_eq!(parse("I believe Eli", "Bo Wren", &["Eli Fen", "Eli Fen"]), None);
    }
}
