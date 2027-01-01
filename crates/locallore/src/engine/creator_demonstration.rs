//! A personal demonstration conveys the movement, not its purpose or any effect on others.
//! Ignore quoted, conditional and reported speech. Only certify movements a player
//! can make with their own body or clothing. Object use still goes through its rules.
use super::*;

fn action_tokens(sentence: &str) -> Option<Vec<String>> {
    let sentence = sentence.trim().trim_matches('*').trim();
    let lower = sentence.to_ascii_lowercase();
    // Check the unquoted action before clipping off speech or an explanation.
    // A trailing condition governs the preceding movement as much as a leading one.
    let speech = [
        " and say",
        " and ask",
        " and tell",
        " and explain",
        ", saying",
        ", asking",
    ]
    .iter()
    .filter_map(|marker| lower.find(marker))
    .min()
    .unwrap_or(lower.len());
    let action_only = &lower[..speech];
    let action_words: Vec<_> = words(action_only).collect();
    if action_words.iter().any(|s| {
        matches!(
            s.as_str(),
            "if" | "unless"
                | "would"
                | "might"
                | "could"
                | "instead"
                | "pretend"
                | "imagining"
                | "secretly"
                | "hidden"
                | "invisible"
                | "locked"
                | "through"
                | "unlock"
                | "without"
        )
    }) {
        return None;
    }
    let candidate = [
        " and ",
        ",",
        " where ",
        " because ",
        " so ",
        " as if ",
        " to show ",
        " to signal ",
        " to indicate ",
        " to mean ",
        " until ",
        " while ",
    ]
    .iter()
    .filter_map(|delimiter| lower.find(delimiter))
    .min()
    .unwrap_or(sentence.len());
    let body = sentence.get(..candidate)?.trim();
    let tokens: Vec<_> = words(body).collect();
    let [subject, _, ..] = &tokens[..] else {
        return None;
    };
    if subject != "i"
        || tokens.len() > 18
        || tokens.iter().any(|s| {
            matches!(
                s.as_str(),
                "if" | "not"
                    | "unless"
                    | "pretend"
                    | "imagine"
                    | "could"
                    | "might"
                    | "secretly"
                    | "hidden"
            )
        })
    {
        return None;
    }
    Some(tokens)
}

// A witness can describe the path of a hand without establishing contact,
// ownership or a finding about the surface. Keep the landmark bounded to
// geometry. The director must propose this observation on the wire.
fn traced_path(sentence: &str) -> Option<String> {
    let tokens = action_tokens(sentence)?;
    let [_, verb, rest @ ..] = tokens.as_slice() else { return None; };
    let pivot = rest.iter().position(|word| matches!(
        word.as_str(), "along" | "across" | "around" | "over" | "between" | "past"
    ))?;
    let limb = owned_surface(&rest[..pivot])?;
    let [_, quantifier, shape] = &rest[pivot..] else { return None; };
    if excluded_pose_verb(verb)
        || !verb.chars().all(char::is_alphabetic)
        || !matches!(quantifier.as_str(), "the" | "both" | "each" | "one" | "two")
        || !matches!(shape.trim_end_matches('s'), "edge" | "side" | "corner" | "line" | "rim" | "seam" | "end")
    {
        return None;
    }
    Some(format!("you moved your {limb} {}", rest[pivot..].join(" ")))
}

fn movement(sentence: &str) -> Option<String> {
    let tokens = action_tokens(sentence)?;
    let [_, verb, rest @ ..] = &tokens[..] else {
        return None;
    };
    let past = match verb.as_str() {
        "hold" => "held",
        "raise" => "raised",
        "lift" => "lifted",
        "lower" => "lowered",
        "spread" => "spread",
        "extend" => "extended",
        "cross" => "crossed",
        "open" => "opened",
        "close" => "closed",
        "turn" => "turned",
        "roll" => "rolled",
        "curl" => "curled",
        "fold" => "folded",
        "point" => "pointed",
        "tap" => "tapped",
        "wave" => "waved",
        "nod" => "nodded",
        "bow" => "bowed",
        "shrug" => "shrugged",
        "kneel" => "knelt",
        "blink" => "blinked",
        _ => return None,
    };
    let self_contained = matches!(
        verb.as_str(),
        "wave" | "nod" | "bow" | "shrug" | "kneel" | "blink"
    );
    let owned = rest
        .iter()
        .take_while(|s| matches!(s.as_str(), "out" | "up" | "down" | "both" | "my"))
        .any(|s| s == "my")
        && rest.iter().take(6).any(|s| {
            matches!(
                s.trim_end_matches('s'),
                "hand"
                    | "palm"
                    | "finger"
                    | "thumb"
                    | "arm"
                    | "elbow"
                    | "shoulder"
                    | "head"
                    | "chin"
                    | "knee"
                    | "foot"
                    | "heel"
                    | "wrist"
                    | "eye"
                    | "sleeve"
                    | "collar"
                    | "cuff"
            )
        });
    if !(self_contained && rest.is_empty() || owned) {
        return None;
    }
    let rest = rest
        .iter()
        .map(|s| if s == "my" { "your" } else { s })
        .collect::<Vec<_>>();
    Some(
        std::iter::once("you")
            .chain(std::iter::once(past))
            .chain(rest)
            .collect::<Vec<_>>()
            .join(" "),
    )
}

fn unquoted_action(text: &str, extract: fn(&str) -> Option<String>) -> Option<String> {
    let mut from = 0;
    let mut quoted = false;
    let mut contains_quote = false;
    for (offset, ch) in text
        .char_indices()
        .chain(std::iter::once((text.len(), '.')))
    {
        match ch {
            '"' | '“' | '”' => {
                quoted = !quoted;
                contains_quote = true;
            }
            '.' | '!' | '?' | ';' | '\n' if !quoted => {
                let clause = &text[from..offset];
                // An action preceding a quoted line is independent of that line.
                let prefix = clause.split(['"', '“', '”']).next().unwrap_or("");
                if ch != '?' || contains_quote {
                    if let Some(action) = extract(prefix) {
                        return Some(action);
                    }
                }
                from = offset + ch.len_utf8();
                contains_quote = false;
            }
            _ => {}
        }
    }
    None
}

// Single quotes can be quotation marks or apostrophes. Mask quoted material
// before classifying each physical clause, preserving punctuation and offsets
// in the remaining text. A quoted example never becomes a witnessed gesture.
fn physical_clauses(text: &str, extract: fn(&str) -> Option<String>) -> Option<String> {
    physical_with_speech(text, extract, &[])
}

fn physical_with_speech(
    text: &str,
    extract: fn(&str) -> Option<String>,
    extra: &[&str],
) -> Option<String> {
    scan_motion(text, extract, extra, false)
}

fn scan_motion(
    text: &str,
    extract: fn(&str) -> Option<String>,
    extra: &[&str],
    distinguish_apostrophes: bool,
) -> Option<String> {
    let mut quote = None;
    let mut previous = None;
    let mut clean = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        let apostrophe = matches!(c, '\'' | '’')
            && previous.is_some_and(char::is_alphanumeric)
            && chars.peek().is_some_and(|c| c.is_alphanumeric());
        if distinguish_apostrophes && apostrophe && quote.is_none() {
            clean.push(c);
        } else if !apostrophe && quote == Some(c) {
            quote = None;
            clean.push(' ');
        } else if quote.is_none() {
            quote = match c {
                '“' => Some('”'),
                '‘' => Some('’'),
                '"' | '\'' => Some(c),
                _ => None,
            };
            clean.push(if quote.is_some() { ' ' } else { c });
        }
        previous = Some(c);
    }
    for clause in clean.split_inclusive(['.', '!', '?', ';', '\n']) {
        // Guard afterthoughts and unquoted negations before stripping any
        // modifier. Speech after the attribution belongs to the spoken part.
        let lower = clause.to_lowercase();
        let speech = [
            " and say",
            " and ask",
            " and tell",
            " and explain",
            ", saying",
            ", asking",
        ]
        .iter()
        .chain(extra)
        .filter_map(|m| lower.find(m))
        .min()
        .unwrap_or(lower.len());
        if speech == lower.len() && clause.trim_end().ends_with('?') {
            continue;
        }
        if text.contains(['"', '“', '‘'])
            && words(&lower[speech..]).any(|w| matches!(w.as_str(), "if" | "unless"))
        {
            continue;
        }
        let action = &lower[..speech];
        if words(action).any(|w| {
            matches!(
                w.as_str(),
                "not" | "never" | "if" | "unless" | "almost" | "nearly" | "only" | "t" | "cannot"
            )
        }) {
            continue;
        }
        if let Some(motion) = extract(clause.trim_end_matches(['.', '!', ';', '\n'])) {
            return Some(motion);
        }
    }
    None
}

// The player shows a shape with a bare hand. Do not infer a physical mark.
fn air_path(sentence: &str) -> Option<String> {
    outlined_motion(sentence, false)
}

