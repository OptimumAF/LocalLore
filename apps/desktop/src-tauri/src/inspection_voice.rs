use super::{spoken, Fallback, Generation, Role};
use serde_json::json;

/// Invite the player to decide how to obtain a clearer view of the same part.
/// The engine supplies the finding and checks the complete proposed reply.
pub(super) fn question(
    speaker: &str,
    place: &str,
    part: &str,
    target: &str,
    generate: &mut impl FnMut(Generation) -> Result<String, Fallback>,
) -> Option<String> {
    let prompt = format!(
        "You are {speaker} in the {place}. You want to look at the {part} of the {target} from another angle, but the visitor gets to decide. Ask their permission to try one small adjustment. Keep this part as the subject of your question. No extra tools. Complete one short line."
    );
    let schema = json!({
        "type": "object",
        "properties": {
            "reply": {
                "type": "string",
                "pattern": r"^(Could we|Shall we|Can we) (take another look|try another angle|look again|wait) [^,.!?\n]{4,62}\?$"
            }
        },
        "required": ["reply"],
        "additionalProperties": false
    });
    let raw = generate(Generation {
        role: Role::Narrator,
        prompt,
        schema: Some(schema),
        max_tokens: 78,
    })
    .ok()?;
    spoken(&raw)
}
