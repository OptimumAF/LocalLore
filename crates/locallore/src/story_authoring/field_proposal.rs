use super::words;

/// A model classification may only open a discussion. Running an experiment
/// and reporting a finding require separate turns validated by the engine.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ExperimentIdea {
    Response,
    Comparison,
}

impl ExperimentIdea {
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Response => "Discuss asking participants for voluntary responses",
            Self::Comparison => "Discuss an observational comparison",
        }
    }
    pub(crate) fn reading(self, draft: &str) -> String {
        format!("{}. {}", self.label(), draft)
    }
    pub(crate) fn from_reading(text: &str) -> Option<(Self, &str)> {
        [Self::Response, Self::Comparison]
            .into_iter()
            .find_map(|kind| {
                let draft = text.strip_prefix(kind.label())?.strip_prefix(". ")?;
                could_propose(draft).then_some((kind, draft))
            })
    }
    /// Offline literal reading for clear requests to sample participants, or
    /// for a request to compare observations. Other drafts remain speech.
    pub(crate) fn literal(draft: &str) -> Option<Self> {
        if !could_propose(draft) {
            return None;
        }
        let terms = words(draft).collect::<Vec<_>>();
        let any = |set: &str| terms.iter().any(|w| set.split_whitespace().any(|s| w == s));
        if any("ask invite invitees anyone volunteers willing participants")
            && any("responses replies reply respond answer answers signal signals respond")
        {
            Some(Self::Response)
        } else if any("compare contrast comparing comparisons test tally count measure record") {
            Some(Self::Comparison)
        } else {
            None
        }
    }
}

pub(crate) fn could_propose(draft: &str) -> bool {
    if draft.len() > 800 || draft.contains(['\n', ';', '"', '“', '”']) {
        return false;
    }
    let line = words(draft).collect::<Vec<_>>().join(" ");
    [
        "could we ",
        "could i ",
        "can we ",
        "what if ",
        "suppose ",
        "we could ",
        "i propose ",
        "i suggest ",
        "instead we could ",
        "instead could we ",
        "let s try ",
        "how about ",
        "my idea is ",
        "i would like to try ",
    ]
    .iter()
    .any(|p| line.starts_with(p))
        && ([
            " so ",
            " whether ",
            " see if ",
            " find out ",
            " by ",
            " instead ",
        ]
        .iter()
        .any(|p| line.contains(p))
            || line.split_whitespace().any(|w| {
                matches!(
                    w,
                    "test"
                        | "compare"
                        | "measure"
                        | "sample"
                        | "count"
                        | "tally"
                        | "experiment"
                        | "responses"
                        | "replies"
                        | "reply"
                        | "respond"
                        | "volunteers"
                )
            }))
}