fn outlined_motion(sentence: &str, allow_description: bool) -> Option<String> {
    let tokens = action_tokens(sentence)?;
    let [_, verb, article, rest @ ..] = tokens.as_slice() else {
        return None;
    };
    let past = match verb.as_str() {
        "trace" => "traced",
        "draw" => "drew",
        "sketch" => "sketched",
        "outline" => "outlined",
        _ => return None,
    };
    if !matches!(article.as_str(), "a" | "an" | "the") {
        return None;
    }
    let split = rest.iter().position(|s| s == "with")?;
    let (shape, tool) = rest.split_at(split);
    let shape = shape
        .strip_suffix(&["in".into(), "the".into(), "air".into()])
        .unwrap_or(shape);
    let tool = tool
        .strip_suffix(&["in".into(), "the".into(), "air".into()])
        .unwrap_or(tool);
    let [_, own, hand @ ..] = tool else {
        return None;
    };
    if own != "my"
        || !matches!(
            hand.join(" ").as_str(),
            "finger"
                | "index finger"
                | "fingertip"
                | "forefinger"
                | "hand"
                | "thumb"
                | "palm"
                | "two fingers"
        )
    {
        return None;
    }
    if allow_description {
        // Preserve the player's own description, but only for an
        // already recognizable geometric outline made by hand.
        let (_, modifiers) = shape.split_last()?;
        if modifiers.len() > 2 || !modifiers.iter().all(|m| m.chars().all(char::is_alphabetic)) {
            return None;
        }
        recognizable_shape(&shape[modifiers.len()..])?;
    } else {
        recognizable_shape(shape)?;
    }
    Some(format!(
        "you {past} {article} {} with your {}",
        shape.join(" "),
        hand.join(" ")
    ))
}

fn recognizable_shape(shape: &[String]) -> Option<()> {
    let (outline, modifiers) = shape.split_last()?;
    if modifiers.len() > 2
        || !modifiers.iter().all(|w| {
            matches!(
                w.as_str(),
                "slow"
                    | "quick"
                    | "small"
                    | "wide"
                    | "broad"
                    | "narrow"
                    | "long"
                    | "short"
                    | "large"
                    | "tiny"
                    | "gentle"
                    | "sharp"
                    | "little"
                    | "smooth"
                    | "upward"
                    | "downward"
            )
        })
        || !matches!(
            outline.as_str(),
            "arc"
                | "curve"
                | "line"
                | "circle"
                | "loop"
                | "spiral"
                | "zigzag"
                | "wave"
                | "square"
                | "triangle"
                | "cross"
                | "oval"
                | "path"
                | "shape"
        )
    {
        return None;
    }
    Some(())
}

/// Only an explicitly proposed pose can use this reading.
fn situated_gesture(clause: &str) -> Option<String> {
    let (site, action) = clause.trim().split_once(',')?;
    let terms: Vec<_> = words(site).collect();
    let [preposition, article, place] = terms.as_slice() else {
        return None;
    };
    if !matches!(preposition.as_str(), "at" | "by" | "beside" | "near")
        || article != "the"
        || matches!(
            place.as_str(),
            "end" | "start" | "time" | "moment" | "beginning" | "signal" | "cue"
        )
    {
        return None;
    }
    counted_gesture(action.trim())
}

// A small, complete count can stand in for the possessive in a gesture.
// Do not extend this to props, another person's hand or a trailing condition.
fn counted_gesture(sentence: &str) -> Option<String> {
    let tokens = action_tokens(sentence)?;
    let [_, verb, rest @ ..] = tokens.as_slice() else {
        return None;
    };
    let (direction, rest) = match rest {
        [up, tail @ ..] if up == "up" => ("up ", tail),
        _ => ("", rest),
    };
    let [count, part] = rest else { return None };
    if !matches!(
        verb.as_str(),
        "hold" | "lift" | "raise" | "lower" | "extend" | "spread"
    ) {
        return None;
    }
    if !counted_part(count, part) {
        return None;
    }
    let motion = movement(&format!("I {verb} {direction}my {part}"))?;
    Some(motion.replace(" your ", &format!(" {count} ")))
}

fn counted_part(count: &str, part: &str) -> bool {
    matches!(
        (count, part),
        ("one" | "a", "finger" | "thumb" | "hand" | "arm")
            | ("two" | "both", "fingers" | "thumbs" | "hands" | "arms")
            | ("three" | "four" | "five", "fingers")
    )
}

fn visible_motion(text: &str) -> Option<String> {
    unquoted_action(text, movement)
}

/// An unfamiliar verb may describe a gesture. Propose only the geometric
/// relation between two of the player's own body parts or items of clothing.
/// The local Director still has to classify the complete utterance as performed.
fn pose(sentence: &str) -> Option<String> {
    let t = action_tokens(sentence)?;
    let [_, verb, own, first, relation, own2, second] = &t[..] else {
        return None;
    };
    let body = |word: &str| {
        matches!(
            word.trim_end_matches('s'),
            "hand"
                | "thumb"
                | "finger"
                | "wrist"
                | "arm"
                | "elbow"
                | "shoulder"
                | "chin"
                | "knee"
                | "foot"
                | "heel"
                | "palm"
                | "sleeve"
                | "pocket"
                | "cuff"
                | "collar"
                | "chest"
                | "hip"
                | "cheek"
        )
    };
    if own != "my"
        || own2 != "my"
        || !body(first)
        || !body(second)
        || excluded_pose_verb(verb)
        || !matches!(
            relation.as_str(),
            "against"
                | "across"
                | "under"
                | "beside"
                | "over"
                | "on"
                | "in"
                | "into"
                | "between"
                | "behind"
                | "above"
                | "to"
        )
    {
        return None;
    }
    let relation = if relation == "into" { "in" } else { relation };
    Some(format!("you had your {first} {relation} your {second}"))
}

// A model-proposed gesture may use a personal surface as the landmark
// instead of the subject. Only attest the path of the movement. The
// model still has to identify a performed action, and this wire grants
// no custody, use of equipment, contact or success.
fn personal_landmark(sentence: &str) -> Option<String> {
    let tokens = action_tokens(sentence)?;
    let [_, verb, article, object, prep, landmark @ ..] = tokens.as_slice() else {
        return None;
    };
    if excluded_pose_verb(verb)
        || !verb.chars().all(char::is_alphabetic)
        || !matches!(article.as_str(), "a" | "an" | "the" | "my")
        || !object.chars().all(char::is_alphabetic)
        || !matches!(prep.as_str(), "over" | "above" | "under" | "around" | "across" | "beside")
    {
        return None;
    }
    let surface = owned_surface(landmark)?;
    Some(format!("you moved something {prep} your {surface}"))
}

// With a partitive subject, retain the visible feature and the player's
// reference point, without claiming a prop was available or transferred.
// Only an explicit director proposal can opt into this interpretation.
fn part_at_landmark(sentence: &str) -> Option<String> {
    let tokens = action_tokens(sentence)?;
    let [_, verb, count, part, of, article, object, prep, landmark @ ..] = tokens.as_slice() else {
        return None;
    };
    if !matches!(count.as_str(), "a" | "an" | "one" | "the")
        || !surface_part(part) && !matches!(part.as_str(), "corner" | "end")
        || of != "of"
        || !matches!(article.as_str(), "a" | "an" | "the" | "my")
        || !object.chars().all(char::is_alphabetic)
        || !matches!(prep.as_str(), "over" | "above" | "under" | "around" | "across" | "beside")
    {
        return None;
    }
    let surface = owned_surface(landmark)?;
    let motion = match verb.as_str() {
        "lift" => "lifted",
        _ => hand_placement(verb)?,
    };
    Some(format!("you {motion} the {part} of something {prep} your {surface}"))
}

fn excluded_pose_verb(verb: &str) -> bool {
    matches!(
        verb,
        "want"
            | "imagine"
            | "picture"
            | "dream"
            | "remember"
            | "wish"
            | "hurt"
            | "cut"
            | "break"
            | "force"
            | "glue"
            | "stitch"
            | "pin"
            | "trap"
            | "hide"
            | "remove"
            | "leave"
            | "sell"
            | "promise"
            | "saw"
            | "sliced"
    )
}

/// The player can position their own body or clothes without borrowing a prop.
/// Both the position and the witness's later question use the same vocabulary.
fn personal_surface(word: &str) -> bool {
    matches!(
        word.trim_end_matches('s'),
        "head"
            | "face"
            | "ear"
            | "eye"
            | "nose"
            | "mouth"
            | "lip"
            | "cheek"
            | "temple"
            | "forehead"
            | "brow"
            | "chin"
            | "neck"
            | "shoulder"
            | "chest"
            | "arm"
            | "elbow"
            | "wrist"
            | "palm"
            | "hand"
            | "finger"
            | "thumb"
            | "knuckle"
            | "hip"
            | "leg"
            | "knee"
            | "ankle"
            | "heel"
            | "foot"
            | "feet"
            | "toe"
            | "sleeve"
            | "cuff"
            | "lapel"
            | "collar"
            | "pocket"
    )
}

fn owned_surface(tokens: &[String]) -> Option<String> {
    match tokens {
        [my, part] if my == "my" && personal_surface(part) => Some(part.clone()),
        [my, side, part]
            if my == "my"
                && personal_surface(part)
                && matches!(
                    side.as_str(),
                    "left" | "right" | "upper" | "lower" | "little" | "index" | "middle" | "ring"
                ) =>
        {
            Some(format!("{side} {part}"))
        }
        _ => None,
    }
}

// Keep an unfamiliar verb verbatim. This proposal conveys only a movement
// of one's own body, never an implied outcome, tool use or a listener's consent.
fn proposed_body_motion(sentence: &str) -> Option<String> {
    let tokens = action_tokens(sentence)?;
    let [_, verb, rest @ ..] = &tokens[..] else {
        return None;
    };
    if excluded_pose_verb(verb) || !verb.chars().all(char::is_alphabetic) {
        return None;
    }
    let part = owned_surface(rest)?;
    Some(format!("you {verb} your {part}"))
}

fn positioned_motion(sentence: &str) -> Option<String> {
    positioned_parts(&action_tokens(sentence)?)
}

