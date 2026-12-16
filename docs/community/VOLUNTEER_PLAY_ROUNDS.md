# Volunteer play rounds and follow-up

Use the [blank first-play check-in](FIRST_PLAY_CHECK_IN.md) for M13.16. The existing participant coordination pause on [#562](https://github.com/OptimumAF/LocalLore/issues/562#issuecomment-7391445417) applies. The [restricted build handoff](https://github.com/OptimumAF/LocalLore/issues/731) and an owner-approved private reply channel must be ready before an operator invites anyone. This guide can be rehearsed with fictional records before then.

## Private handoff and records

Name the owner or delegated coordinator who can read responses in the private handoff. Offer the blank check-in as an optional reply in that same approved private channel. Ask separately before observing a session. Default to written notes with no recordings or attachments. Keep the channel details, responses, codes, consent records and any link between channels in access-restricted project-controlled storage, outside the game and repository.

Collect only the candidate build, channel, optional arbitrary code, local dates or day offsets, whether the action received an in-story reply, how it was confirmed, any help, and a brief volunteered product observation. Record permission for a single follow-up separately from permission to quote or share media. Obtain permission for exact excerpts or media and their audience separately. Share only general product friction and a proposed change in public project issues.

If a participant withdraws, remove their responses, consent and code links from project-controlled copies, cancel any planned follow-up and exclude the person from future summaries. Delete the same raw records within 30 days of the first feedback or observation, even if the participant stays in the round. Anonymous notes about a reproducible product defect can be retained without the correspondence or roster.

## Count confirmed play and returns

1. Count one person only after their own action receives an in-story reply. Label it **observed** if the operator saw it with consent and **self-reported** if the participant reported it. Record assistance separately. Exclude the owner, project operators, automated sessions, repeat installations and downloads without confirmed play.
2. Use the optional code or a privately confirmed same-person link to deduplicate across channels. Count the earliest confirmed first play once. If two sources confirm the same first play, keep the observed classification. If a report may repeat an existing person and cannot be resolved without collecting more information, leave it uncounted and record the uncertainty. A skipped check-in gives no count by itself.
3. Use each participant’s calendar dates. Their first reply is day zero. Count a return only after another chosen action on a later day through day seven, before a reminder and outside coached or scheduled sessions. Day eight and same-day play fall outside that return window. Retain whether a return was observed or self-reported.
4. Keep the window open through day seven. When permission was given, ask once after day seven whether a qualifying return happened and what made the player continue or stop. A complete window with an explicit report of no qualifying return is **no return**. A complete window without a clear answer is **unknown**. Wait for **incomplete** windows before evaluating them. A qualifying return can be recorded early, with its window still marked incomplete until day seven ends.

Each week, review new confirmed players by source, help needed, completed windows, voluntary returns, no returns, unknowns, incomplete windows and independent creator handoffs in private. Keep download and reach counts separate from play. Compare return counts on complete windows and show unknown coverage alongside them. Do not rank channels with incomplete evidence.

## Fictional decision examples

| Fictional observation | What to do next |
| --- | --- |
| Twelve downloads, two confirmed first plays and three reports of getting stuck at extraction | Check the extraction and first-launch steps for the exact build. Send a fictional reproduction to the install owner, then repeat on a clean profile. Use confirmed first replies to measure play. |
| Five complete windows, no verified returns, four unanswered follow-ups | The four outcomes remain unknown. Inspect consented feedback on where people stopped and improve the next permitted check-in before changing a story based on the return count. |
| Four complete, answered windows with zero returns; three people independently report that Library did not make it clear which decision was waiting | Reproduce one resume problem and improve it before widening promotion. Compare the same journey with fresh consenting participants on the next build. |
| A scheduled restart restores a decision, and another volunteer reports a separate unprompted day-seven turn | Record persistence as a scheduled check. Count the distinct unprompted later action as a return. Review whether the player can explain the consequence and identify a witness. |
| An unfamiliar reader starts a writer’s exported opening without help and can explain a choice | Record the independent creator-to-reader handoff with consent. Route any import friction to the creator or package owner and keep the private campaign out of the report. |

When the owner resumes private coordination, begin with individual opt-in play. After the public distribution gate is cleared, a River challenge and a separate local-model demonstration need approval from the chosen community before outreach. Writers and returning players can choose whether to share a title’s opening. Agree on any media or excerpts separately. Record one follow-up observation and the next change or reason to hold before drawing conclusions.

Run the fictional counting cases from the repository root with `python -B scripts/tests/test_voluntary_check_in.py`. The weekly fixture expects four confirmed people. The complete windows include one return, one explicit no return and one unknown. The fourth window is incomplete. The tests run locally with fictional day offsets and participant keys.
