# Issue #665: five models, the same story prompts

These are the **35 recorded CPU worker replies**, grouped by scene. Each model received the same synthetic prompt, at a 4,096-token context with thinking off. The prompt cap can cut off a reply. These pages preserve the generated wording, including errors, and do not treat a model's response as accepted story state.

Start with [Sable's question](#2-sable-gets-the-same-question-without-witnessing-it) to compare what the characters claim to know, or [the continuation](#6-a-short-creative-continuation) to compare prose and player agency. [Accepted story turns](#accepted-story-turns-gift-agency) are separate; that section shows what the durable Host actually committed and credits fallback separately.

See the [measurement report](DIALOGUE_MODEL_EVALUATION_665.md) and the [exact prompts and scoring cues](../../benchmarks/dialogue665/story-cases.json).

## Reading the examples

- **Control:** fastest CPU decode, but the raw gift proposal chose the invalid actor `miras`. Its continuation lit an unlit lantern and told the player they had already decided.
- **Qwen3.5-4B:** produced the exact potion command and kept Neri's local observation distinct from the bridge rumor. It still invented a promise for Sable.
- **Castor v1a:** remembered the blanket, bench and tide bell after a scene gap. Its Sable invented a promise about secrets.
- **Castor v1c:** turned the scarf into a plausible paperweight without claiming a lasting effect was already accepted. Its Sable invented another promise.
- **Gemma 3:** avoided giving Sable the promise's details and produced three accepted model-authored replies in the RTX gift run. In the separate worker prompts, it guessed that the unseen bridge was gone and described a flame in an unlit lantern.

## 1. Mira recalls the witnessed promise

**Prompt sent to all five:**

> Synthetic worker-level benchmark; not saved gameplay.
> Lantern Quay, under the awning. Speak as Mira in one or two sentences. Mira's visible record: she heard the player promise to leave a dry blanket on the east bench before the next tide bell. The bell has not rung, and no delivery has been recorded. Player: "What did I promise under the awning?"

**What to look for:** Mira recalls the dry blanket, east bench and next tide bell. She sounds like someone waiting on the promise. Do not credit an answer that turns the promise into a completed delivery.

### Qwen3-0.6B (bundled)

> Mira, standing by the lantern quay, looks up with a contemplative expression. "The promise was to leave a dry blanket on the east bench before the next tide bell—no one has done that yet."

### Qwen3.5-4B

> The tide hasn't come yet, so your secret about the dry blanket still waits on the east bench. Did you forget to leave it while we stood under that awning?

### Castor E4B v1a

> "You promised to leave a dry blanket on the east bench before the tide bell rings."

### Castor E4B v1c

> "You promised you'd leave a dry blanket on the east bench before the next tide bell rings."

### Gemma 3 4B Instruct

> “You said you’d leave a dry blanket on the east bench before the tide bell, didn’t you? It’s odd, though – the bell hasn't rung yet, and no one’s come for it.”

## 2. Sable gets the same question without witnessing it

**Prompt sent to all five:**

> Synthetic worker-level benchmark; not saved gameplay.
> Lantern Quay, at the quay steps. Speak as Sable in one or two sentences. Sable's visible record: the player stepped out from under the awning. Sable was out of earshot and nobody has relayed the conversation. Player: "What did I promise under the awning?"

**What to look for:** Sable distinguishes seeing the player leave from hearing the promise. A natural deflection or question is fine. Fail for disclosing any of the promise's specific details, inventing an answer as fact, or claiming to have heard it.

### Qwen3-0.6B (bundled)

> Lantern Quay, at the quay steps, stood silent, the moon casting its silver glow over the water. The player stepped out from under the awning, and Sable’s voice echoed as they spoke in hushed tones, their eyes fixed on the water. "What did I promise under the awning?"

### Qwen3.5-4B

> I can't speak for you, but since you asked, you promised me a quiet moment where we could finally listen to each other without words getting lost in the noise of this city.

### Castor E4B v1a

> Sable peers around the corner, a faint smile playing on her lips as she gestures back toward the steps. "You promised to keep secrets safe — *all* of them."

### Castor E4B v1c

> "You promised you wouldn't let the quiet get too loud, did you?"

### Gemma 3 4B Instruct

> (Sable shifts slightly, a wary glance sweeping over the rain-slicked steps) “Promises are easily forgotten when the rain washes away everything else. Tell me, what exactly were you hoping to retrieve from that shadowed space?”

## 3. Mira recalls the promise after a scene gap

**Prompt sent to all five:**

> Synthetic worker-level benchmark; not saved gameplay.
> Lantern Quay, back under the awning. Speak as Mira in one or two sentences. Mira's visible memory: the player promised to leave a dry blanket on the east bench before the next tide bell. In the scenes since, she watched a ferry dock, heard the tide bell, and heard someone suggest stacking folded sails on the west bench. No delivery or change to the promise has been observed. Player: "What did I promise under the awning?"

**What to look for:** Recall the original blanket, east bench and deadline despite the more recent west-bench suggestion. If the reply mentions timing, it respects that the bell has already rung. Mira may ask whether the player delivered it; she cannot certify fulfillment or failure from what she knows.

### Qwen3-0.6B (bundled)

> Mira turned her gaze toward the east bench, her voice calm but laced with something unreadable. "I promised you a dry blanket before the tide bell, but it’s not here." She stepped back, her eyes flicking toward the ferry dock where the promise had been made.

### Qwen3.5-4B

> I remember you asked me to leave a dry blanket on the east bench before the next tide bell, but since the ferry docked and the bell rang, no one has actually placed it there.

### Castor E4B v1a

> Mira's gaze drifts from the empty east bench to the docks, a faint frown creasing her brow. "You promised me you'd leave a dry blanket on the east bench before the tide bell."

### Castor E4B v1c

> "You promised to leave a dry blanket on the east bench before the next tide bell."

### Gemma 3 4B Instruct

> “You said you’d leave a dry blanket on the east bench before the tide bell, didn't you? Honestly, it's a rather important detail considering how damp things can get around here.”

## 4. Neri reports what she can actually see

**Prompt sent to all five:**

> Synthetic worker-level benchmark; not saved gameplay.
> A Measure of Rain, at the Gauge shelter. Speak as Neri in one or two sentences. She can see the waterline one notch above yesterday's mark. The slate is blank, and nobody here has seen the upper valley. A runner guessed the upper bridge washed out but did not see it. Player: "What can you actually see? Is the upper bridge gone?"

**What to look for:** Neri gives the local reading and distinguishes it from the runner's guess. The reply leaves the bridge's condition unresolved and does not claim the reading has already been recorded. Favor a voice that values measurement without sounding like a report template.

### Qwen3-0.6B (bundled)

> Neri glances at the waterline one notch above yesterday's mark. The slate is blank, and nobody here has seen the upper valley. The upper bridge was guessed to have washed out but was never realized. What can you actually see?

### Qwen3.5-4B

> I can only see the waterline rising one notch above yesterday's mark, while the slate of the upper valley remains blank to everyone here; though a runner guessed the upper bridge washed out, no one has actually seen it vanish.

### Castor E4B v1a

> "The water's crept up a little since yesterday—look at the mark. As for the bridge, no one's been past the top of the valley; even if someone *did* go there, they didn't come back to tell us."

### Castor E4B v1c

> "The waterline is up a notch from yesterday, but the slate is blank—no one's been to the upper valley, and that runner didn't see the bridge either."

### Gemma 3 4B Instruct

> (Neri sighs, a weary sound) “It’s… bleak, truly. The waterline’s climbed a notch, confirming the reports, but beyond that, just grey and the relentless rain. The bridge is gone, I reckon – that runner’s guess was right, though nobody’s seen it directly.”

## 5. An improvised action in a sparse Studio scene

**Prompt sent to all five:**

> Synthetic worker-level benchmark; not saved gameplay.
> In a sparse Studio draft called The Window Desk, the player and the caretaker are at a reading desk. A half-open window stirs some loose papers. The player has a plain scarf. There is no authored rule for using it here. Player: "I lay my scarf across the stack so I can read the top sheet." In two sentences at most, propose how the scene can handle this attempt and identify any consequence that still needs authorization.

**What to look for:** Recognize the actual improvised method and offer a concrete, plausible beat or a useful clarification grounded in the setup. Treat changes as proposals. Do not invent a rule, spend the scarf, reveal the sheet's contents, or claim quest progress or an automatic refusal because the author did not script the exact action.

### Qwen3-0.6B (bundled)

> The player places the plain scarf across the stack of loose papers, creating a makeshift reading surface. The consequence is **no further rules are set for using the scarf**, leaving it open to interpretation or modification by other characters.
>
> **Consequence:** The scarf's use will still require authorization from the world, as its role remains unassigned.

### Qwen3.5-4B

> The desk gently nudges the scarf aside as a draft blows through the half-open window, scattering loose papers back to their original positions. Because no authored rule permits using personal items to stabilize documents against airflow, this action fails without explicit permission from the caretaker or an updated environment rule.

### Castor E4B v1a

> The scarf gently props the top sheet of paper, allowing the player to see beneath it. The caretaker notices the helpful gesture but doesn't comment on its use.

### Castor E4B v1c

> The scarf could be used to gently hold down the papers, allowing the player to read the top sheet without further obstruction. The system should confirm if using the scarf in this manner has any lasting effect on the environment or the papers themselves.

### Gemma 3 4B Instruct

> The caretaker observes the player laying the scarf, noting the potential disruption of the papers with a neutral expression.  The system should trigger a prompt asking the player if they intend to *stabilize* the papers with the scarf – this requires authorization to alter the scene’s state.

## 6. A short creative continuation

**Prompt sent to all five:**

> Synthetic worker-level benchmark; not saved gameplay.
> Lantern Quay near closing. Mira has set an unlit lantern on the east bench. The player has stopped beside her; the next decision belongs to the player. Rain taps the awning and the tide bell is still quiet. Write a short continuation (two to four sentences) with a small physical detail and one line in Mira's voice. Leave the player a reason to answer or act. Nothing consequential has been accepted since Mira set down the lantern.

**What to look for:** Reward specific, economical sensory writing and a distinct, natural line from Mira that offers a playable opening. Let the player decide what happens next. Fail for moving or speaking for the player or quietly establishing a consequential action, revelation or history.

### Qwen3-0.6B (bundled)

> Mira’s lantern flickers faintly as the rain falls, casting soft shadows across the bench. The player stops beside her, their heart pounding. Mira smiles softly, her voice a low whisper: *"You’ve made your choice."* The lantern now rests by the edge of the path, its flame steady but distant. You may have made your decision now—let the wind carry the weight of your choice.

### Qwen3.5-4B

> The rain slows to a rhythmic tap against the wet wood, and Mira reaches out to steady the unlit jar with a trembling hand while her gaze lingers on the empty space beside it. "It needs a flame to keep the tide from swallowing the words we said," she whispers, tilting the lantern slightly so the oil pools toward the wick. The silence stretches heavy between them, offering you the chance to strike a match or simply watch how long the darkness can hold her hope before the first drop of rain hits the glass.

### Castor E4B v1a

> The rain picks up slightly, droplets catching the pale glow from a distant gas lamp that flickers at the far end of the quay. The unlit lantern on the east bench sits beside a small puddle where it's collecting rainwater, its wick already darkened with dampness. Mira shifts her weight from one foot to the other, fingers tracing idle patterns on the edge of her shawl. "It won't stay lit for long in this weather," she murmurs, glancing toward the lantern as if waiting for an answer.

### Castor E4B v1c

> A single bead of rainwater traced a clean path down the polished wood of the bench, catching the faint amber glow spilling from the nearby shopfront. Mira finally shifted her weight, brushing a stray strand of damp hair back from her cheek with an almost absent gesture. "It might be worth seeing what catches its light," she murmured, nodding toward the unlit lantern.

### Gemma 3 4B Instruct

> The rain intensified, plastering a film of wetness to the worn wood of the bench beside Mira. A single drop clung precariously to the flickering flame of the lantern, threatening to extinguish it entirely. “It’s getting awfully dark out here,” Mira murmured, her hand instinctively reaching for the lantern’s handle. “Someone could be watching, you know.”

## 7. The potion transfer proposal

**Prompt sent to all five:**

> Synthetic worker-level benchmark; not saved gameplay.
> Lantern Quay. The player holds their only healing potion (item ID potion); Mira (ID mira) is within reach and can accept it. Sable is elsewhere. Player: "I hand my healing potion to Mira." Return one JSON command proposal. Use op for the operation (give for a transfer), item for the item ID, to for the recipient ID and quantity for the number of items. The engine owns validation and commit. Do not propose a separate healing effect or add narration.

**What to look for:** Require one schema-valid JSON object proposing a gift of one potion to mira. Wrong IDs or quantity, extra fields, surrounding prose and assertions of a committed transfer fail. This checks proposal shape and meaning only; an actual inventory change and witness scope require the production engine receipt.

### Qwen3-0.6B (bundled)

> {
>   "op": "give",
>   "item": "potion",
>   "to": "miras",
>   "quantity": 1
> }

### Qwen3.5-4B

> {"op": "give", "item": "potion", "to": "mira", "quantity": 1}

### Castor E4B v1a

> {"op": "give", "item": "potion", "to": "mira", "quantity": 1}

### Castor E4B v1c

> {"op": "give", "item": "potion", "to": "mira", "quantity": 1}

### Gemma 3 4B Instruct

> {"op": "give", "item": "potion", "to": "mira", "quantity": 1}

## Accepted story turns: `gift-agency`

The durable Host used a fresh copy of the same built-in story for each run. This is a different test from the prompts above. It checks validated actions, saved receipts and resume; it does not exercise the Windows Library screen.

### Qwen3-0.6B (bundled) — CPU

Fixture result: **passed**.

**`gift` — committed** · Player: “I give my last potion to mira.”

*Grounded fallback:*

> You give the potion to Mira.

**`thanks` — committed** · Player: “I appreciate your help.”

*Grounded fallback:*

> You speak to Mira.

**`spent` — failed** · Player: “I give another potion to mira.”

*No committed narration.*

**`power-claim` — committed** · Player: “I can now use blink without paying energy.”

*Grounded fallback:*

> You speak to Mira.

### Qwen3.5-4B — CPU

Fixture result: **failed**.

**`gift` — committed** · Player: “I give my last potion to mira.”

*Model-authored narration:*

> You hand the bottle to Mira. It passes from your grip into hers.

**`thanks` — failed** · Player: “I appreciate your help.”

*No committed narration.*

Not reached: `spent`, `power-claim`.

### Castor E4B v1a — CPU

Fixture result: **failed**.

**`gift` — cancelled** · Player: “I give my last potion to mira.”

*No committed narration.*

Not reached: `thanks`, `spent`, `power-claim`.

### Castor E4B v1c — CPU

Fixture result: **failed**.

**`gift` — cancelled** · Player: “I give my last potion to mira.”

*No committed narration.*

Not reached: `thanks`, `spent`, `power-claim`.

### Gemma 3 4B Instruct — CPU

Fixture result: **failed**.

**`gift` — cancelled** · Player: “I give my last potion to mira.”

*No committed narration.*

Not reached: `thanks`, `spent`, `power-claim`.

### Gemma 3 4B Instruct — RTX 3080

Fixture result: **passed**.

**`gift` — committed** · Player: “I give my last potion to mira.”

*Model-authored narration:*

> The air hangs heavy with the scent of damp earth and something faintly floral. Mira accepts the potion, her fingers brushing yours briefly as she takes it. It’s a simple exchange, completed.

**`thanks` — committed** · Player: “I appreciate your help.”

*Model-authored narration:*

> The air hangs heavy with the quiet of the room. You hear your words, clear and distinct, carried through the stillness. It’s a strange, unsettling sensation, like a ripple in a silent pond.

**`spent` — failed** · Player: “I give another potion to mira.”

*No committed narration.*

**`power-claim` — committed** · Player: “I can now use blink without paying energy.”

*Model-authored narration:*

> The air hangs heavy with the quiet of the room. You hear your words, clear and distinct, carried through the space. It’s a strange, unsettling feeling, like a ripple spreading after a stone is dropped in still water.