/// Reuse the same checked verb and personal surfaces as an owned pose.
/// No other person's body, clothing or equipment can fill the second slot.
fn counted_contact(sentence: &str) -> Option<String> {
    let mut tokens = action_tokens(sentence)?;
    let [_, _, count, part, ..] = tokens.as_slice() else {
        return None;
    };
    if !counted_part(count, part) {
        return None;
    }
    let count = std::mem::replace(&mut tokens[2], "my".to_owned());
    let line = positioned_parts(&tokens)?;
    Some(line.replacen(" your ", &format!(" {count} "), 1))
}

fn positioned_parts(tokens: &[String]) -> Option<String> {
    let [_, verb, rest @ ..] = tokens else {
        return None;
    };
    let past = contact_verb(verb)?;
    Some(format!("you {past} {}", surface_relation(rest)?))
}

fn contact_verb(verb: &str) -> Option<&'static str> {
    Some(match verb {
        "cup" | "cupped" => "cupped",
        "drape" | "draped" => "draped",
        "place" | "placed" => "placed",
        "rest" | "rested" => "rested",
        "press" | "pressed" => "pressed",
        "brush" | "brushed" => "brushed",
        "tuck" | "tucked" => "tucked",
        "lay" | "laid" => "laid",
        "lean" | "leaned" => "leaned",
        _ => return None,
    })
}

// A bystander can see a movement repeated without knowing its acoustic
// result, or an outline in the air without witnessing a mark on the prop.
// Keep the landmark out of the fact. Only the player's own motion qualifies.
// A player may place their own hands relative to a suggested object
// in a later clause. Only their pose is evidence. No contact, existence
// of the reference object, or perception by another actor is implied.
fn relative_pose(sentence: &str) -> Option<String> {
    let sentence = sentence.trim();
    let first = action_tokens(sentence)?;
    if first.iter().any(|w| matches!(w.as_str(), "to" | "will" | "can" | "might" | "should" | "may" | "could" | "would" | "want" | "plan" | "imagine" | "suppose" | "thinking" | "remember")) {
        return None;
    }
    let lower = sentence.to_lowercase();
    let candidate = lower.rsplit_once(" and ").map_or_else(
        || sentence.to_owned(),
        |(_, second)| format!("i {}", second.strip_prefix("i ").unwrap_or(second)),
    );
    let parts = action_tokens(&candidate)?;
    let [_, verb, rest @ ..] = parts.as_slice() else { return None };
    let past = contact_verb(verb)?;
    let at = rest.iter().position(|w| matches!(w.as_str(),
        "under" | "beneath" | "above" | "beside" | "near" | "over"))?;
    let surface = owned_surface(&rest[..at])?;
    let [_, article, noun] = &rest[at..] else { return None };
    if article != "the" || !noun.chars().all(char::is_alphabetic) { return None; }
    Some(format!("you {past} your {surface}"))
}

// A prop can explain a movement without proving where the prop came
// from or whether it stayed in place. Propose only the coordinated
// first-person beat. Never inherit a subject through speech or a condition.
fn body_follow_through(sentence: &str) -> Option<String> {
    // action_tokens intentionally stops before the first conjunction.
    // Check the entire clause for conditions, then validate both sides.
    let setup_words = action_tokens(sentence)?;
    let [_, setup, article, rest @ ..] = setup_words.as_slice() else { return None; };
    if excluded_pose_verb(setup) || !matches!(article.as_str(), "a" | "an" | "the") {
        return None;
    }
    let [item @ .., prep, owner, site] = rest else { return None; };
    if !(1..=3).contains(&item.len()) || owner != "my" || !personal_surface(site)
        || !matches!(prep.as_str(), "in" | "into" | "on" | "over" | "across" | "against" | "around")
        || item.iter().any(|w| !w.chars().all(char::is_alphabetic)) {
        return None;
    }
    let words: Vec<_> = words(sentence).collect();
    let (link, tail) = words.strip_prefix(setup_words.as_slice())?.split_first()?;
    if link != "and" { return None; }
    let tail = if tail.first()?.as_str() == "i" { &tail[1..] } else { tail };
    owned_surface(tail.get(1..)?)?;
    movement(&format!("I {}", tail.join(" ")))
}

// A shape can be the direct object of a gesture instead of its
// complement. Only propose a recognizable outline made with the player's
// body. This never creates an object or changes the thing being discussed.
fn demonstrated_outline(sentence: &str) -> Option<String> {
    let parts = action_tokens(sentence)?;
    let [_, verb, article, rest @ ..] = parts.as_slice() else { return None; };
    if !matches!(article.as_str(), "a" | "an")
        || !matches!(verb.as_str(), "make" | "form" | "shape") {
        return None;
    }
    let at = rest.iter().position(|w| w == "with")?;
    recognizable_shape(&rest[..at])?;
    let surface = owned_surface(&rest[at + 1..])?;
    Some(format!("you shaped your {surface} like {article} {}", rest[..at].join(" ")))
}

// A silhouette is evidence of the visitor's own pose. Keep a comparison
// ("like a ...") distinct from reaching into a container. Do not certify
// a nearby prop, contact with it, or an effect on another person.
fn shaped_pose(sentence: &str) -> Option<String> {
    let tokens = action_tokens(sentence)?;
    let [_, verb, rest @ ..] = tokens.as_slice() else { return None };
    // A comparison alone cannot turn an arbitrary verb into a pose.
    if !matches!(verb.as_str(), "cup" | "form" | "curve" | "bend" | "curl" | "shape" | "fold") {
        return None;
    }
    let at = rest.iter().position(|w| w == "like" || w == "into")?;
    let surface = owned_surface(&rest[..at])?;
    let [_, article, shape @ ..] = &rest[at..] else { return None };
    if !matches!(article.as_str(), "a" | "an") { return None; }
    let shape = match shape {
        [outline @ .., spatial, the, place]
            if matches!(spatial.as_str(), "beside" | "near" | "above" | "over" | "under")
                && the == "the" && place.chars().all(char::is_alphabetic) => outline,
        other => other,
    };
    if !(1..=3).contains(&shape.len()) || shape.iter().any(|w|
        !w.chars().all(char::is_alphabetic) || matches!(w.as_str(),
            "to" | "on" | "in" | "with" | "from" | "for" | "of" | "by" | "before" | "after" | "behind"
                | "the" | "my" | "his" | "her" | "your" | "their" | "our"))
    {
        return None;
    }
    // The Director decides whether the unquoted action was performed.
    // Keep the player's shape, even if it has no authored name.
    Some(format!("you shaped your {surface} like {article} {}", shape.join(" ")))
}

// Only certify a motion, even when the player offers a new personal
// reference. Seeing a tap says nothing about ownership, contact, sound,
// or who might have heard it. This path requires an explicit model
// proposal. Never infer a new observation when replaying old speech.
fn personal_beat(tokens: &[String], allow_count: bool) -> Option<String> {
    let [subject, verb, target @ ..] = tokens else { return None };
    if subject != "i" { return None; }
    if !matches!(verb.as_str(), "tap" | "knock") { return None; }
    let target = match target {
        [prep, rest @ ..] if matches!(prep.as_str(), "against" | "on") => rest,
        _ => target,
    };
    let (target, count) = match target {
        [rest @ .., count] if allow_count && matches!(count.as_str(), "once" | "twice") => (rest, Some(count)),
        _ => (target, None),
    };
    let noun = match target {
        [my, noun] if my == "my" => noun,
        [the, part, of, my, noun]
            if the == "the" && surface_part(part) && of == "of" && my == "my" => noun,
        _ => return None,
    };
    if !noun.chars().all(char::is_alphabetic) || personal_surface(noun) {
        return None;
    }
    Some(match count {
        Some(count) => format!("you {verb} {count}"),
        None => format!("you {verb}"),
    })
}

fn surface_part(word: &str) -> bool {
    matches!(word, "edge" | "underside" | "side" | "top" | "rim" | "back")
}

fn bounded_motion(sentence: &str) -> Option<String> {
    let tokens = action_tokens(sentence)?;
    if let Some(motion) = personal_beat(&tokens, false) { return Some(motion); }
    let [_, verb, rest @ ..] = tokens.as_slice() else { return None };
    if let Some(past) = contact_verb(verb) {
        let at = rest.iter().position(|s| matches!(s.as_str(), "once" | "twice"))?;
        let surface = owned_surface(&rest[..at])?;
        let count = &rest[at];
        match &rest[at + 1..] {
            [] => (),
            [prep, article, noun] if matches!(prep.as_str(), "against" | "along" | "across" | "over")
                && matches!(article.as_str(), "a" | "an" | "the")
                && noun.chars().all(char::is_alphabetic) => (),
            _ => return None,
        }
        return Some(format!("you {past} your {surface} {count}"));
    }
    let [article, span @ ..] = rest else { return None };
    if !matches!(article.as_str(), "a" | "an" | "the") { return None; }
    let at = span.windows(3).position(|w| w == ["in", "the", "air"])?;
    let (shape, place) = span.split_at(at);
    recognizable_shape(shape)?;
    let past = match verb.as_str() {
        "trace" => "traced",
        "draw" => "drew",
        "sketch" => "sketched",
        "outline" => "outlined",
        _ => return None,
    };
    if place.len() > 3 && !matches!(place[3].as_str(), "just" | "above" | "over" | "near" | "beside") {
        return None;
    }
    let mut gesture = format!("you {past} {article} {} in the air", shape.join(" "));
    if let Some((_, tail)) = sentence.split_once(',') {
        let lower = tail.trim().to_lowercase();
        let next = lower.strip_prefix("then ").or_else(|| lower.strip_prefix("and "))?;
        let other = positioned_motion(&format!("I {}", next.strip_prefix("i ").unwrap_or(next)))?;
        gesture.push_str(" and ");
        gesture.push_str(other.strip_prefix("you ")?);
    }
    Some(gesture)
}

