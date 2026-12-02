//! Proposed investigations may invent a method. A physical object that the
//! speaker treats as already present needs a source shared with this audience.
use super::{noun_key, words, CreatorVoiceContext};

fn in_list(word: &str, list: &str) -> bool {
    list.split_ascii_whitespace()
        .any(|candidate| word == candidate)
}

const SPATIAL: &str = "in at on onto inside into beneath under underneath behind beside against across above below through near from between around atop within along";
const HANDLE: &str = "use using take hold holding place put set lift carry move push pull roll turn tilt adjust attach fasten rest lay slide bring open close hand touch grasp pick lean mount hang prop support lower raise aim point angle rotate";
const SUBJECT_VERB: &str = "reach fit collapse bend catch contain blocks obstructs affects changes falls casts makes shows meets stays stops gets";
const BOUNDARY: &str = "a an the this that these those my your our its their and or as if when while then so before after in out up down back there here for by at of to with without which who whose where how can could may might would should will does do did is are was were be being been has have had s flat upright steady together apart";
const ABSTRACT: &str = "setup setups width size outline shape sides center centre middle top bottom first second original changed difference amount length interval reading readings comparison comparisons spacing range way time meantime end beginning start moment point way case basis result results response question answers answer permission credit difference distance height position location angle curvature pressure weight direction observation evidence account report condition trial procedure measurement work idea view chance option consequences possibility outcome";
const INTRODUCE: &str = "make making build building create creating construct constructing assemble assembling bring bringing supply supplying provide providing find finding locate locating borrow borrowing fetch fetching offer offering draw drawing improvise improvising";
const EXISTENCE: &str = "have had found obtain obtained get got available find bring make build supply provide fetch borrow";

fn head<'a>(tail: &'a [String]) -> Option<&'a str> {
    let phrase = tail.iter().take(5).take_while(|w| {
        !in_list(w, BOUNDARY)
            && !in_list(w, SPATIAL)
            && !in_list(w, HANDLE)
            && !in_list(w, SUBJECT_VERB)
    });
    phrase.last().map(String::as_str)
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

impl CreatorVoiceContext {
    pub fn ungrounded_prop(&self, line: &str) -> Option<String> {
        let tokens: Vec<_> = words(line).collect();
        let proposal = tokens.iter().any(|w| {
            in_list(
                w,
                "could would should shall might may can suppose suggest propose maybe",
            )
        }) || tokens
            .windows(2)
            .any(|p| p == ["what", "if"] || p == ["let", "s"]);
        if !proposal {
            return None;
        }
        for (index, pair) in tokens.windows(2).enumerate() {
            let definite = in_list(&pair[1], "the this that those these");
            let uses_an_instrument = in_list(&pair[1], "a an")
                && in_list(&pair[0], "use using with through against");
            if !definite && !uses_an_instrument {
                continue;
            }
            // A definite object may follow any verb, including an unfamiliar
            // author's predicate. Checking only known manipulation verbs let
            // unsupported locations through as direct objects.
            let at = index + 1;
            let Some(name) = head(&tokens[at + 1..]) else {
                continue;
            };
            let key = noun_key(name);
            if in_list(key, ABSTRACT)
                || self.character.shared_vocabulary.contains(key)
                || introduced_in_proposal(&tokens, at, key)
            {
                continue;
            }
            let supported = std::iter::once(self.player_words.as_str())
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
                .any(|source| words(source).any(|w| noun_key(&w) == key));
            if !supported {
                return Some(name.to_owned());
            }
        }
        None
    }
}
