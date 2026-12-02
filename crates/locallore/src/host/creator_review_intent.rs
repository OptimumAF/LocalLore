//! A request to examine the player's work can name its purpose in many ways.
//! Ground the object and addressee first. Let the model interpret the purpose;
//! only the existing, previewed review may be offered as a reading.
use super::{
    creator_effects, preview_dialogue, CreatorActionCandidate, Engine, SituationCandidate,
};

pub(super) struct Review {
    pub candidate: SituationCandidate,
    pub explicit: bool,
}

pub(super) fn reading(engine: &Engine, speaker: &str, words: &[String]) -> Option<Review> {
    if words.len() > 45
        || words.iter().any(|w| {
            matches!(
                w.as_str(),
                "not" | "never" | "instead" | "unless" | "already" | "yesterday" | "don't" | "didn"
            )
        })
    {
        return None;
    }
    let has = |w: &str| words.iter().any(|t| t == w);
    let addressed = words
        .iter()
        .take(8)
        .any(|w| matches!(w.as_str(), "you" | "your" | "please" | "mind"))
        || has("thoughts")
        || has("feedback")
        || (has("eyes") || has("opinion"))
            && words
                .iter()
                .take(5)
                .any(|w| matches!(w.as_str(), "like" | "value" | "use" | "need" | "appreciate"));
    if !addressed {
        return None;
    }
    // Asking for a fact ABOUT a document, or asking the NPC to take custody
    // of it, is different from offering it to be read.
    if words.iter().any(|w| {
        matches!(
            w.as_str(),
            "lend"
                | "borrow"
                | "return"
                | "deliver"
                | "sign"
                | "stamp"
                | "destroy"
                | "erase"
                | "publish"
                | "copy"
                | "carry"
                | "hide"
                | "burn"
                | "promise"
                | "swear"
                | "teach"
        )
    }) {
        return None;
    }
    let artifact = (0..words.len()).find_map(|i| owned_work(&words[i..words.len().min(i + 4)]))?;
    let explicit = words.iter().any(|w| {
        matches!(
            w.as_str(),
            "eye"
                | "eyes"
                | "thoughts"
                | "feedback"
                | "opinion"
                | "scrutinize"
                | "proofread"
                | "skim"
                | "peruse"
                | "inspect"
                | "review"
                | "read"
                | "glance"
                | "check"
                | "critique"
                | "sense"
                | "comments"
        )
    }) || words.windows(2).any(|w| {
        matches!(
            (w[0].as_str(), w[1].as_str()),
            ("go", "over") | ("go", "through") | ("weigh", "in") | ("make", "of") | ("think", "of")
        )
    });
    let rendered = format!("Could you review my {artifact}?");
    let review_is_available = |text| {
        preview_dialogue(engine, speaker, text).is_some_and(|receipt| {
            creator_effects(&receipt).any(|fx| {
                fx.gameplay.iter().any(|g| {
                    g.trust.as_ref().is_some_and(|t| t.observer == speaker)
                        && matches!(
                            g.title.as_str(),
                            "A reading offered"
                                | "Private reading offered"
                                | "Another reader requested"
                                | "Witnessed reading offered"
                        )
                })
            })
        })
    };
    let text = if review_is_available(&rendered) {
        rendered
    } else {
        let generic = "Could you review my work?";
        if !review_is_available(generic) {
            return None;
        }
        generic.to_owned()
    };
    let name = &engine.state().actors.get(speaker)?.name;
    Some(Review {
        candidate: SituationCandidate {
            intent: "review_work",
            candidate: CreatorActionCandidate {
                label: format!("Ask {name} to read my {artifact}"),
                text,
            },
        },
        explicit,
    })
}

fn owned_work(phrase: &[String]) -> Option<&str> {
    if !matches!(phrase.first()?.as_str(), "my" | "these" | "our" | "this") {
        return None;
    }
    for w in &phrase[1..] {
        if matches!(
            w.as_str(),
            "notes"
                | "note"
                | "draft"
                | "pages"
                | "page"
                | "report"
                | "entry"
                | "log"
                | "account"
                | "proof"
                | "sketch"
                | "calculation"
                | "calculations"
                | "figures"
                | "plan"
                | "analysis"
                | "drawing"
                | "record"
                | "outline"
                | "translation"
                | "essay"
                | "writeup"
                | "transcript"
                | "work"
        ) {
            return Some(w);
        }
        if !matches!(
            w.as_str(),
            "first" | "rough" | "latest" | "working" | "final" | "written" | "own" | "new"
        ) {
            break;
        }
    }
    None
}