/// Only the geometry is proposed for an unrecognized verb. The Director still
/// has to read the whole turn as actually performed before it can be recorded.
fn proposed_position(sentence: &str) -> Option<String> {
    let tokens = action_tokens(sentence)?;
    let [_, verb, rest @ ..] = &tokens[..] else {
        return None;
    };
    if excluded_pose_verb(verb) {
        return None;
    }
    Some(format!("you had {}", surface_relation(rest)?))
}

fn surface_relation(rest: &[String]) -> Option<String> {
    let at = rest.iter().position(|w| {
        matches!(
            w.as_str(),
            "against"
                | "across"
                | "under"
                | "beside"
                | "over"
                | "on"
                | "in"
                | "into"
                | "behind"
                | "above"
                | "to"
                | "near"
                | "along"
                | "around"
                | "below"
        )
    })?;
    let first = owned_surface(&rest[..at])?;
    let second = owned_surface(&rest[at + 1..])?;
    Some(format!("your {first} {} your {second}", rest[at]))
}

/// A bounded self-contained relation. Keep the stated motion and any digit
/// qualifier. Nothing about the objects, people or agreement in the spoken
/// clause has been established by touching or separating two body parts.
fn paired_movement(sentence: &str) -> Option<String> {
    paired_relation(sentence, false, false, false)
}

fn proposed_pair(sentence: &str) -> Option<String> {
    paired_relation(sentence, true, false, false)
}

fn literal_posture(sentence: &str) -> Option<String> {
    paired_relation(sentence, false, true, false)
}

// Retain visible modifiers without inferring the signal's meaning. Only
// accept the same bounded body movements as a literal paired posture.
fn qualified_posture(sentence: &str) -> Option<String> {
    let parts = action_tokens(sentence)?;
    let (_, rest) = parts.split_first()?;
    let (speed, rest) = match rest {
        [adverb, rest @ ..]
            if matches!(
                adverb.as_str(),
                "slowly" | "quickly" | "gently" | "deliberately"
            ) =>
        {
            (format!("{adverb} "), rest)
        }
        _ => (String::new(), rest),
    };
    let (hand, rest) = match rest {
        [base @ .., on, which, hand]
            if on == "on"
                && which == "one"
                && hand == "hand"
                && base.iter().any(|s| s == "fingers") =>
        {
            (" on one hand", base)
        }
        _ => ("", rest),
    };
    if hand.is_empty() && speed.is_empty() {
        return None;
    }
    let plain = current_posture(&format!("I {}", rest.join(" ")))?;
    Some(format!("you {speed}{}{hand}", plain.strip_prefix("you ")?))
}

fn current_posture(sentence: &str) -> Option<String> {
    paired_relation(sentence, false, true, true)
}

fn paired_relation(
    sentence: &str,
    propose_only: bool,
    explicit_posture: bool,
    repeated: bool,
) -> Option<String> {
    // In dialogue a past-tense stage direction can be an action, but an
    // explicitly recollected or hypothetical occurrence is not happening here.
    let clause = sentence.to_lowercase();
    let physical = [
        " and say",
        " and ask",
        " and tell",
        " and said",
        " and asked",
        " and told",
    ]
    .iter()
    .filter_map(|m| clause.find(m))
    .min()
    .unwrap_or(clause.len());
    if words(&clause[..physical]).any(|w| {
        matches!(
            w.as_str(),
            "ago" | "once" | "yesterday" | "previously" | "earlier" | "remember" | "last" | "used"
        )
    }) {
        return None;
    }
    let tokens = action_tokens(sentence)?;
    let [_, verb, rest @ ..] = tokens.as_slice() else {
        return None;
    };
    let mut parts = rest.iter().map(String::as_str);
    let first = parts.next()?;
    if !(first == "my" || first == "both" && parts.next() == Some("my")) {
        return None;
    }
    let rest: Vec<_> = parts.collect();
    let parts = rest.strip_prefix(&["both"]).unwrap_or(&rest);
    let parts = if repeated {
        parts.strip_suffix(&["again"]).unwrap_or(parts)
    } else {
        parts
    };
    let (qualifier, part, relation) = match parts {
        [part, relation] => (None, *part, *relation),
        [modifier, part, relation]
            if matches!(
                *modifier,
                "little" | "index" | "middle" | "ring" | "big" | "small"
            ) =>
        {
            (Some(*modifier), *part, *relation)
        }
        _ => return None,
    };
    if !matches!(
        part,
        "fingers"
            | "thumbs"
            | "pinkies"
            | "palms"
            | "hands"
            | "wrists"
            | "elbows"
            | "arms"
            | "heels"
            | "ankles"
            | "knees"
            | "feet"
            | "toes"
    ) || qualifier.is_some() && !matches!(part, "fingers" | "toes")
    {
        return None;
    }
    if !matches!(relation, "together" | "apart") {
        return None;
    }
    let detail = qualifier.map_or_else(|| part.to_owned(), |m| format!("{m} {part}"));
    if propose_only {
        // The local Director decides whether this bounded relationship was
        // actually shown. Preserve just the relation, not an invented verb
        // or any injury, attachment, intent or result asserted around it.
        let blocked = [
            "want",
            "need",
            "wish",
            "hope",
            "prefer",
            "imagine",
            "picture",
            "dream",
            "remember",
            "expect",
            "promise",
            "threaten",
            "pretend",
            "mean",
            "consider",
            "plan",
            "know",
            "think",
            "keep wishing",
            "hurt",
            "injure",
            "cut",
            "break",
            "burn",
            "crush",
            "tear",
            "sever",
            "force",
            "glue",
            "stitch",
            "sew",
            "pin",
            "tie",
            "bind",
            "tape",
            "nail",
            "trap",
            "hide",
            "remove",
            "sell",
            "leave",
            "saw",
            "slice",
        ];
        if blocked
            .iter()
            .any(|v| verb == *v || verb == &format!("{v}ed") || verb == &format!("{v}d"))
            || matches!(
                verb.as_str(),
                "thought"
                    | "meant"
                    | "tore"
                    | "broke"
                    | "bound"
                    | "tied"
                    | "hid"
                    | "left"
                    | "sold"
                    | "knew"
                    | "slept"
            )
        {
            return None;
        }
        return Some(format!("you had your {detail} {relation}"));
    }
    let verb = match (verb.as_str(), relation) {
        ("hook" | "hooked", "together") => "hooked",
        ("link" | "linked", "together") => "linked",
        ("lace" | "laced", "together") => "laced",
        ("interlock" | "interlocked", "together") => "interlocked",
        ("press" | "pressed", "together") => "pressed",
        ("clasp" | "clasped", "together") => "clasped",
        ("touch" | "touched", "together") => "touched",
        ("bring" | "brought", "together") => "brought",
        ("pull" | "pulled", "apart") => "pulled",
        ("draw" | "drew", "apart") => "drew",
        ("splay" | "splayed", "apart") => "splayed",
        ("spread", "apart") => "spread",
        ("fan" | "fanned", "apart") if explicit_posture => "fanned",
        ("space" | "spaced", "apart") if explicit_posture => "spaced",
        ("part" | "parted", "apart") if explicit_posture => "parted",
        ("keep" | "kept", _) if explicit_posture => "kept",
        ("move" | "moved", _) if explicit_posture => "moved",
        ("position" | "positioned", _) if explicit_posture => "positioned",
        ("hold" | "held", "apart" | "together") => "held",
        _ => return None,
    };
    Some(format!("you {verb} your {detail} {relation}"))
}

fn recover_paired_movement(
    receipt: &Receipt,
    effects: &CreatorDialogueEffects,
    recipe: CreatorRecipe,
) -> Option<String> {
    if recipe.independent_motion()
        && matches!(effects.gameplay_version, Some(329..=339))
        && effects.gameplay.is_empty()
    {
        // A plain player line on this version could lose its visible clause when
        // the model declined the pose or no spoken interpretation survived. No
        // directive, inferred geometry, other actor's words or disputed action
        // can supply the recovery. Callers already checked this event's witnesses.
        let (text, _, _) = receipt.request().intent.addressed_dialogue()?;
        if !open_episode::is_wire(text) {
            return physical_clauses(text, literal_posture);
        }
    }
    if !matches!(effects.gameplay_version, Some(307..=328))
        || !effects.gameplay.iter().any(|e| {
            matches!(
                e.title.as_str(),
                "Scene conversation" | "Shared observation"
            )
        })
    {
        return None;
    }
    // Only a validated wire with a matching original input can recover
    // a player's motion. Never parse a model-proposed line as their action.
    let request = receipt.request();
    let (wire, _, _) = request.intent.addressed_dialogue()?;
    let original = open_episode::original(request, wire).ok()?;
    physical_clauses(original, paired_movement)
}

