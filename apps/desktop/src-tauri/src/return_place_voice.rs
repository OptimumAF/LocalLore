use super::*;

struct Speech<'a> {
    step: &'a str,
    title: &'a str,
    direction: &'a str,
    form: &'a str,
}

fn speech(intent: &str) -> Option<Speech<'static>> {
    let (step, title, direction, form) = match intent {
        "place_advice" => (
            "advice_place_relay", "An option for the people waiting",
            "Answer the question about the people who are losing time. What small arrangement could let one person leave and come back for their turn? Offer an option, without making a promise or guessing when the work will be finished.",
            r"^(I could (hold|save|keep) (one place|a place) for someone who|One person could leave now and come back for) [^,.!?\n]{4,67}\.$",
        ),
        "place_terms" => (
            "offer_place_relay", "Terms for a return place",
            "You decide whose turn you personally honor. Consider the visitor's actual proposal. You may keep one place if the same person can be recognized on return, ask the visitor to recognize them, or decline and explain your objection. Everyone else keeps their own choice. State only your terms.",
            r"^(I'll hold one place if (you|I|we) (recognize them|can recognize them)|I can keep one place if (you|I|we) (recognize them|can recognize them)|I can't hold a place because) [^,.!?\n]{3,67}\.$",
        ),
        "place_announce" => (
            "announce_place_relay", "The waiting group heard the offer",
            "You are one person at the back of this line. The visitor has come to offer a single place that one person can reclaim on return. You have been standing here and would like your time back. Decide whether to use it or stay, in your own words. You speak only for yourself.",
            r"^(I'll take that offer and come back|I'll come back for my place|I can leave and come back|I'd rather stay here)(\.| [^,.!?\n]{3,55}\.)$",
        ),
        "place_role" => (
            "assign_place_relay", "Responsibility for the return",
            "You saw this visitor explain your terms and someone take up the offer. That acquaintance now matters to a different job. Do you want the visitor to recognize that person when they come back, leaving you free for your work, or would you rather check the return yourself? Answer for yourself.",
            r"^(I'll trust you to recognize|You can recognize|I'd rather recognize|I'll recognize) (the person who left|the returning person|them)(\.| (when|as|if) [^,.!?\n]{3,50}\.)$",
        ),
        "place_signal" => (
            "signal_place_relay", "A discreet signal for the return",
            "The visitor proposes to recognize the person who left and give you a quiet signal. Decide whether you are willing to wait for the visitor’s signal before restoring the place. Speak to the visitor, not to the person who is away. Do not promise that the underlying work is finished.",
            r"^(I'll wait for your (signal|word)|I can wait for your (signal|word)|I can't agree to that because) [^,.!?\n]{3,64}\.$",
        ),
        "place_arrival" => (
            "arrive_place_relay", "The returning person is waiting",
            "The person has come back. Your visitor has not given you the agreed signal. Keep the place reserved and say what you still need from the visitor.",
            r"^(I'm waiting for your (signal|word)|I still need your (signal|word)|I'll wait for your (signal|word))(\.| before (I give them their place|they take their place)\.)$",
        ),
        "place_return" => (
            "return_place_relay", "Return place resolved",
            "The person who left has returned and been recognized under your actual agreement. Speak to them and honor their place. You can restore the turn. The underlying work still has an uncertain result. Do not promise goods, times or a finished job.",
            r"^(Your place is still (yours|here)|You can take your place (again|now)|I kept your place)(\.| [^,.!?\n]{3,50}\.)$",
        ),
        // This account must reflect who actually left or stayed and who was
        // entrusted. Use the projected account if generation cannot match it.
        "place_recall" => (
            "recall_place_relay", "Account of the return place",
            "In one sentence answer from your actual last exchange and your own involvement. Say whose turn or responsibility it was. Preserve what is still unknown.",
            r"^(I saw|I heard|I agreed|I asked|I kept|We agreed) [^.!?\n]{5,96}\.$",
        ),
        _ => return None,
    };
    Some(Speech {
        step,
        title,
        direction,
        form,
    })
}

