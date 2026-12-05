# LocalLore: choosing a working context window

Follow-up to [#665](https://github.com/OptimumAF/LocalLore/issues/665). This
study uses local synthetic saves and diagnostic workers. The player profile
and shipped worker are unchanged.

## What actually overflowed

The same `loan-promise` save and `to-lender` request (“I move to pier.”) failed
before inference on both CPU Qwen profiles. A temporary worker probe captured
the input count **after** applying each model's chat template:

| Model | Actual formatted input | Reserved generation | Total | Over 4,096 |
| --- | ---: | ---: | ---: | ---: |
| Bundled Qwen3-0.6B | 3,903 | 350 | 4,253 | 157 |
| Qwen3.5-4B | 3,894 | 350 | 4,244 | 148 |

The forwarded prompt was 13,900 UTF-8 bytes with a 288-byte schema. The simple
byte estimate for those two objects was 3,547 tokens, before the reserve
and repair allowance. The prompt carried 35 selected records, including 17
observations and 11 current-state records. This is a real per-turn prompt
budget mismatch. It does not mean that the save itself exceeded 4K.

## Native replay and cost

The temporary 8K workers accepted the original captured director request
without removing any input or lowering its 350-token output cap. The bundled
Qwen on CPU produced the expected `{"op":"move","to":"pier"}` command in
18.16 seconds, of which 17.38 seconds was prefill. Qwen3.5 on the RTX 3080
produced that same command in 32.28 seconds, including 27.05 seconds of prefill.
These are raw, structured model proposals. The replays did not commit a turn
or run the later promise question.

A separate raw bundled-CPU replay capped this one move at 192 output tokens.
The original 3,903 input tokens then fit within 4K (4,095 total), and the
model returned the same 14-token command. This fixes this admission failure
without 8K, but is not a reason to lower the output cap on all turns.

For an unchanged 522-token dialogue prompt with a 128-token generation cap,
the bundled CPU worker's two reply times were 3.56/3.94 seconds at 4K and
3.43/4.02 seconds at 8K. Its peak process working set increased from
1.12 to 1.55 GiB (about 448 MiB). Doubling the window did not double the
number of tokens processed. Filling the window is a different test: the
3,903-token director prompt alone took 17.38 seconds to prefill on the
8K bundled CPU run. These small local samples are not hardware qualification.

The Gemma 3 Vulkan short-prompt comparison refused to fit the model at both
4K and 8K under the live memory budget. There is no GPU memory or latency
comparison for those two Gemma runs.

## Upper-ceiling probe

A second diagnostic build tested the bundled Qwen on the same 63.5 GiB
Windows workstation. Each row starts one worker and runs the same 522-token
dialogue prompt with a 128-token output cap:

| Configured window | Bundled CPU reply | Peak worker working set |
| --- | ---: | ---: |
| 8,192 | 2.95 s | 1.55 GiB |
| 16,384 | 3.28 s | 2.43 GiB |
| 32,768 | 3.99 s | 4.18 GiB |

These are single, short-prompt samples and process working-set peaks, not
worst-case memory or support recommendations. A separate dense synthetic
prompt with 6,844 input tokens completed in 33.51 seconds at 8K on CPU;
33.06 seconds went to prefill, and the reply recalled the exact passphrase.
With 11,444 input tokens in a 16K window, the same model had no visible reply
by the 60-second worker deadline. It was cancelled at 60.10 seconds and
peaked at 2.44 GiB of worker working set. It had enough memory to open the
window but did not meet the operation deadline.

On the RTX 3080, the bundled model refused offload at both 8K and 16K in
this run. The initial NVIDIA sample showed 827 MiB free on the 10 GiB card;
the worker returned `offload_memory` before generating. This is a live-budget
observation, not a claim that every RTX 3080 is limited to 4K.

The synthetic recall probe measures the cost of sending more input; it is
not a narrative quality evaluation.

## Recommended direction

Keep 4K as the default for now. Count the **actual formatted prompt** with the
selected tokenizer and reserve space for its reply before calling generation.
When a request is too large, re-pack eligible context by dropping lower-value
material or shortening redundant representations while preserving required
rules, current state and evidence needed to decide the turn. If the required
material still does not fit, an independently qualified 8K profile can give
the director extra room. Do not give every narrator call an 8K prompt.

For deep settings, keep durable canon and lore outside the model window.
Retrieve the current scene, relevant older events, unresolved promises and
their sources. Enforce story, time, branch and observer visibility before any
of it reaches the model. See [memory and retrieval](../MEMORY_AND_RETRIEVAL.md).
A larger window cannot correct a character's unsupported claim when the right
evidence was already in the prompt.

The next quality comparison should use the same saved scenes and output caps:
compare token-aware 4K packing against 8K with additional relevant evidence.
Check a promise after unrelated scenes, conflicting lore from different
witnesses, an open thread, and a dense consequential choice. Record correct
retrieval, correct use of evidence, time to the visible reply and memory on
the CPU minimum and a qualified GPU. The window should grow only where it
improves those results enough to pay for its cost.

## Settings recommendation

If larger windows qualify, expose **Maximum context** under advanced local
model settings. Start with **Auto**, **4K** and **8K**. A choice is a ceiling,
not a target prompt size or a command to preallocate that entire window. Auto
should use the smallest qualified window that fits the required evidence.
Treat **16K** as a separate experimental tier to qualify. Do not expose a
free-form number or ship **32K** on the strength of an allocation test.

Validate the choice for the exact model, worker, and backend. Check the
model's supported window, live available RAM and commit, the GPU memory
budget (including shared-memory pressure where applicable), and room for the
weights, attention cache, and compute buffers. A successful allocation is
insufficient: a representative long turn must also complete within the
playback deadline. Warn if a usable setting is noticeably slower; refuse a
setting that cannot reliably complete. Capacity differs between CPU and
Vulkan and can change while another program uses the machine.

Apply changes at an idle turn boundary. Keep the last working preference
until the new configuration is verified. If it is refused, say why and keep
the current setting. If a previously verified size later becomes unavailable,
show the effective smaller ceiling for subsequent turns. Preserve the
player's draft and required evidence; if that evidence cannot fit, pause the
turn with a recoverable explanation instead of silently truncating it. Changing
the application ceiling also requires compatible prompt accounting, worker
request/reply limits, memory fitting, and provenance; it is not a UI-only knob.

The later [larger-context implementation](VERIFIED_DIALOGUE_SETUP.md) keeps
Auto at 4K and allows Manual requests through 32K. Higher requests must
pass a live, progressively longer inference probe before they can be saved;
the 32K allocation shown above was not enough to qualify that size.
