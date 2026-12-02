//! The player supplies a possible procedure and a question about its outcome.
//! Neither the procedure nor the hypothesized outcome is an observation.
pub(super) fn procedure(line: &str) -> Option<&str> {
    let line = line.trim().strip_suffix('?')?.trim();
    if line.contains(['.', '!', '?', ';', '"', '“', '”', '\n', '\r', '<', '>', '`']) {
        return None;
    }
    let lower = line.to_ascii_lowercase();
    let start = [
        "could i ",
        "could we ",
        "can i ",
        "can we ",
        "what if i ",
        "what if we ",
        "suppose i ",
        "suppose we ",
    ]
    .iter()
    .find_map(|prefix| lower.strip_prefix(prefix).map(|_| prefix.len()))?;
    let rest = &lower[start..];
    // Find the transition from a suggested act to the observation the player
    // hopes to make. Keep the whole proposed setup, including a second person.
    let offset = rest.match_indices(' ').find_map(|(i, _)| {
        let clause = rest[i..].trim_start();
        let purpose = ["to ", "and ", "and then ", "so we can ", "so i can "]
            .iter()
            .filter_map(|p| clause.strip_prefix(p))
            .any(|s| {
                [
                    "tell ",
                    "hear ",
                    "see ",
                    "learn ",
                    "check ",
                    "find ",
                    "test ",
                    "compare ",
                    "measure ",
                    "observe ",
                    "distinguish ",
                    "determine ",
                ]
                .iter()
                .any(|verb| s.starts_with(verb))
            });
        purpose.then_some(i)
    })?;
    let method = line[start..start + offset]
        .trim()
        .trim_end_matches(',')
        .trim();
    (method.len() <= 130 && (2..=22).contains(&method.split_whitespace().count())).then_some(method)
}

pub(super) fn prompt(speaker: &str, question: &str, focus: &str) -> String {
    format!("Player's proposed check: {question}\nAs {speaker}, ask which comparison the player would make. Nothing has been tried. Begin EXACTLY: What would you compare. Finish the question in twelve words or fewer. Example wording: What would you compare the result with? {focus} Output JSON with one field called text.")
}

pub(super) fn supports(reply: &str, method: &str) -> bool {
    use super::words;
    let Some(body) = reply.strip_suffix('?') else {
        return false;
    };
    if body.contains(['.', '?', '!', ':', ';', '\n']) || body.len() > 90 {
        return false;
    }
    let ws: Vec<_> = words(body).collect();
    let starts = matches!(ws.as_slice(),[first,second,..] if
        matches!((first.as_str(),second.as_str()),("what","would")|("how","would")|("which","reference")|("what","comparison")|("what","reference")));
    let terms="a an the to i you we it its by as for on at in or and if with that this those these would could which what how your our compare comparison against baseline control reference use check choose repeat sample different difference distinguish tell apart expect result reading sound surface pattern change explain explanation";
    starts
        && ws.iter().any(|w| {
            matches!(
                w.as_str(),
                "reference"
                    | "control"
                    | "baseline"
                    | "compare"
                    | "comparison"
                    | "distinguish"
                    | "repeat"
                    | "difference"
                    | "different"
            )
        })
        && ws.iter().all(|w| {
            terms.split_whitespace().any(|known| known == w) || words(method).any(|src| src == *w)
        })
}

pub(super) fn present(method: &str, followup: &str) -> String {
    let line=format!("You’re proposing to {method}. I’d need a comparison before drawing a conclusion. {followup}");
    if line.chars().count() <= 250 && line.len() <= 600 {
        line
    } else {
        format!("You’re proposing to {method}. What would you use as a reference?")
    }
}