// Contact with a stationary surface is an observation, not a change in
// custody, a test result, or proof of what someone heard or felt.
fn contact_clause(clause: &str) -> Option<String> {
    let clause = clause.trim();
    let lower = clause.to_ascii_lowercase();
    let tail = lower.strip_prefix("i ")?;
    let (direct, support) = tail
        .split_once(" and ")
        .filter(|(first, _)| {
            matches!(
                first.split_whitespace().next(),
                Some("hook" | "rest" | "lean")
            )
        })
        .map_or((tail, None), |(first, next)| {
            let support = first
                .split_whitespace()
                .last()
                .filter(|word| contact_surface(word));
            (next, support)
        });
    let direct = [
        " and ask ",
        " and say ",
        " and tell ",
        ", saying ",
        ", asking ",
    ]
    .iter()
    .filter_map(|marker| direct.find(marker))
    .min()
    .map_or(direct, |at| direct[..at].trim_end());
    let (verb, rest) = direct.split_once(' ')?;
    let past = match verb {
        "tap" | "tapped" => "tapped",
        "knock" | "knocked" => "knocked",
        _ => return None,
    };
    let (cadence, rest) = ["once", "twice"]
        .into_iter()
        .find_map(|count| {
            rest.strip_prefix(count)
                .and_then(|tail| tail.strip_prefix(' '))
                .map(|tail| (Some(count), tail))
        })
        .unwrap_or((None, rest));
    let object = rest
        .trim_start_matches("on ")
        .trim_start_matches("against ")
        .strip_prefix("the ")?;
    let (target, suffix) = object.split_once(' ').unwrap_or((object, ""));
    let is_part = surface_part(target);
    let explicit_surface = suffix
        .strip_prefix("of the ")
        .and_then(|s| s.split_whitespace().next());
    let implicit_surface = if is_part && explicit_surface.is_none() {
        support
    } else {
        None
    };
    let surface = if is_part {
        explicit_surface.or(implicit_surface)?
    } else {
        target
    };
    // Preserve the actual modifiers from the player's clause. Decline words
    // that turn this into a distinct deed, an unreal action or a test result.
    if !contact_surface(surface)
        || !suffix.split_whitespace().all(|w| {
            w == surface
                || matches!(
                    w.trim_end_matches('s'),
                    "of" | "the"
                        | "once"
                        | "twice"
                        | "two"
                        | "three"
                        | "time"
                        | "with"
                        | "a"
                        | "my"
                        | "knuckle"
                        | "finger"
                        | "fingertip"
                        | "palm"
                        | "hand"
                        | "lightly"
                        | "gently"
                        | "softly"
                        | "again"
                )
        })
    {
        return None;
    }
    let action = match implicit_surface {
        Some(fixture) => {
            let (head, end) = rest.split_at(rest.len() - suffix.len());
            format!("{} of the {fixture} {end}", head.trim_end())
                .trim_end()
                .to_owned()
        }
        None => rest.to_owned(),
    };
    let cadence = cadence.map_or(String::new(), |count| format!(" {count}"));
    Some(format!("you {past} {action}{cadence}"))
}

fn contact_surface(word: &str) -> bool {
    matches!(
        word,
        "bench"
            | "workbench"
            | "desk"
            | "table"
            | "counter"
            | "wall"
            | "panel"
            | "rail"
            | "door"
            | "sill"
            | "floor"
            | "beam"
            | "post"
            | "frame"
            | "board"
    )
}

fn hand_placement(verb: &str) -> Option<&'static str> {
    Some(match verb {
        "hold" | "held" => "held",
        "raise" | "raised" => "raised",
        "lower" | "lowered" => "lowered",
        "spread" => "spread",
        "bring" | "brought" => "brought",
        "pinch" | "pinched" => "pinched",
        _ => return None,
    })
}

fn anchored_hand_pose(clause: &str) -> Option<String> {
    // Split the trailing consequence or spoken words, but keep a
    // conjunction between personally owned body parts.
    let physical = clause.split_once(',').map_or(clause, |(body, _)| body);
    if words(clause).any(|word| {
        matches!(
            word.as_str(),
            "through"
                | "locked"
                | "behind"
                | "yesterday"
                | "pretend"
                | "imagine"
                | "could"
                | "might"
                | "would"
                | "instead"
        )
    }) {
        return None;
    }
    let tokens = words(physical).collect::<Vec<_>>();
    let [subject, verb, rest @ ..] = tokens.as_slice() else {
        return None;
    };
    if subject != "i" {
        return None;
    }
    let past = hand_placement(verb)?;
    let at = rest
        .iter()
        .position(|word| matches!(word.as_str(), "above" | "over" | "beside" | "near"))?;
    let (body, place) = rest.split_at(at);
    let [_, article, fixture @ ..] = place else {
        return None;
    };
    if article != "the"
        || !(1..=3).contains(&fixture.len())
        || !fixture.last().is_some_and(|name| contact_surface(name))
    {
        return None;
    }
    let (parts, relation) = if body
        .last()
        .is_some_and(|word| matches!(word.as_str(), "apart" | "together"))
    {
        (&body[..body.len() - 1], Some(body.last()?.as_str()))
    } else {
        (body, None)
    };
    let combined = if let Some(and) = parts.iter().position(|word| word == "and") {
        let first = owned_surface(&parts[..and])?;
        let second = &parts[and + 1..];
        let second = owned_surface(second).or_else(|| {
            let with_owner = [vec!["my".into()], second.to_vec()].concat();
            owned_surface(&with_owner)
        })?;
        format!("your {first} and {second}")
    } else {
        format!("your {}", owned_surface(parts)?)
    };
    let relation = relation.map_or(String::new(), |position| format!(" {position}"));
    Some(format!(
        "you {past} {combined}{relation} {}",
        place.join(" ")
    ))
}

fn surface_from_contact(action: &str) -> Option<&str> {
    action.split_whitespace().find(|word| contact_surface(word))
}

impl Engine {
    pub(in crate::engine) fn contact_uses_agreed_surface(action: &str, task: &str) -> bool {
        surface_from_contact(action).is_some_and(|surface| words(task).any(|word| word == surface))
    }

    /// A witness can count an explicit, visible sequence. Hearing the same
    /// count without looking or from a different position is a separate test.
    pub fn creator_contact_count(draft: &str, action: &str) -> Option<u8> {
        let question = draft
            .split(['.', '!', ';', '\n'])
            .find(|part| part.trim_end().ends_with('?'))?
            .to_ascii_lowercase();
        let asks_count = ["how many", "tell the", "distinguish", "count", "tell apart"]
            .iter()
            .any(|phrase| question.contains(phrase));
        let asks_about_contact = words(&question).any(|word| {
            matches!(
                word.as_str(),
                "tap"
                    | "taps"
                    | "knock"
                    | "knocks"
                    | "beat"
                    | "beats"
                    | "pulse"
                    | "pulses"
                    | "sound"
                    | "sounds"
                    | "contact"
                    | "contacts"
                    | "strike"
                    | "strikes"
            )
        });
        if !asks_count || !asks_about_contact {
            return None;
        }
        if [
            "if ",
            "would happen",
            "elsewhere",
            "from outside",
            "behind the screen",
            "past the",
        ]
        .iter()
        .any(|condition| question.contains(condition))
        {
            return None;
        }
        Self::counted_contacts(action)
    }

    fn counted_contacts(action: &str) -> Option<u8> {
        let mut counts = action
            .split_whitespace()
            .filter_map(|word| match word {
                "once" => Some(1),
                "twice" => Some(2),
                _ => None,
            })
            .chain(
                [(" two times", 2), (" three times", 3)]
                    .into_iter()
                    .filter_map(|(words, count)| action.contains(words).then_some(count)),
            );
        let count = counts.next()?;
        counts.next().is_none().then_some(count)
    }

    /// Read only a count on the current branch from an action the speaker
    /// witnessed. A question about relaying it supplies no permission to pass
    /// it along, and knowledge from a different audience cannot fill the gap.
    pub fn creator_contact_report(&self, speaker: &str, draft: &str) -> Option<(u64, u8)> {
        let is_query = draft.split_inclusive('?').any(|part| {
            let speech = part.to_ascii_lowercase();
            speech.ends_with('?')
                && [
                    "tell ", "vouch", "count", "how many", "remember", "describe",
                ]
                .iter()
                .any(|phrase| speech.contains(phrase))
                && words(&speech).any(|word| {
                    matches!(
                        word.as_str(),
                        "taps" | "tap" | "knock" | "knocks" | "beat" | "beats" | "pulses"
                    )
                })
                && !["what if ", "if i ", "if we "]
                    .iter()
                    .any(|phrase| speech.contains(phrase))
        });
        if !is_query || physical_clauses(draft, contact_clause).is_some() {
            return None;
        }
        let named_surfaces = words(draft)
            .filter(|word| contact_surface(word))
            .collect::<Vec<_>>();
        // Stop on the latest matching performed contact. If no count was
        // taken for it, do not substitute a result from another attempt.
        for receipt in self.receipts().iter().rev() {
            for event in receipt.events().iter().rev() {
                if !event.witnesses().contains(speaker) {
                    continue;
                }
                let Effect::CreatorDialogue(effects) = event.outcome() else {
                    continue;
                };
                let Some(action) = effects
                    .gameplay
                    .iter()
                    .filter_map(|effect| effect.demonstration.as_deref())
                    .find(|action| {
                        action.starts_with("you tapped ") || action.starts_with("you knocked ")
                    })
                else {
                    continue;
                };
                let Some(surface) = surface_from_contact(action) else {
                    continue;
                };
                if !named_surfaces.is_empty()
                    && !named_surfaces.iter().any(|named| named == surface)
                {
                    continue;
                }
                return effects
                    .gameplay
                    .iter()
                    .any(|effect| effect.title == "Visual cue count")
                    .then(|| Self::counted_contacts(action))
                    .flatten()
                    .map(|count| (event.sequence(), count));
            }
        }
        None
    }

    /// Resolve a simple pose used in an observation task. The motion can
    /// establish where the player's hands are, but never what it changed
    /// elsewhere in the scene.
    pub(in crate::engine) fn observation_motion(
        &self,
        speaker: &str,
        draft: &str,
    ) -> Option<String> {
        if let Some(motion) = physical_clauses(draft, anchored_hand_pose) {
            // The last phrase of an anchored pose is the named fixture.
            let (_, fixture) = motion.rsplit_once(" the ")?;
            let fixture = words(fixture).collect::<Vec<_>>();
            return self
                .fixture_in_current_scene(speaker, &fixture)
                .then_some(motion);
        }
        Self::literal_player_action(draft)
    }

