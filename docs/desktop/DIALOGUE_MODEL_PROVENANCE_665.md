# #665 dialogue model provenance

2026-12-04 · [#665](https://github.com/OptimumAF/LocalLore/issues/665) ·
D04.01 / D07.03 supporting audit at LocalLore `dc3abf93`. The four exact
weight references and repository template hashes match the ticket's
[artifact checkpoint](https://github.com/OptimumAF/LocalLore/issues/665#issuecomment-7427564951)
and [template checkpoint](https://github.com/OptimumAF/LocalLore/issues/665#issuecomment-7427684629).
This is the metadata and terms portion of the
[evaluation claim](https://github.com/OptimumAF/LocalLore/issues/665#issuecomment-7428915653).

**Disposition:** Qwen3.5-4B can advance to optional-pack evaluation, subject
to packaging and measured play gates. Gemma 3 is a user-supplied import
candidate only, with a worker compatibility gate and a separate terms review
before any distribution. Both Castor revisions are on hold for distribution;
consider them only as local, user-supplied evaluation inputs where the user
has established permission. Keep Qwen3-0.6B Q8_0 as the bundled control.
No first optional pack or hardware range is established by this audit.

## Exact text files

| Publisher and revision-pinned file | Repository revision | Exact bytes | Publisher LFS SHA-256 |
| --- | --- | ---: | --- |
| [ggml-org: `Qwen3.5-4B-Q4_K_M.gguf`](https://huggingface.co/ggml-org/Qwen3.5-4B-GGUF/blob/8d43d974efc48399cb58957ad49c8b26bf5a109c/Qwen3.5-4B-Q4_K_M.gguf) | `8d43d974efc48399cb58957ad49c8b26bf5a109c` | 3,032,091,584 | `217002fa8008ef4fc6d548353a3aebef055a96e6ff8e0e2c0953ef8254a89c14` |
| [BeaverAI: `Castor-E4B-v1a-Q4_K_M.gguf`](https://huggingface.co/BeaverAI/Castor-E4B-v1a-GGUF/blob/421d37144bc9682c89417efe59a4dd497c2fcf11/Castor-E4B-v1a-Q4_K_M.gguf) | `421d37144bc9682c89417efe59a4dd497c2fcf11` | 5,390,342,176 | `398542cc7faace872922ea6979396b3a76861efb8f8ced936af2dbcff458144d` |
| [BeaverAI: `Castor-E4B-v1c-Q4_K_M.gguf`](https://huggingface.co/BeaverAI/Castor-E4B-v1c-GGUF/blob/28f6ec66ac58a18eda94844da30857e702908673/Castor-E4B-v1c-Q4_K_M.gguf) | `28f6ec66ac58a18eda94844da30857e702908673` | 5,390,342,176 | `e345b2278c5208b67487fa207e2db7c8b8f55f33cb11548d6beb655f5d507f25` |
| [ggml-org: `gemma-3-4b-it-Q4_K_M.gguf`](https://huggingface.co/ggml-org/gemma-3-4b-it-GGUF/blob/d0976223747697cb51e056d85c532013931fe52e/gemma-3-4b-it-Q4_K_M.gguf) | `d0976223747697cb51e056d85c532013931fe52e` | 2,489,757,856 | `882e8d2db44dc554fb0ea5077cb7e4bc49e7342a1f0da57901c0802ea21a0863` |

For each pinned revision, Hugging Face `GET /api/models/{repo}/revision/{rev}`
returned the recorded SHA, and `GET /api/models/{repo}/tree/{rev}` returned
the exact filename, size and `lfs.oid`. All four linked `/blob/` pages and
their `/raw/` equivalents returned HTTP 200. The `/raw/` bodies were Git LFS
pointers, each matching the tree's `oid sha256` and `size`. These checks
fetched no weight bytes and did not verify a locally computed weight digest.
The text evaluations exclude multimodal projectors.

The [Ollama Gemma tag](https://ollama.com/library/gemma3:4b-it-q4_K_M) is a
different distribution: it lists 3.4 GB overall, a 2.5 GB model (`f06e91e18fc7`),
an 851 MB projector, and separate template, parameters and license blobs.
Its model digest prefix differs from the ggml-org file. Use the exact
2,489,757,856-byte ggml-org pin for this comparison; Ollama timings, tokenizer
or settings cannot be assigned to it.

## Model lineage, terms and notices

### Qwen3.5-4B: optional-pack candidate

- **Pretraining and post-training.** Qwen's [post-trained model card](https://huggingface.co/Qwen/Qwen3.5-4B/blob/851bf6e806efd8d0a36b00ddf55e13ccb7b8cd0a/README.md)
  declares `Qwen/Qwen3.5-4B-Base`. The reviewed [base LICENSE](https://huggingface.co/Qwen/Qwen3.5-4B-Base/blob/1001bb4d826a52d1f399e183466143f4da7b741b/LICENSE)
  and [post-trained LICENSE](https://huggingface.co/Qwen/Qwen3.5-4B/blob/851bf6e806efd8d0a36b00ddf55e13ccb7b8cd0a/LICENSE)
  are Apache-2.0; both carry `Copyright 2026 Alibaba Cloud`. The base ID is
  publisher-declared; the base revision cited here pins the license checked,
  rather than a claimed exact training input.
- **Conversion and quantization.** The [ggml-org card](https://huggingface.co/ggml-org/Qwen3.5-4B-GGUF/blob/8d43d974efc48399cb58957ad49c8b26bf5a109c/README.md)
  declares `apache-2.0` and `Qwen/Qwen3.5-4B`, and its [`.src_sha`](https://huggingface.co/ggml-org/Qwen3.5-4B-GGUF/raw/8d43d974efc48399cb58957ad49c8b26bf5a109c/.src_sha)
  binds `PRIMARY` to the exact post-trained revision above. The [conversion log](https://huggingface.co/ggml-org/Qwen3.5-4B-GGUF/raw/8d43d974efc48399cb58957ad49c8b26bf5a109c/convert.log)
  records `Q4_K_M` with `--pure` and Q8_0 overrides for `^output.weight`,
  `attn_` and `ssm_` at quantizer commit `81f21f4` (publisher-reported short
  hash). A nominal Q4_K_M label does not identify the same tensor mix.
- **Delivery gate.** Apache-2.0 §4 requires the license copy, prominent change
  notices on modified files, retention of applicable source-form notices if
  distributing derivative source, and readable applicable NOTICE attribution
  if supplied upstream. The inspected base, post-trained and quantized revision
  root trees contain no separate `NOTICE`. Preserve the upstream copyright and
  other applicable notices; document the GGUF conversion and quantization and
  any LocalLore modifications. Review the actual archive/depot's notices and
  approval through [#666](https://github.com/OptimumAF/LocalLore/issues/666)
  before delivering any copy.

### Castor E4B v1a and v1c: redistribution hold

The two pinned BeaverAI repositories show public GGUF pointers and
`.gitattributes` but no model card, base/fine-tune reference, `LICENSE`, or
`NOTICE` at either revision. Caliper's [v1a](https://caliperbench.com/m/castor-e4b-v1a/),
[v1a thinking](https://caliperbench.com/m/castor-e4b-v1a-thinking/) and
[v1c](https://caliperbench.com/m/castor-e4b-v1c/) pages link the publisher's
repositories and describe them as Gemma 4 E4B. This is a lineage lead; the
`gemma4` architecture, template header, Caliper label and
[Google Gemma 4 license](https://gemma.ai/resources/apache-2/) cannot show
which exact base, intermediate tune, merge, adapter or rights apply to
either BeaverAI artifact. The two revisions remain separate license checks
even though they have the same size and reported template hash.

Before reconsidering distribution, get BeaverAI's exact upstream and derived
model revisions, rights and terms for the fine-tune and GGUF, and any
attribution, restrictions and change notices for each file. A public file
listing does not furnish those permissions. Caliper's scores motivate
evaluation; they do not identify a byte-verified LocalLore run or establish
compatibility, quality or latency here.

### Gemma 3 4B Instruct: user-supplied import candidate

The [Google IT repository](https://huggingface.co/google/gemma-3-4b-it/tree/093f9f388b31de276ce2de164bdc2081324b9767)
declares [Google Gemma 3 4B PT](https://huggingface.co/google/gemma-3-4b-pt/tree/cc012e0a6d0787b4adcc0fa2c4da74402494554d)
as its base. Both are tagged `gemma` and gated on Hugging Face. The pinned
[ggml-org quantizer card](https://huggingface.co/ggml-org/gemma-3-4b-it-GGUF/raw/d0976223747697cb51e056d85c532013931fe52e/README.md)
declares the IT model and `gemma`; its tree does not identify the precise
Google input revision or include a separate `LICENSE` or `NOTICE`.
The Google revisions linked here are the lineage metadata inspected.

Gemma 3 is covered by the [Gemma Terms of Use](https://gemma.ai/resources/terms/#31-distribution-and-redistribution)
(current page marked April 1, 2026, and Appendix includes Gemma 3). For a
distribution, §3.1 requires enforceable §3.2 restrictions (including
the [Prohibited Use Policy](https://gemma.ai/resources/prohibited-use/)) and
notice to users, a copy of the agreement, prominent notices on modified
files, and a `Notice` text file for non-hosted distribution containing:

> Gemma is provided under and subject to the Gemma Terms of Use found at gemma.ai/resources/terms

This audit neither accepts terms on anyone's behalf nor qualifies a delivery
flow. Keep the model out of base and optional payloads pending a separate
owner review of applicable terms, notices and the Steam/standalone path.
Any evaluation uses a lawfully obtained local file subject to applicable
terms, and requires compatible worker evidence.

## Tokenizer, template and thinking

Template SHA-256 below is computed from the UTF-8 bytes of the decoded
`gguf.chat_template` value in the **revision API** without newline
normalization. The API describes the repository's GGUF metadata, so identical
hashes here do not establish identical embedded tokenizer tables or templates
in the exact Q4_K_M files. `BOS` and `EOS` below are published token strings
where exposed. The tensor mixes of Castor and Gemma 3 are unverified beyond
the publisher's Q4_K_M file designation.

| Candidate | Published tokenizer / prompt evidence | Template SHA-256 | Evaluation mode |
| --- | --- | --- | --- |
| Qwen3.5-4B (`qwen35`) | Conversion log for the quantizer input: `tokenizer.ggml.model=gpt2`, `tokenizer.ggml.pre=qwen35`, EOS `<\|im_end\|>` ID `248046`, padding ID `248044`, automatic BOS/EOS disabled. `<\|im_start\|>` / `<\|im_end\|>` role framing. The exact [source template](https://huggingface.co/Qwen/Qwen3.5-4B/raw/851bf6e806efd8d0a36b00ddf55e13ccb7b8cd0a/chat_template.jinja) hashes to the same value. | `a4aee8afcf2e0711942cf848899be66016f8d14a889ff9ede07bca099c28f715` | Explicit `enable_thinking=false` for the primary comparison: the template emits a closed empty `<think>` block; omitting the setting opens a thinking block. |
| Castor v1a (`gemma4`) | Published BOS `<bos>`, EOS `<eos>`; Gemma 4-style `<\|turn>` / `<turn\|>` role framing and `<\|channel>` / `<channel\|>` thought framing. Exact tokenizer family/preprocessor, token IDs and vocabulary remain to be read from the file. | `0a2c8073c878ab1da004bee933a998606537bbb62016310352c7285c3f01c5b5` | Explicit `enable_thinking=false` for the common lane; separately evaluate `true`, which inserts `<\|think\|>` into the initial system turn. Keep `preserve_thinking=false` and verify the parser excludes reasoning from the transcript. |
| Castor v1c (`gemma4`) | Same published token strings and template as v1a; identical vocabulary is unverified. | `0a2c8073c878ab1da004bee933a998606537bbb62016310352c7285c3f01c5b5` | Explicit `enable_thinking=false` for the prose comparison; no thinking-on result inferred from v1a. |
| Gemma 3 4B IT (`gemma3`) | Published BOS `<bos>`, EOS `<eos>`; template uses `<start_of_turn>` / `<end_of_turn>`, folds an initial system message into the first user turn, and expects alternating user/assistant roles. The gated Google tree lists `tokenizer.model`; actual GGUF tokenizer fields and IDs remain unverified. | `7de1c58e208eda46e9c7f86397df37ec49883aeece39fb961e0a6b24088dd3c4` | Thinking switch not applicable: the published template does not expose `enable_thinking`. Verify end-of-turn behavior with the exact loaded vocabulary. |

## Worker handoff

The pinned [control profile](../../native/llama-worker/profile-v1.json) uses
llama.cpp `620d2225cc436ab0b001e3200e590e3b286ef9ab`, a 4,096-token context
and thinking off. Its [architecture registry](https://github.com/ggml-org/llama.cpp/blob/620d2225cc436ab0b001e3200e590e3b286ef9ab/src/llama-arch.cpp)
names all three larger-model architectures; this only establishes source
recognition. The [worker generation path](../../native/llama-worker/generate.inc)
requires an explicit template with `enable_thinking` support, forces it
off, and disables tools. The published Gemma 3 template lacks the required
capability, so the unchanged worker is expected to reject generation with
`unsupported_template` if it loads that template. Castor v1a thinking-on is
also outside this path. A different local evaluation adapter may be useful
for triage; it must be identified separately from packaged-worker evidence.
The [Windows Vulkan report](WINDOWS_VULKAN.md) exercises the Qwen3-0.6B
control and cannot establish larger-model compatibility.

For each admitted local file, compute full SHA-256 and byte count, capture
`general.architecture`, file type/tensor quantization, `tokenizer.ggml.*`
(including pre-tokenizer, special token IDs, insert flags and end-of-generation
tokens), and hash the embedded template. Compare against the pins and capture
the actual worker/runtime and backend identities. Qualify the rendered
text-only prompt, stop behavior, unconstrained narration and structured
director output without tools. Keep reasoning out of the transcript and
measure v1a thinking-on time to useful visible text separately from v1a-off.
Use the same original starting saves, begin at 4,096 tokens where supported,
and preserve validator rejections, repairs and authored fallbacks separately
from model replies. This audit ran no imports, inference, latency or play
tests. Exact on-disk inspection, packaged play, resource measurements and
release decisions are still open.