pub(super) fn interpret(
    scene: &WayfindingScene,
    draft: &str,
    profile: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
    preview: &mut impl FnMut(&str, &str) -> Option<String>,
) -> Option<CreatorInterpretation> {
    let work = scene.division.as_ref()?;
    let mut spec = speech(work.relay_intent.as_deref()?)?;
    let relay = work.relay.as_ref()?;
    let arrangement = relay.place_offer.as_ref()?;
    // A hypothetical mention of an agreed word asks about the existing terms.
    // Show their source-linked account; it neither sends the signal nor invents new terms.
    if spec.step == "recall_place_relay" && arrangement.return_signal.is_some() {
        return Some(CreatorInterpretation::AuthoredFallback {
            reason: Fallback::Grounded,
        });
    }
    let member_speaks = spec.step == "announce_place_relay";
    let context = if member_speaks {
        // The people being addressed hear the offer. The holder's private
        // inspection and the player's earlier conversations stay out of it.
        if arrangement.individual {
            spec.title = "One person heard the offer";
        }
        let invitation = draft
            .split_once('“')
            .and_then(|(_, s)| s.rsplit_once('”').map(|(s, _)| s))
            .or_else(|| {
                draft
                    .split_once('‘')
                    .and_then(|(_, s)| s.rsplit_once('’').map(|(s, _)| s))
            })
            .or_else(|| {
                draft
                    .split_once('"')
                    .and_then(|(_, s)| s.split_once('"').map(|(s, _)| s))
            })
            .or_else(|| draft.split_once(':').map(|(_, s)| s))
            .or(arrangement.condition.as_deref());
        let perspective = if arrangement.member_reply.is_some() && arrangement.volunteer.is_none() {
            "Someone else chose to stay. Now you are the next person being asked. You have something else to do today. Decide for yourself whether the offer gives you enough assurance to leave for a while."
        } else {
            "You have spent a long time here, and would like to know whether your turn is safe."
        };
        format!("Location: {}. The holder agreed: {}. The public invitation in the visitor's own words: {}. {} {} Answer in one complete sentence.",
            scene.here, json!(arrangement.condition), json!(invitation), perspective, spec.direction)
    } else {
        let circumstances = match spec.step {
            "advice_place_relay" | "offer_place_relay" =>
                "You cannot promise a time for your usual work. The visitor is asking about the order in which people will be served.".to_owned(),
            "return_place_relay" => format!(
                "{} is responsible for recognizing the returning person. One place was kept for them. They are here now. Speak directly to the person who is back in line.",
                arrangement.assigned_to.as_deref()?),
            _ => format!("Agreed terms: {}. This person said: {}. Who is responsible for recognizing them: {}. Has their turn been restored? {}.",
                json!(arrangement.condition), json!(arrangement.member_reply), json!(arrangement.assigned_to), arrangement.returned),
        };
        format!(
            "You are {} at {}. {} {} The visitor says: {}. {} Give one complete spoken sentence.",
            scene.speaker,
            scene.here,
            scene.disposition,
            circumstances,
            json!(draft),
            spec.direction
        )
    };
    // Try the speaker's own wording first. If the engine cannot read a
    // commitment in it, give the model a narrower second chance before Send.
    for words in [
        json!({"type":"string","maxLength":180}),
        json!({"type":"string","pattern":spec.form}),
    ] {
        let schema = json!({"type":"object", "properties":{"reply":words},
            "required":["reply"], "additionalProperties":false});
        let raw = generate(Generation {
            role: Role::Narrator,
            prompt: context.clone(),
            schema: Some(schema),
            max_tokens: 86,
        });
        let Some(value) = raw
            .ok()
            .and_then(|raw| serde_json::from_str::<Value>(&raw).ok())
        else {
            continue;
        };
        let Some(line) = value["reply"].as_str().map(str::trim).filter(|line| {
            let last_word = line
                .trim_end_matches(['.', '!', '?'])
                .split_whitespace()
                .last();
            line.split_whitespace().count() >= 2
                && line.len() <= 240
                && spoken_question::displayable_speech(line, &scene.own_persona)
                && !(spec.step == "assign_place_relay"
                    && arrangement.condition.as_deref() == Some(*line))
                && !line.chars().any(char::is_control)
                && !matches!(last_word, Some("the" | "a" | "an" | "of" | "to" | "and"))
        }) else {
            continue;
        };
        let line = if member_speaks {
            format!("Someone in the line: “{line}”")
        } else if spec.step == "signal_place_relay"
            && [
                "i'll wait for your",
                "i can wait for your",
                "i will wait for your",
                "i'll listen for your",
                "use your signal",
            ]
            .iter()
            .any(|opening| line.to_lowercase().starts_with(opening))
        {
            let cue = arrangement.proposed_return_signal(draft)?;
            if line.to_lowercase().contains(&cue) {
                line.to_owned()
            } else {
                format!("{line} Your signal is “{cue}”.")
            }
        } else {
            line.to_owned()
        };
        let wire = json!({"act":"respond","original":draft,"basis":draft,"line":line,
            "division":{"step":spec.step,"source":work.source}});
        let text = format!("Open scene: {wire}");
        if preview(&text, spec.title).as_deref() == Some(spec.title) {
            return Some(CreatorInterpretation::LocalModel {
                candidate: CreatorActionCandidate {
                    label: spec.title.into(),
                    text,
                },
                model_profile: profile.into(),
            });
        }
    }
    Some(CreatorInterpretation::AuthoredFallback {
        reason: Fallback::Grounded,
    })
}