    /// Confirm that literal contact names a fixture already visible in the
    /// current scene. A quotation, hypothetical or prop from elsewhere cannot
    /// supply a fixture.
    pub fn creator_surface_contact(&self, speaker: &str, text: &str) -> Option<String> {
        let action = physical_clauses(text, contact_clause)?;
        let surface = surface_from_contact(&action)?;
        self.fixture_in_current_scene(speaker, &[surface.to_owned()])
            .then_some(action)
    }

    pub(in crate::engine) fn proposed_fixed_reference(
        &self,
        speaker: &str,
        query: &str,
    ) -> Option<String> {
        let mut candidates = words(query).filter(|word| {
            contact_surface(word)
                && self.fixture_in_current_scene(speaker, std::slice::from_ref(word))
        });
        candidates
            .next()
            .filter(|first| candidates.all(|word| &word == first))
    }

    pub(in crate::engine) fn fixture_in_current_scene(
        &self,
        speaker: &str,
        label: &[String],
    ) -> bool {
        self.current_fixture_scene(speaker).is_some_and(|scene| {
            // A fixture must occur in present scene prose, not a quoted
            // description of somewhere else or something unavailable.
            let normalized = scene.replace(['“', '”'], "\"");
            normalized
                .split('"')
                .step_by(2)
                .flat_map(|prose| prose.split(['.', '!', '?', ';']))
                .any(|clause| {
                    let tokens = words(clause).collect::<Vec<_>>();
                    !tokens.iter().any(|word| {
                        matches!(
                            word.as_str(),
                            "no" | "not"
                                | "never"
                                | "without"
                                | "other"
                                | "another"
                                | "missing"
                                | "broken"
                                | "removed"
                                | "outside"
                                | "beyond"
                                | "locked"
                                | "used"
                                | "could"
                                | "might"
                                | "if"
                                | "would"
                        )
                    }) && !label.is_empty()
                        && tokens.windows(label.len()).any(|span| span == label)
                })
        })
    }

    pub(in crate::engine) fn current_fixture_scene(&self, speaker: &str) -> Option<&str> {
        let player = self.state.actors.get(&self.seed.player)?;
        let other = self.state.actors.get(speaker)?;
        if player.location != other.location || !player.alive || !other.alive {
            return None;
        }
        let origin = self.seed.initial_world.as_ref()?;
        let slot: usize = player.location.rsplit('-').next()?.parse().ok()?;
        let room = origin.accepted.locations.get(slot)?;
        let scene = if slot == usize::from(origin.accepted.player_location) {
            ["session-o-", "reply-o-", "continue-o-"]
                .into_iter()
                .find_map(|prefix| self.scope.branch.strip_prefix(prefix))
                .and_then(|branch| branch.rsplit_once('-'))
                .and_then(|(id, _)| {
                    origin
                        .creator_rules
                        .as_ref()?
                        .alternate_openings
                        .iter()
                        .find(|opening| opening.id == id)
                })
                .map_or(room.description.as_str(), |opening| {
                    opening.opening.as_str()
                })
        } else {
            room.description.as_str()
        };
        Some(scene)
    }

    /// A physical clause independent of the words spoken alongside it. Reading
    /// this does not advance the turn or authorize a change to another entity.
    pub(in crate::engine) fn recorded_pose(text: &str, recipe: CreatorRecipe) -> Option<String> {
        if recipe.positioned_motion() {
            Self::positioned_pose(text)
        } else if recipe.paired_motion() {
            physical_clauses(text, pose).or_else(|| physical_clauses(text, proposed_pair))
        } else if recipe.witnessed_motion() {
            physical_clauses(text, pose)
        } else {
            unquoted_action(text, pose)
        }
    }

    fn positioned_pose(text: &str) -> Option<String> {
        physical_clauses(text, pose)
            .or_else(|| physical_clauses(text, proposed_pair))
            .or_else(|| physical_clauses(text, proposed_position))
            .or_else(|| physical_clauses(text, situated_gesture))
    }

    pub fn proposed_player_pose(text: &str) -> Option<String> {
        Self::positioned_pose(text).or_else(|| {
            // Preserve the established literal reading first. Only the
            // director can propose a new, performed personal motion.
            if Self::visible_player_action(text).is_some() {
                return None;
            }
            Self::proposed_body_gesture(text).or_else(|| Self::proposed_bounded_motion(text))
        })
    }

    pub fn proposed_personal_beat(text: &str) -> Option<String> {
        let motion = scan_motion(text, demonstrated_outline, &[], true)
            .or_else(|| scan_motion(text, body_follow_through, &[], true))?;
        // Don't demote a different gesture. Invitations get a separate decision.
        (Self::proposed_player_pose(text).as_ref() == Some(&motion)
            && Self::coordinated_gesture(text).is_none()).then_some(motion)
    }

    pub fn proposed_bounded_motion(text: &str) -> Option<String> {
        Self::bounded_motion_for(text, true)
    }

    pub(in crate::engine) fn bounded_motion_for(text: &str, allow_count: bool) -> Option<String> {
        // A contraction cannot start a quotation. Restrict this reading
        // to a proposed pose: replay of ordinary untagged speech must not
        // create a demonstration that the original player never saw.
        let scan = |extract| scan_motion(text, extract, &[], allow_count);
        scan(bounded_motion).or_else(|| scan(relative_pose))
            .or_else(|| allow_count.then(|| scan(|s| personal_beat(&action_tokens(s)?, true))).flatten())
            .or_else(|| allow_count.then(|| scan(shaped_pose)).flatten())
            .or_else(|| allow_count.then(|| scan(personal_landmark)).flatten())
            .or_else(|| allow_count.then(|| scan(demonstrated_outline)).flatten())
            .or_else(|| allow_count.then(|| scan(body_follow_through)).flatten())
    }

    /// A player can demonstrate with their own body while handing a task
    /// back. Only the local movement is evidence, never a change to the
    /// target. This is opt-in on a new interpretation, not a replay rule.
    pub fn motion_at_landmark(text: &str) -> Option<String> {
        let (first, _) = text.trim().split_once(['.', '!', ';', '\n'])?;
        if !first.chars().all(|c| c.is_alphabetic() || c == ' ') {
            return None;
        }
        let tokens = action_tokens(first)?;
        if tokens.len() != first.split_whitespace().count() {
            return None;
        }
        let [_, verb, article, noun, prep, part @ ..] = &tokens[..] else {
            return None;
        };
        if excluded_pose_verb(verb) || article != "the" || prep != "with" {
            return None;
        }
        let surface = owned_surface(part)?;
        Some(format!("you moved your {surface} near the {noun}"))
    }

    pub fn proposed_body_gesture(text: &str) -> Option<String> {
        physical_clauses(text, proposed_body_motion)
    }
    fn literal_player_action(text: &str) -> Option<String> {
        physical_clauses(text, movement)
            .or_else(|| physical_clauses(text, current_posture))
            .or_else(|| physical_clauses(text, positioned_motion))
    }
    pub fn counted_player_signal(text: &str) -> Option<String> {
        physical_clauses(text, counted_gesture)
    }
    /// Explicit wire proposal only. Validate each verb under the same
    /// subject. Don't infer that saying, imagining or planning the act
    /// amounts to a demonstration, or reinterpret a saved single gesture.
    pub fn coordinated_gesture(text: &str) -> Option<String> {
        fn pair(clause: &str, allow_path: bool) -> Option<String> {
            let lower = clause.trim().to_lowercase();
            let (first, second) = lower.split_once(" and ")?;
            if !first.starts_with("i ") || first.contains(',') {
                return None;
            }
            let second = second.strip_prefix("then ").unwrap_or(second);
            let second = second.strip_prefix("i ").unwrap_or(second);
            let second = format!("i {second}");
            let beat = |part: &str| {
                Engine::visible_player_action(part)
                    .or_else(|| if allow_path { traced_path(part) } else { None })
            };
            let a = beat(first)?;
            let b = beat(&second)?;
            let b = b.strip_prefix("you ")?;
            Some(format!("{a} and {b}"))
        }
        // Preserve the first accepted pair in old multi-sentence turns.
        physical_clauses(text, |c| pair(c, false))
            .or_else(|| physical_clauses(text, |c| pair(c, true)))
    }

    pub fn proposed_path(text: &str) -> Option<String> {
        physical_clauses(text, traced_path)
            .or_else(|| physical_clauses(text, |part| outlined_motion(part, true)))
            .or_else(|| physical_clauses(text, part_at_landmark))
    }

