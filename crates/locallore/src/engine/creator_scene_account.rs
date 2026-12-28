//! A direct question about the view gets an account before any optional
//! experiment. A shared world fact can constrain that view without becoming
//! a measurement or a firsthand memory.
use super::{
    clauses, noun_key,
    practical::{any, contains},
    words, CreatorRecipe,
};

fn topic_word(w: &str) -> bool {
    w.len() > 2
        && !matches!(
            w,
            "the"
                | "can"
                | "could"
                | "does"
                | "what"
                | "which"
                | "where"
                | "you"
                | "our"
                | "your"
                | "now"
                | "here"
                | "there"
                | "this"
                | "that"
                | "actually"
                | "about"
                | "from"
                | "right"
                | "really"
                | "just"
                | "looking"
                | "see"
                | "visible"
                | "notice"
                | "tell"
                | "make"
                | "out"
                | "part"
                | "parts"
                | "with"
                | "currently"
        )
}

fn evidence_lines(text: &str, scoped: bool) -> impl Iterator<Item = &str> {
    let mut quote = None;
    text.split_inclusive(['.', '!', '?', '\n'])
        .filter(move |part| {
            if !scoped { return true; }
            let mut quoted = quote.is_some();
            for (at, ch) in part.char_indices() {
                if quote == Some(ch) {
                    if matches!(ch, '’' | '\'') && part[at+ch.len_utf8()..].starts_with(char::is_alphanumeric) {
                        continue; // contraction
                    }
                    quote = None;
                } else if quote.is_none() {
                    quote = match ch {
                        '“' => Some('”'),
                        '‘' => Some('’'),
                        '"' => Some('"'),
                        '\'' if !part[..at].ends_with(char::is_alphanumeric) => Some(ch),
                        _ => None,
                    };
                    quoted |= quote.is_some();
                }
            }
            !quoted
        })
        .map(str::trim)
        .filter(|line| {
            !line.ends_with('?')
                && !line.contains(['“', '”', '"'])
                && !line.is_empty()
                && line.chars().count() <= 250
        })
        .flat_map(|line| line.split(", but "))
}

fn sentence(line: &str) -> String {
    let mut chars = line.trim().trim_end_matches(['.', '!', ',']).chars();
    let first = chars
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_default();
    format!("{first}{}.", chars.as_str())
}

pub(super) fn answer<'a>(
    text: &str,
    scene: &str,
    public: impl Iterator<Item = &'a str>,
    recipe: CreatorRecipe,
) -> Option<String> {
    let text = text.trim();
    if !text.ends_with('?') || clauses(text).count() != 1 || text.starts_with(['"', '“', '(']) {
        return None;
    }
    let query: Vec<_> = words(text).collect();
    let perception = query.iter().position(|w| {
        matches!(w.as_str(), "see" | "visible" | "notice")
            || w == "make" && contains(&query, "make out")
    })?;
    let testimony = if recipe.situated_requests() {
        any(
            &query,
            "difference changed witnessed trial experiment result",
        )
    } else {
        any(&query, "firsthand personally difference changed")
    };
    if recipe.attestation()
        && (testimony || (query[perception] != "visible" && !any(&query[..perception], "you")))
    {
        return None;
    }
    if !any(&query, "what which where can")
        || any(&query, "if would yesterday previously did after happened")
        || contains(&query, "can we")
        || contains(&query, "what if")
        || contains(&query, "go see")
        || contains(&query, "want to see")
        || !matches!(
            query
                .iter()
                .find(|w| matches!(
                    w.as_str(),
                    "can" | "what" | "which" | "where" | "please" | "will" | "should"
                ))
                .map(String::as_str),
            Some("can" | "what" | "which" | "where")
        )
    {
        return None;
    }

    // Keep the named viewing position separate from the subject. Otherwise
    // a sentence containing "bench" can beat a description of the torn edge.
    let question = query
        .iter()
        .position(|w| matches!(w.as_str(), "what" | "which" | "where" | "can"))?;
    let after = &query[perception + 1..];
    let end = after
        .iter()
        .position(|w| w == "from")
        .unwrap_or(after.len());
    let mut subject: Vec<_> = after[..end].iter().filter(|w| topic_word(w)).collect();
    if subject.is_empty() && question < perception {
        subject.extend(query[question..perception].iter().filter(|w| topic_word(w)));
    }
    let rank = |line: &str| {
        let terms: Vec<_> = words(line).collect();
        let matches = |w: &str| terms.iter().any(|s| noun_key(s) == noun_key(w));
        subject.iter().filter(|w| matches(w)).count() * 2
            + usize::from(subject.last().is_some_and(|w| matches(w)))
    };
    let facts: Vec<_> = public.flat_map(|line| evidence_lines(line, recipe.scoped_scene_prose())).collect();
    let viewpoint = query.iter().position(|w| w == "from").and_then(|i| {
        query[i + 1..]
            .iter()
            .take_while(|w| !matches!(w.as_str(), "what" | "can" | "which"))
            .find(|w| topic_word(w))
    });
    if let Some(limit) = facts
        .iter()
        .copied()
        .filter(|line| {
            let w: Vec<_> = words(line).collect();
            let restricted = contains(&w, "cannot see")
                || contains(&w, "can t see")
                || contains(&w, "cannot be seen")
                || contains(&w, "out of sight");
            restricted
                && (rank(line) > 0 || subject.is_empty())
                && viewpoint.is_none_or(|site| w.iter().any(|s| noun_key(s) == noun_key(site)))
        })
        .max_by_key(|line| rank(line))
    {
        return Some(sentence(limit));
    }
    let eligible = |line: &&str| rank(line) > 0 || subject.is_empty();
    let best_scene = evidence_lines(scene, recipe.scoped_scene_prose()).filter(eligible).filter(|line| {
        let w: Vec<_> = words(line).collect();
        !any(&w, "wants needs believes knows hopes tomorrow yesterday last promised thinks would might")
    }).enumerate().max_by_key(|(index, line)| {
        // In a general view prefer the first landmark over a later aside.
        (rank(line), if recipe.scoped_scene_prose() && subject.is_empty() && viewpoint.is_none() {
            usize::MAX - index
        } else { *index })
    }).map(|(_, line)| line);
    if let Some(line) = best_scene {
        let w: Vec<_> = words(line).collect();
        if any(&w, "said says told heard reports reported claims claimed") {
            return Some(format!(
                "{} That's the account I have. I haven't verified it myself.",
                sentence(line)
            ));
        }
        return Some(format!(
            "{} That's what I can make out from here.",
            sentence(line)
        ));
    }
    if let Some(line) = facts
        .iter()
        .copied()
        .filter(eligible)
        .max_by_key(|line| rank(line))
    {
        return Some(format!(
            "{} That's what I know. I'd need a closer look to give you a firsthand account.",
            sentence(line)
        ));
    }
    Some("I can't make that out from where I am. I'd need another view to answer.".into())
}
