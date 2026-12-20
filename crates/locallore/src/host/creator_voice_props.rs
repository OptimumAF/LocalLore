//! Proposed investigations may invent a method. A physical object that the
//! speaker treats as already present needs a source shared with this audience.
use super::{noun_key, words, CreatorVoiceContext};

fn in_list(word: &str, list: &str) -> bool {
    list.split_ascii_whitespace()
        .any(|candidate| word == candidate)
}

const SPATIAL: &str = "in at on onto inside into beneath under underneath behind beside against across above below through near from between around atop within along";
const HANDLE: &str = "use using take hold holding place put set lift carry move push pull roll turn tilt adjust attach fasten rest lay slide bring open close hand touch grasp pick lean mount hang prop support lower raise aim point angle rotate";
const SUBJECT_VERB: &str = "reach fit collapse bend catch contain blocks obstructs affects changes falls casts makes shows meets stays stops gets would should could can may might will seems looks hangs appears";
// A subject starts a new clause. In "with that, I'd help" the contraction
// isn't an object, and in "with that pulley, I'd help" the pulley still is.
const BOUNDARY: &str = "i you we they she he it itself themselves instead but maybe a an the this that these those my your our its their and or as because if when while then so before after in out up down back there here for by at of to with without which who whose where how can could may might would should will does do did is are was were be being been has have had s flat upright steady together apart";
const ABSTRACT: &str = "setup setups width size outline shape sides center centre middle top bottom first second original changed difference amount length interval reading readings comparison comparisons spacing range way time meantime end beginning start moment point way case basis result results response question answers answer permission credit difference distance height position location angle curvature pressure weight direction observation evidence account report condition trial procedure measurement work idea view chance path cue sign choice voice pause sound rhythm movement tempo nod gesture hand finger step look side meaning change detail part space option consequences possibility outcome";
const INTRODUCE: &str = "make making build building create creating construct constructing assemble assembling bring bringing supply supplying provide providing find finding locate locating borrow borrowing fetch fetching offer offering draw drawing improvise improvising";
const EXISTENCE: &str = "have had found obtain obtained get got available find bring make build supply provide fetch borrow";

fn head(tail: &[String]) -> Option<&str> {
    let phrase = tail.iter().take(5).take_while(|w| {
        !in_list(w, BOUNDARY)
            && !in_list(w, SPATIAL)
            && !in_list(w, HANDLE)
            && !in_list(w, SUBJECT_VERB)
    });
    // A repeat can modify the operation ("tilt the glass again").
    // Check the actual object even when the adverb precedes a place.
    let mut last = None;
    for word in phrase {
        if word != "again" || last.is_none() {
            last = Some(word.as_str());
        }
    }
    last
}

fn introduced_in_proposal(tokens: &[String], at: usize, object: &str) -> bool {
    // A definite reference may refer back to an object the NPC just suggested
    // making, bringing or finding. Mere earlier use of its name is insufficient.
    let prior = &tokens[..at];
    for (index, word) in prior.iter().enumerate() {
        if word != "a" && word != "an" && word != "some" {
            continue;
        }
        if head(&prior[index + 1..]).is_some_and(|w| noun_key(w) == object) {
            let before = &prior[index.saturating_sub(6)..index];
            if before.iter().any(|w| in_list(w, INTRODUCE))
                || before.iter().any(|w| w == "if" || w == "suppose")
                    && before.iter().any(|w| in_list(w, EXISTENCE))
            {
                return true;
            }
        }
    }
    // "Could we use the ... if we can find one?" is an explicit availability check.
    tokens[at + 1..].split(|w| w == "if").skip(1).any(|clause| {
        clause.iter().any(|w| in_list(w, EXISTENCE))
            && clause
                .iter()
                .any(|w| w == "one" || w == "it" || noun_key(w) == object)
    })
}

