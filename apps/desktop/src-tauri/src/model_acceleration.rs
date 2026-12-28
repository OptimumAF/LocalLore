use locallore_local_runtime::{Error, Generation, LocalRuntime, Role};
use serde::Deserialize;
use serde_json::json;

pub(crate) const VULKAN_WORKER_SHA: Option<&str> = option_env!("LOCALLORE_VULKAN_WORKER_SHA256");

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Mode {
    Auto,
    CpuOnly,
}

// A fixed, synthetic scene exercises schema-constrained and natural outputs.
// Use two fresh contexts, the same work on each backend, and compare elapsed
// time as well as decode rate so early model termination cannot fake a win.
pub(super) fn probe(
    runtime: &mut LocalRuntime,
    cancel: &impl Fn() -> bool,
) -> Result<(f64, f64), Error> {
    let scene = "A boat is moored outside the village. The keeper has the key and will lend it to a visitor. ".repeat(22);
    let structured = runtime.generate(
        Generation {
            role: Role::Director,
            prompt: format!("{scene}\nReturn the object with the answer 'key'."),
            schema: Some(json!({
                "type": "object",
                "properties": {"answer": {"type": "string", "enum": ["key"]}},
                "required": ["answer"],
                "additionalProperties": false
            })),
            max_tokens: 24,
        },
        cancel,
    )?;
    if serde_json::from_str::<serde_json::Value>(&structured.text).ok()
        != Some(json!({"answer": "key"}))
    {
        return Err(Error::Runtime);
    }
    let dialogue = runtime.generate(
        Generation {
            role: Role::Narrator,
            prompt: format!("{scene}\nWrite two short sentences of dialogue for the keeper, greeting a visitor and offering the key."),
            schema: None,
            max_tokens: 24,
        },
        cancel,
    )?;
    let m = dialogue.metrics;
    if dialogue.text.trim().is_empty() || m.output_tokens < 8 || m.decode_ms <= 0.0 {
        return Err(Error::Runtime);
    }
    Ok((
        structured.metrics.total_ms + m.total_ms,
        m.decode_ms / f64::from(m.output_tokens),
    ))
}
