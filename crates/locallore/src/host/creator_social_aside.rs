//! An apology or a playful comparison needs a social response, not an agenda
//! summary. Neither kind of line grants permission or establishes a new event.
use super::{wayfinding::gratitude_only, words, CreatorVoiceContext};
use serde_json::{json, Value};

enum Aside {
    Gratitude,
    Apology,
    Playful(Option<String>),
}

impl CreatorVoiceContext {
    fn aside(&self) -> Option<Aside> {
        if self.protected
            || self.accepted_reply.is_some()
            || !self.accepted_outcomes.is_empty()
            || self.fixed_gameplay_reply
            || self.player_self_description.is_some()
        {
            return None;
        }
        if gratitude_only(&self.player_words, self.speaker()) {
            return Some(Aside::Gratitude);
        }
        let line = self.player_words.trim().to_lowercase().replace('’', "'");
        if [
            "i'm sorry",
            "i am sorry",
            "my apologies",
            "i owe you an apology",
            "i apologize",
            "i apologise",
        ]
        .iter()
        .any(|p| {
            line.strip_prefix(p)
                .is_some_and(|s| s.is_empty() || s.starts_with([' ', '.', '!', ',']))
        }) {
            return Some(Aside::Apology);
        }
        let tokens: Vec<_> = words(&line).collect();
        let token = |i: usize| tokens.get(i).map(String::as_str);
        // Personification in a playful question: infer a figure of speech
        // from the action AND the phrasing, never record the object's speech.
        let personifies = |w: &str| {
            matches!(
                w,
                "ask"
                    | "demand"
                    | "swear"
                    | "testify"
                    | "complain"
                    | "file"
                    | "apologize"
                    | "apologise"
                    | "graduate"
                    | "grade"
                    | "enroll"
                    | "protest"
                    | "object"
                    | "sign"
                    | "resign"
                    | "expect"
                    | "want"
            )
        };
        let question = line.ends_with('?');
        if question
            && matches!(
                token(0),
                Some("did" | "does" | "would" | "can" | "could" | "will" | "is")
            )
            && matches!(token(1), Some("the" | "that" | "our" | "this"))
        {
            if let Some(verb) = tokens.iter().position(|w| personifies(w)) {
                let end = (2..verb)
                    .find(|i| {
                        matches!(
                            token(*i),
                            Some("just" | "really" | "also" | "actually" | "now")
                        )
                    })
                    .unwrap_or(verb);
                if (3..=5).contains(&end)
                    && (end != verb || line.contains("of its own") || line.contains("itself"))
                {
                    return Some(Aside::Playful(Some(tokens[2..end].join(" "))));
                }
            }
        }
        if question
            && token(0) == Some("if")
            && line.contains(',')
            && tokens
                .iter()
                .any(|w| matches!(w.as_str(), "could" | "would" | "were"))
            && tokens.iter().any(|w| personifies(w))
            && !tokens
                .get(1)
                .is_some_and(|w| matches!(w.as_str(), "i" | "we" | "you" | "he" | "she" | "they"))
        {
            return Some(Aside::Playful(None));
        }
        [
            "just kidding",
            "only joking",
            "i'm joking",
            "bad pun",
            "terrible pun",
            "poor joke",
            "joking aside",
        ]
        .iter()
        .any(|p| line.contains(p))
        .then_some(Aside::Playful(None))
    }

    pub fn aside_brief(&self) -> Option<Value> {
        let tone = match self.aside()? {
            Aside::Gratitude => "They thanked you. Acknowledge it briefly in your own voice. Give them room to choose what to do next. Do not propose new work, ask a follow-up question, or make promises.",
            Aside::Apology => "Acknowledge the apology in your own voice. Acknowledging it need not pardon conduct or change an agreement.",
            Aside::Playful(_) => "The speaker is teasing. Give a short wry or amused reply to their image. Keep it clearly a joke. Do not explain what actually happened or recite an agenda.",
        };
        Some(json!({ "speaker": self.speaker(), "comment": self.player_words, "delivery": tone }))
    }

    pub(super) fn aside_fallback(&self) -> Option<String> {
        let short = self
            .example_style
            .as_ref()
            .is_some_and(|s| s.contains("clipped"));
        Some(match self.aside()? {
            Aside::Gratitude if short => "You're welcome.".into(),
            Aside::Gratitude => "I'm glad that helped.".into(),
            Aside::Apology if short => "Heard. What would you do differently?".into(),
            Aside::Apology => {
                "Thank you for telling me. What would you like us to do differently?".into()
            }
            Aside::Playful(Some(actor)) if short => format!("Let the {actor} ask me in person."),
            Aside::Playful(Some(actor)) => {
                format!("And here I thought the {actor} had enough to do already.")
            }
            Aside::Playful(None) if short => "Ha. I'd like to see that.".into(),
            Aside::Playful(None) => "You nearly got me to take that seriously.".into(),
        })
    }

    pub(super) fn supports_aside(&self, reply: &str) -> Option<bool> {
        let kind = self.aside()?;
        let line = reply.to_lowercase().replace('’', "'");
        let sentences = line.split_terminator(['!', '?', '.']).count();
        if sentences > 2 || reply.chars().count() > 140 {
            return Some(false);
        }
        // A generated aside can speak to the feeling or the imaginary image.
        // A new asserted action, recalled history or permission is ineligible.
        Some(match kind {
            Aside::Gratitude => {
                [
                    "you're welcome",
                    "glad",
                    "kind of you",
                    "i appreciate",
                    "my pleasure",
                    "of course",
                    "no trouble",
                    "thank you",
                ]
                .iter()
                .any(|marker| line.contains(marker))
                    && !line.contains('?')
                    && ![
                        "let's ",
                        "we could ",
                        "we should ",
                        "i promise",
                        "i saw ",
                        "we did ",
                    ]
                    .iter()
                    .any(|marker| line.contains(marker))
            }
            Aside::Apology => {
                [
                    "thank you",
                    "thanks",
                    "i hear you",
                    "i appreciate",
                    "i'm listening",
                    "apology",
                ]
                .iter()
                .any(|p| line.contains(p))
                    && !["forgive", "forgotten", "we did", "you did", "you were"]
                        .iter()
                        .any(|p| line.contains(p))
            }
            Aside::Playful(_) => {
                let image: Vec<_> = words(&self.player_words).filter(|w| w.len() >= 4).collect();
                let topical = words(reply).any(|w| image.contains(&w));
                [
                    "i'd",
                    "if ",
                    "maybe ",
                    "imagine",
                    "i suppose",
                    "suppose ",
                    "i like",
                    "as if ",
                    "would",
                    "i hope",
                    "i wish",
                ]
                .iter()
                .any(|p| line.contains(p))
                    && topical
            }
        })
    }
}