// A new method is welcome. A thing someone says they can see or already
// have requires support even in a statement without a modal verb.
fn unsupported(line: &str, known: impl Fn(&str) -> bool) -> Option<String> {
    let tokens: Vec<_> = words(line).collect();
    // A participle after a comma starts a fresh clause. Keep scanning
    // that clause for other objects, but don't include it in the noun
    // before it. Keep the full token stream for proposal context.
    let mut count = 0;
    let breaks = line.split(',').filter_map(|part| {
        count += words(part).count();
        tokens.get(count).is_some_and(|w| w.ends_with("ing")).then_some(count)
    }).collect::<Vec<_>>();
    let proposal = tokens.iter().any(|w| {
        in_list(
            w,
            "could would should shall might may can suppose suggest propose maybe",
        )
    }) || tokens
        .windows(2)
        .any(|p| p == ["what", "if"] || p == ["let", "s"]);
    let perception = tokens.iter().any(|w| {
        in_list(
            w,
            "saw see notice noticed visible found hanging resting lying",
        )
    });
    for (index, pair) in tokens.windows(2).enumerate() {
        let spatial = in_list(&pair[0], SPATIAL);
        let handling = in_list(&pair[0], HANDLE) || in_list(&pair[0], "with via");
        let definite = in_list(&pair[1], "the this that these those");
        let instrument = in_list(&pair[1], "a an")
            && (handling || spatial || in_list(&pair[0], "of see saw notice noticed s is was"));
        if !(definite && (proposal || spatial || handling || perception) || instrument) {
            continue;
        }
        // In "I can see that working with ..." the demonstrative is
        // the object, followed by a participle. Keep checking subsequent
        // phrases (and real nouns such as "that working clock").
        if matches!(pair[0].as_str(), "see" | "saw")
            && matches!(pair[1].as_str(), "that" | "this")
            && tokens.get(index + 2).is_some_and(|w| w.ends_with("ing"))
            && tokens.get(index + 3).is_none_or(|w| in_list(w, BOUNDARY) || in_list(w, SPATIAL))
        {
            continue;
        }
        // A timing clause in a suggestion ("before the lights dim")
        // isn't a claim to see or use that prop. Continue scanning the
        // clause for actual handling, instruments and spatial relations.
        if proposal && !perception && matches!(pair[0].as_str(), "before" | "after" | "when" | "while")
            && tokens.get(index + 3).is_some_and(|w| !in_list(w, BOUNDARY))
        {
            continue;
        }
        let at = index + 1;
        // In "make the X more/less Y", Y describes the change. It isn't
        // the thing being changed. Still check X (including any modifiers).
        let end = breaks.iter().copied().find(|&i| i > at + 1).unwrap_or(tokens.len());
        let tail = &tokens[at + 1..end];
        let noun = if matches!(pair[0].as_str(), "make" | "makes" | "made" | "making") {
            tail.iter()
                .position(|w| matches!(w.as_str(), "more" | "less"))
                .filter(|&i| (1..5).contains(&i))
                .map_or(tail, |i| &tail[..i])
        } else {
            tail
        };
        let Some(name) = head(noun) else {
            continue;
        };
        // In “keep the wheel turning” the last word describes what
        // the object is doing. Still verify the object, and don't
        // reinterpret an isolated noun such as “the painting”.
        let ongoing = matches!(pair[0].as_str(), "keep" | "keeps" | "keeping")
            && name.ends_with("ing");
        let name = if ongoing && !known(noun_key(name))
        {
            noun.iter().position(|token| token == name)
                .and_then(|i| head(&noun[..i])).unwrap_or(name)
        } else { name };
        let key = noun_key(name);
        if !in_list(key, ABSTRACT) && !known(key) && !introduced_in_proposal(&tokens, at, key) {
            return Some(name.to_owned());
        }
    }
    None
}

impl CreatorVoiceContext {
    pub fn ungrounded_prop(&self, line: &str) -> Option<String> {
        unsupported(line, |key| {
            self.character.shared_vocabulary.contains(key)
                || std::iter::once(self.player_words.as_str())
                    .chain(self.accepted_reply.as_deref())
                    .chain(self.open_method.as_deref())
                    .chain(self.character.scene.as_deref())
                    .chain(self.character.location_name.as_deref())
                    .chain(self.character.persona.as_deref())
                    .chain(self.keeper_terms.iter().map(|k| k.resource.as_str()))
                    .chain(
                        self.character
                            .witnessed_dialogue
                            .iter()
                            .filter(|line| line.speaker == "player")
                            .map(|line| line.text.as_str()),
                    )
                    .chain(self.character.witnessed_work.iter().map(String::as_str))
                    .chain(
                        self.accepted_outcomes
                            .iter()
                            .map(|effect| effect.detail.as_str()),
                    )
                    .any(|source| words(source).any(|w| noun_key(&w) == key))
        })
    }
}

impl super::WayfindingScene {
    /// Use this audience's evidence even when the model writes speech as
    /// part of interpreting an action, before the ordinary voice pass.
    pub fn unsupported_object(&self, draft: &str, line: &str) -> Option<String> {
        unsupported(line, |key| {
            self.known_terms.contains(key)
                || [
                    draft,
                    self.here.as_str(),
                    self.disposition.as_str(),
                    self.own_persona.as_str(),
                ]
                .into_iter()
                .chain(self.current_place.as_deref())
                .chain(
                    self.opening_evidence
                        .as_deref()
                        .filter(|_| self.opening_belongs_to_speaker),
                )
                .chain(self.evidence.iter().map(String::as_str))
                .chain(self.props.iter().map(|p| p.0.as_str()))
                .chain(self.last_shared_movement.as_deref())
                .any(|source| words(source).any(|w| noun_key(&w) == key))
        })
    }
}