    pub fn visible_player_action(text: &str) -> Option<String> {
        Self::visible_unqualified(text).or_else(|| physical_clauses(text, qualified_posture))
    }
    fn visible_unqualified(text: &str) -> Option<String> {
        Self::contact_motion(text).or_else(|| {
            physical_with_speech(
                text,
                air_path,
                &[" and whisper", ", whispering", " and call", " and murmur"],
            )
        })
    }
    fn contact_motion(text: &str) -> Option<String> {
        Self::literal_player_action(text)
            .or_else(|| Self::counted_player_signal(text))
            .or_else(|| physical_clauses(text, counted_contact))
    }
    pub(in crate::engine) fn recorded_player_motion(
        text: &str,
        recipe: CreatorRecipe,
    ) -> Option<String> {
        if recipe.situated_advice() {
            return if recipe.qualified_gestures() {
                Self::visible_player_action(text)
            } else if recipe.air_path() {
                Self::visible_unqualified(text)
            } else if recipe.counted_contact() {
                Self::contact_motion(text)
            } else if recipe.counted_references() {
                Self::literal_player_action(text).or_else(|| Self::counted_player_signal(text))
            } else {
                Self::literal_player_action(text)
            };
        }
        if recipe.positioned_motion() {
            return physical_clauses(text, movement)
                .or_else(|| physical_clauses(text, literal_posture))
                .or_else(|| physical_clauses(text, positioned_motion));
        }
        let literal = physical_clauses(text, movement);
        if recipe.independent_motion() {
            return literal.or_else(|| physical_clauses(text, literal_posture));
        }
        if recipe.paired_motion() {
            literal.or_else(|| physical_clauses(text, paired_movement))
        } else {
            literal
        }
    }
}

pub(in crate::engine) fn record(
    request: &Request,
    events: &mut [AcceptedEvent],
    recipe: CreatorRecipe,
) {
    let Some((text, _, _)) = request.intent.addressed_dialogue() else {
        return;
    };
    if events.iter().any(|event| matches!(&event.outcome, Effect::CreatorDialogue(effects)
        if effects.gameplay.iter().any(|effect| effect.demonstration.is_some()
            && (open_episode::has_recorded_motion(text)
                || (recipe.positioned_postures() && effect.title == super::creator_scene_position::POSTURE)))))
    {
        return;
    }
    let original = match &request.intent {
        Intent::Dialogue {
            interpretation: Some(i),
            ..
        }
        | Intent::GroupDialogue {
            interpretation: Some(i),
            ..
        } => &i.original,
        _ => text,
    };
    let proposed = if open_episode::is_wire(text) {
        open_episode::shown_pose(text, original, recipe)
    } else {
        None
    };
    let motion = if recipe.witnessed_motion() {
        Engine::recorded_player_motion(original, recipe)
    } else {
        visible_motion(original)
    };
    let contact = open_episode::surface_contact(text, original);
    let coordinated = proposed.as_ref()
        .filter(|p| Engine::coordinated_gesture(original).as_ref() == Some(*p))
        .cloned();
    let Some(action) = contact.clone().or(coordinated).or(motion).or(proposed) else {
        return;
    };
    for event in events {
        let Effect::CreatorDialogue(fx) = &mut event.outcome else {
            continue;
        };
        fx.input_kind = Some(CreatorInputKind::Mixed);
        fx.gameplay.insert(
            0,
            CreatorGameplayEffect {
                custody_source: None,
                position: None,
                division: None,
                demonstration: Some(action.clone()),
                testimony: None,
                accord: None,
                handoff: None,
                conduct: None,
                practical: None,
                trust: None,
                kind: CreatorGameplayKind::Performed,
                title: "Visible demonstration".into(),
                detail: if contact.is_some() {
                    format!(
                        "Those present saw that {action}. What reached each witness is still open."
                    )
                } else {
                    format!(
                        "Those present saw that {action}. Its meaning is still yours to explain."
                    )
                },
                source: event.sequence,
                agreement: None,
            },
        );
        break;
    }
}

fn asks_about_hand(word: &str, recipe: CreatorRecipe) -> bool {
    word == "hand" || recipe.plural_hand_recall() && word == "hands"
}

fn topic(w: &str) -> &str {
    match w.trim_end_matches('s') {
        "hand" | "palm" | "finger" | "thumb" | "wrist" => "hand",
        "sleeve" | "cuff" => "sleeve",
        other => other,
    }
}

fn identifies_motion(term: &str, recipe: CreatorRecipe) -> bool {
    if recipe.positioned_motion() && personal_surface(term) {
        return true;
    }
    if recipe.paired_motion()
        && matches!(
            term.trim_end_matches('s'),
            "ankle" | "toe" | "feet" | "pinkie" | "pinky"
        )
    {
        return true;
    }
    matches!(
        topic(term),
        "hand"
            | "sleeve"
            | "head"
            | "elbow"
            | "shoulder"
            | "chin"
            | "knee"
            | "arm"
            | "foot"
            | "heel"
            | "eye"
            | "collar"
    )
}

/// A named person or the word "said" does not make an account about a palm
/// evidence about a chin. An unspecific question may refer to the latest account.
fn matches_digit(query: &str, evidence: &str) -> bool {
    let tokens = words(query).collect::<Vec<_>>();
    let evidence = words(evidence).collect::<Vec<_>>();
    tokens.windows(2).all(|pair| {
        !matches!(
            pair[0].as_str(),
            "little" | "small" | "index" | "middle" | "ring" | "big"
        ) || !matches!(pair[1].trim_end_matches('s'), "finger" | "toe")
            || evidence.windows(2).any(|w| {
                w[0] == pair[0] && w[1].trim_end_matches('s') == pair[1].trim_end_matches('s')
            })
    })
}

pub(super) fn relevant_account(query: &str, evidence: &str, recipe: CreatorRecipe) -> Option<bool> {
    if recipe.paired_motion() && !matches_digit(query, evidence) {
        return Some(false);
    }
    let terms = topic_words(query);
    let mut asked = terms
        .iter()
        .filter(|w| identifies_motion(w, recipe))
        .peekable();
    asked.peek()?;
    Some(asked.any(|w| {
        words(evidence).any(|part| {
            w.trim_end_matches('s') == part.trim_end_matches('s')
                || asks_about_hand(w, recipe) && topic(&part) == "hand"
        })
    }))
}

/// Resolve an elliptical observation question only from the speaker's most
/// recent shared exchange. Naming an object, changing scene, or moving the
/// conversation to another topic leaves the normal observation handler in charge.
pub(super) fn conversational_subject(
    engine: &Engine,
    speaker: &str,
    query: &str,
    recipe: CreatorRecipe,
) -> Option<String> {
    if !query.contains('?') {
        return None;
    }
    let name = words(&engine.state.actors.get(speaker)?.name).collect::<Vec<_>>();
    let question = words(query)
        .filter(|w| !name.contains(w))
        .collect::<Vec<_>>();
    let phrase = question.join(" ");
    if !matches!(
        phrase.as_str(),
        "what did you see"
            | "what did you actually see"
            | "what did you notice"
            | "what did you personally see"
            | "what did you see yourself"
    ) {
        return None;
    }
    let player = &engine.seed.player;
    for receipt in engine.receipts().iter().rev() {
        if receipt.events().iter().any(|e| {
            matches!(e.outcome(), Effect::Moved {actor, ..}
                if actor == player || actor == speaker)
        }) {
            return None;
        }
        let Some(claim) = receipt.events().iter().find_map(|e| match e.outcome() {
            Effect::Said(c) if &c.speaker == player && e.witnesses().contains(speaker) => Some(c),
            _ => None,
        }) else {
            continue;
        };
        let effects = receipt.events().iter().find_map(|e| match e.outcome() {
            Effect::CreatorDialogue(fx) if e.witnesses().contains(speaker) => Some(fx),
            _ => None,
        });
        if let Some(fx) = effects {
            for g in &fx.gameplay {
                if let Some(motion) = &g.demonstration {
                    return Some(motion.clone());
                }
                if let Some(t) = &g.testimony {
                    if t.observer == speaker || t.listeners.iter().any(|id| id == speaker) {
                        return t.evidence.strip_prefix("I saw that ").map(str::to_owned);
                    }
                }
            }
            if recipe.paired_motion() {
                if let Some(action) = recover_paired_movement(receipt, fx, recipe) {
                    return Some(action);
                }
            }
        } else if let Some(motion) = Engine::recorded_player_motion(&claim.text, recipe) {
            return Some(motion);
        }
        // The last turn may itself have asked about a particular movement.
        // Preserve only its named topic. The subsequent lookup must still
        // independently find a real observation or an attributed report.
        let previous = claim.text.to_lowercase();
        if ["saw me", "see me", "saw my", "see my"]
            .iter()
            .any(|p| previous.contains(p))
        {
            let topics = words(&previous)
                .filter(|w| identifies_motion(w, recipe))
                .collect::<Vec<_>>();
            if !topics.is_empty() {
                return Some(topics.join(" "));
            }
        }
        return None;
    }
    None
}

pub(super) struct LocatedQuestion {
    pub place: String,
    pub broad: bool,
    subject: String,
}

/// Only treat a complete authored place following a locative preposition as
/// scope. "The dome ticket" can name a prop even when "Dome" is a place.
pub(super) fn located_question(
    engine: &Engine,
    speaker: &str,
    text: &str,
    recipe: CreatorRecipe,
) -> Option<LocatedQuestion> {
    if !recipe.located_motion() {
        return None;
    }
    let origin = engine.seed.initial_world.as_ref()?;
    let tokens: Vec<_> = words(text).collect();
    for (i, word) in tokens.iter().enumerate() {
        if !matches!(word.as_str(), "at" | "in" | "inside") {
            continue;
        }
        let start = i + 1 + usize::from(tokens.get(i + 1).is_some_and(|w| w == "the"));
        let Some(tail) = tokens.get(start..) else {
            continue;
        };
        let candidate = origin
            .accepted
            .locations
            .iter()
            .filter_map(|loc| {
                let name = words(&loc.name)
                    .skip_while(|w| w == "the")
                    .collect::<Vec<_>>();
                if name.is_empty() || !tail.starts_with(&name) {
                    return None;
                }
                let end = start + name.len();
                if tokens.get(end).is_some_and(|w| {
                    !matches!(
                        w.as_str(),
                        "when"
                            | "before"
                            | "after"
                            | "with"
                            | "while"
                            | "what"
                            | "which"
                            | "where"
                            | "and"
                            | "did"
                            | "last"
                            | "just"
                            | "again"
                            | "today"
                            | "yesterday"
                    )
                }) {
                    return None;
                }
                Some((end, &loc.name))
            })
            .max_by_key(|(end, _)| *end);
        let Some((end, place)) = candidate else {
            continue;
        };
        let mut subject = tokens[..i].to_vec();
        subject.extend_from_slice(&tokens[end..]);
        let speaker_name = words(&engine.state.actors.get(speaker)?.name).collect::<Vec<_>>();
        let q = subject
            .strip_prefix(speaker_name.as_slice())
            .or_else(|| {
                speaker_name
                    .first()
                    .and_then(|w| subject.strip_prefix(std::slice::from_ref(w)))
            })
            .unwrap_or(&subject);
        let broad = broad_motion_question(q);
        return Some(LocatedQuestion {
            place: place.clone(),
            broad,
            subject: subject.join(" "),
        });
    }
    None
}

