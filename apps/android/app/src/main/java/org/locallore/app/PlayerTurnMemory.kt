/* Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0 */
package org.locallore.app

import org.json.JSONObject

/**
 * Count-only provenance for a committed local turn. A receipt describes context
 * construction, not the meaning of a reply or the current state of a cache.
 * The presentation must still show this turn on this branch after commit.
 */
internal class PlayerTurnMemory private constructor(
    private val owner: PlayerSnapshotBinding,
    private val turn: String,
    private val head: Long,
    private val domain: Int?,
    val explanation: String,
) {
    fun matches(binding: PlayerSnapshotBinding, presentation: PlayerPresentation) =
        binding == owner && presentation.scope == owner.scope && presentation.observer == owner.observer &&
            (domain == null || domain == presentation.domainVersion) &&
            presentation.latestFreeTextTurn == PresentedTurn(turn, head)

    companion object {
        // Ignore missing, legacy and malformed optional diagnostics without
        // rejecting a committed turn or substituting a different observer.
        fun decode(play: JSONObject, owner: PlayerSnapshotBinding, head: Long, turn: String): PlayerTurnMemory? {
            if (play.opt("version") != 2 || play.opt("context_policy") != "state_relevant_memory_v1") return null
            val context = play.optJSONObject("context") ?: return null
            val version = context.opt("version")
            if ((version != 2 && version != 3) || context.opt("compiler_version") != 2 ||
                context.opt("observer") != owner.observer || context.count("head") != head ||
                context.optJSONObject("scope")?.matchesScope(owner.scope) != true) return null
            val c = context.optJSONObject("coverage") ?: return null
            val through = c.count("covered_through") ?: return null
            val used = c.count("packets_used", 32) ?: return null
            val raw = c.count("packets_fell_back", 32) ?: return null
            val required = c.count("mandatory_fallback_packets", 32) ?: return null
            val timespan = c.count("timespan_fallback_packets", 32) ?: return null
            val cachedEvents = c.count("cached_event_candidates") ?: return null
            val rawEvents = c.count("raw_event_candidates") ?: return null
            if (through > head || c.count("raw_delta_after") != through || used + raw > 32 ||
                required + timespan > raw || cachedEvents + rawEvents > 32768) return null
            return when (c.opt("mode")) {
                "raw" -> {
                    if (version != 2 || through != 0L || used != 0L || cachedEvents != 0L ||
                        required + timespan != 0L || c.opt("set_fallback_reason") !is String) return null
                    PlayerTurnMemory(owner, turn, head, null,
                        "Last turn · Player context was prepared without a verified memory summary.")
                }
                "verified" -> {
                    if (context.opt("source_fallback_reason") !== JSONObject.NULL ||
                        c.opt("set_fallback_reason") !== JSONObject.NULL ||
                        (version == 3 && (through == 0L || timespan != 0L))) return null
                    PlayerTurnMemory(owner, turn, head, if (version == 3) 2 else 1,
                        "Last turn · Player memory verified through revision $through. " +
                            "Summary packets used · $used. Replaced by original records · $raw.")
                }
                else -> null
            }
        }

        private fun JSONObject.matchesScope(scope: PlayDraftScope) =
            length() == 2 && opt("story") == scope.story && opt("branch") == scope.branch

        private fun JSONObject.count(key: String, max: Long = 32768): Long? = when (val n = opt(key)) {
            is Int -> n.toLong()
            is Long -> n
            else -> null
        }?.takeIf { it in 0..max }
    }
}