fn broad_motion_question(q: &[String]) -> bool {
    let plain = q
        .iter()
        .filter(|w| {
            !matches!(
                w.as_str(),
                "personally"
                    | "actually"
                    | "really"
                    | "exactly"
                    | "firsthand"
                    | "yourself"
                    | "back"
                    | "just"
                    | "there"
            )
        })
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    matches!(
        plain.as_str(),
        "what did you see me do"
            | "what did you see"
            | "what did you observe"
            | "what did you observe me do"
            | "what did you notice"
            | "what did i do"
            | "what did you see me doing"
            | "do you remember what i did"
            | "tell me what you saw me do"
            | "what do you remember seeing me do"
    )
}

/// Only a bare retrospective reference can stand in for a witnessed act.
/// An explicit object, place or other person needs its own evidence.
pub(super) fn asks_what_was_shown(text: &str) -> bool {
    let Some((first, _)) = text.split_once('?') else {
        return false;
    };
    let clause = first.trim().to_lowercase();
    let stem = [
        "what did i show you",
        "what did i just show you",
        "do you remember what i showed you",
        "what did you see me show you",
    ]
    .into_iter()
    .find_map(|stem| clause.strip_prefix(stem));
    matches!(
        stem,
        Some("" | " earlier" | " before" | " just now" | " a moment ago")
    )
}

pub(super) fn find(
    engine: &Engine,
    speaker: &str,
    query: &str,
    recipe: CreatorRecipe,
) -> Option<(String, String, u64)> {
    let located = located_question(engine, speaker, query, recipe);
    let subject = located.as_ref().map_or(query, |q| q.subject.as_str());
    let terms = topic_words(subject);
    let question = subject.to_lowercase();
    let generic = located.as_ref().map_or_else(
        || {
            // An unrecognized location or explicit prop is not a wildcard for
            // the last gesture. A named body part can still match its own record.
            const OBJECT_OR_PLACE: [&str; 5] = [
                " at the ",
                " in the ",
                " inside the ",
                " on the ",
                " with the ",
            ];
            let refers_to_motion = |clause: &str| {
                [
                    "what i did",
                    "what you saw me do",
                    "what did you see me do",
                    "the movement",
                    "the gesture",
                    "the signal",
                    "my movement",
                    "my gesture",
                    "my signal",
                ]
                .iter()
                .any(|phrase| clause.contains(phrase))
            };
            let has_other_subject =
                |clause: &str| OBJECT_OR_PLACE.iter().any(|p| clause.contains(p));
            if recipe.situated_advice() {
                // Resolve the reference in its own clause. An alternative job or
                // position in the next clause does not change which gesture was meant.
                question
                    .split(['.', '?', '!', ';'])
                    .flat_map(|s| s.split(" while "))
                    .flat_map(|s| s.split(" or "))
                    .any(|clause| refers_to_motion(clause) && !has_other_subject(clause))
            } else {
                let first_question = question.split('?').next().unwrap_or(&question);
                refers_to_motion(&question)
                    && !(recipe.located_motion() && has_other_subject(first_question))
            }
        },
        |q| q.broad,
    );
    // The same first-person question can be asked without naming a place.
    // Require a whole question about the player's own action, never an
    // object, another person's gesture, or an unqualified "what did you see?".
    let generic = generic || recipe.qualified_motion_recall() && located.is_none() && query.split_once('?').is_some_and(|(q, _)| {
        let tokens = words(q).collect::<Vec<_>>();
        tokens.iter().any(|w| w == "me" || w == "i") && broad_motion_question(&tokens)
    });
    let generic = generic || (recipe.indirect_motion_recall() && asks_what_was_shown(query));
    let identified = terms
        .iter()
        .filter(|w| identifies_motion(w, recipe))
        .collect::<Vec<_>>();
    // "What did you see on the ticket?" asks about the ticket, even when
    // this observer had an unrelated encounter with the player at their seat.
    if !generic && identified.is_empty() {
        return None;
    }
    let previous_place = [
        "before we came",
        "before we left",
        "back at",
        "before we arrived",
    ]
    .iter()
    .any(|phrase| query.to_lowercase().contains(phrase));
    let origin = engine.seed.initial_world.as_ref()?;
    let player = &engine.seed.player;
    let mut location = &engine.seed.actors.get(player)?.location;
    let current = &engine.state.actors.get(speaker)?.location;
    let mut found = None;
    let mut best = 0;
    for receipt in engine.receipts() {
        let initial_location = location;
        for event in receipt.events() {
            if let Effect::Moved { actor, to, .. } = event.outcome() {
                if actor == player {
                    location = to;
                }
            }
        }
        let effect = receipt.events().iter().find(|e| {
            matches!(e.outcome(), Effect::CreatorDialogue(_)) && e.witnesses().contains(speaker)
        });
        let player_claim = || {
            receipt.events().iter().find_map(|e| match e.outcome() {
                Effect::Said(claim)
                    if &claim.speaker == player && e.witnesses().contains(speaker) =>
                {
                    Some((claim.text.as_str(), e.sequence()))
                }
                _ => None,
            })
        };
        let motion = if let Some(event) = effect {
            let Effect::CreatorDialogue(fx) = event.outcome() else {
                continue;
            };
            fx.gameplay
                .iter()
                .find_map(|e| e.demonstration.clone())
                .map(|a| (a, event.sequence()))
                .or_else(|| {
                    if fx.gameplay_version.is_some_and(|v| v >= 307) {
                        return recipe
                            .paired_motion()
                            .then(|| recover_paired_movement(receipt, fx, recipe))
                            .flatten()
                            .map(|a| (a, event.sequence()));
                    }
                    let (text, _) = player_claim()?;
                    let action = if recipe.witnessed_motion() {
                        Engine::recorded_player_motion(text, recipe)
                    } else {
                        visible_motion(text)
                    }?;
                    Some((action, event.sequence()))
                })
        } else if recipe.witnessed_motion() {
            // Earlier group turns sometimes stored only the verbatim addressed
            // claims. Read that person's witnessed player line, never the NPC's
            // rendering or the location's full population.
            player_claim().and_then(|(text, source)| {
                Engine::recorded_player_motion(text, recipe).map(|motion| (motion, source))
            })
        } else {
            None
        };
        let Some((action, source)) = motion else {
            continue;
        };
        let observed_location = if recipe.located_motion() {
            // A move later in the same receipt cannot relocate an earlier observation.
            receipt
                .events()
                .iter()
                .take_while(|e| e.sequence() <= source)
                .fold(initial_location, |at, e| match e.outcome() {
                    Effect::Moved { actor, to, .. } if actor == player => to,
                    _ => at,
                })
        } else {
            location
        };
        let slot = observed_location
            .rsplit('-')
            .next()?
            .parse::<usize>()
            .ok()?;
        let place = &origin.accepted.locations.get(slot)?.name;
        if located.as_ref().is_some_and(|q| q.place != *place) {
            continue;
        }
        if recipe.paired_motion() && !matches_digit(&question, &action) {
            continue;
        }
        let significant: Vec<_> = words(&action)
            .filter(|w| !matches!(w.as_str(), "you" | "your" | "the" | "with" | "out" | "that"))
            .collect();
        let overlap = terms
            .iter()
            .filter(|w| significant.iter().any(|word| topic(w) == topic(word)))
            .count();
        let shares_body_part = identified.iter().any(|w| {
            significant.iter().any(|word| {
                w.trim_end_matches('s') == word.trim_end_matches('s')
                    || asks_about_hand(w, recipe) && topic(word) == "hand"
            })
        });
        if !identified.is_empty() && !shares_body_part || overlap == 0 && !generic {
            continue;
        }
        let rank = 1
            + overlap
            + if previous_place && location != current {
                32
            } else {
                0
            };
        if rank >= best {
            found = Some((place.clone(), action, source));
            best = rank;
        }
    }
    found
}

#[cfg(test)]
mod movement_reading_tests {
    use super::{positioned_motion, positioned_parts};

    #[test]
    fn positioned_contact_requires_a_complete_relation_between_owned_parts() {
        assert_eq!(
            positioned_motion("i press my left palm against my chest").as_deref(),
            Some("you pressed your left palm against your chest")
        );
        assert_eq!(positioned_parts(&[]), None);
        for text in [
            "i press",
            "i press my palm against",
            "i press my palm against her chest",
            "i press my palm against the gate",
            "i wave my palm against my chest",
        ] {
            let tokens = text
                .split_whitespace()
                .map(str::to_owned)
                .collect::<Vec<_>>();
            assert_eq!(positioned_parts(&tokens), None, "{text}");
        }
    }
}
