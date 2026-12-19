/* Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0 */
package org.locallore.app

import java.math.BigInteger
import java.util.Collections
import org.json.JSONArray
import org.json.JSONObject

/** Presentation only. Native accepted history owns intent, eligibility and ancestor lineage. */
internal data class PlayerPresentation(
    val domainVersion: Int,
    val scope: PlayDraftScope,
    val revision: Long,
    val observer: String,
    val rules: String,
    val hasPotion: Boolean,
    val messages: List<SceneMessage>,
    val inventory: List<PlayerInventoryItem>,
    val playerProfile: PlayerSelfProfile,
    val latestFreeTextTurn: PresentedTurn?,
)

internal data class PresentedTurn(val turn: String, val inputHead: Long)

internal object PlayerPresentationWire {
    private val identifier = Regex("[A-Za-z0-9_-]{1,64}")
    private val unsignedDecimal = Regex("0|[1-9][0-9]{0,19}")
    private const val MAX_BYTES = 65536
    // JNI already bounds the original raw reply. Android slash escaping can
    // enlarge the same admitted object; this is an allocation bound only.
    private const val MAX_REENCODED_BYTES = 262144

    fun command(session: String, scope: PlayDraftScope, revision: Long): JSONObject {
        require(localUtf8(session).size in 1..128 && revision >= 0)
        require(identifier.matches(scope.story) && identifier.matches(scope.branch))
        return JSONObject().put("op", "play_presentation_v2").put("session", session)
            .put("scope", JSONObject().put("story", scope.story).put("branch", scope.branch))
            .put("expected_revision", revision)
    }

    fun decode(data: JSONObject, expectedScope: PlayDraftScope, expectedRevision: Long): PlayerPresentation = try {
        require(expectedRevision >= 0 && localUtf8(data.toString()).size <= MAX_REENCODED_BYTES)
        data.fields("version", "domain_version", "scope", "revision", "rules", "player", "inventory", "turns", "window")
        require(data.integer("version") == 2L)
        val domain = data.integer("domain_version").also { require(it in 1..2) }.toInt()
        val selectedScope = scope(data.getJSONObject("scope"))
        require(selectedScope == expectedScope && data.integer("revision") == expectedRevision)
        val rules = data.text("rules").also { require(it in setOf("fantasy_v1", "narrative_v1")) }
        val player = data.getJSONObject("player").also { it.fields("observer", "self_state") }
        val observer = player.id("observer")
        val playerProfile = actor(player.getJSONObject("self_state"), observer)
        val inventory = data.getJSONObject("inventory")
        val inventoryItems = mutableListOf<PlayerInventoryItem>()
        for (key in inventory.keys().asSequence()) {
            require(identifier.matches(key))
            val item = inventory.getJSONObject(key).also { it.fields("owner", "quantity", "return_to", "healing") }
            require(item.id("owner") == observer)
            val quantity = item.unsigned16("quantity")
            val returnTo = if (item.isNull("return_to")) null else item.id("return_to")
            item.boolean("healing")
            inventoryItems += PlayerInventoryItem(key, quantity.toInt(), returnTo)
        }
        val window = data.getJSONObject("window").also { it.fields("total", "start", "end") }
        val total = window.integer("total").also { require(it in 0..4096) }
        val start = window.integer("start")
        require(window.integer("end") == total && start == maxOf(0, total - 20))
        val turns = data.getJSONArray("turns")
        require(turns.length().toLong() == total - start)
        val messages = mutableListOf<SceneMessage>()
        val identities = mutableSetOf<Pair<PlayDraftScope, String>>()
        val allEvents = mutableSetOf<Long>()
        var previous = 0L
        var latest: PresentedTurn? = null
        for (index in 0 until turns.length()) {
            val turn = turns.getJSONObject(index)
            val base = arrayOf("original_scope", "turn", "event_ids", "intent", "narration")
            if (turn.has("witnessed_answer")) turn.fields(*base, "witnessed_answer") else turn.fields(*base)
            val original = scope(turn.getJSONObject("original_scope"))
            require(original.story == selectedScope.story)
            val turnId = turn.id("turn")
            require(identities.add(original to turnId))
            val events = turn.getJSONArray("event_ids")
            require(events.length() > 0)
            for (i in 0 until events.length()) {
                val sequence = integer(events.get(i))
                require(sequence in 1..expectedRevision && sequence > previous && allEvents.add(sequence))
                previous = sequence
            }
            val input = turn.getJSONObject("intent")
            val message = intent(input, observer)
            val recall = if (turn.has("witnessed_answer")) {
                require(message.address != null)
                // The native lens binds recall to a named respondent or a single listener.
                require(message.address.requestedSpeaker != null ||
                    input.getJSONObject("value").getJSONArray("audience").length() == 1)
                turn.text("witnessed_answer").also { require(it.isNotBlank()) }
            } else null
            if (index == turns.length() - 1 && previous == expectedRevision &&
                original == selectedScope && input.text("kind") == "free_text")
                latest = PresentedTurn(turnId, integer(events.get(0)) - 1)
            val narration = turn.text("narration")
            val ordinal = start + index
            messages += SceneMessage(ordinal * 2 + 1, message.text, true, address = message.address)
            messages += SceneMessage(ordinal * 2 + 2, narration, false,
                witnessedRecall = recall?.takeUnless { it == narration })
        }
        PlayerPresentation(domain, selectedScope, expectedRevision, observer, rules, inventory.has("potion"),
            Collections.unmodifiableList(ArrayList(messages)),
            Collections.unmodifiableList(ArrayList(inventoryItems.sortedBy { it.id })), playerProfile, latest)
    } catch (failure: WorkspaceFailure) { throw failure }
    catch (_: Exception) { throw WorkspaceFailure("Malformed") }

    private fun actor(value: JSONObject, observer: String): PlayerSelfProfile {
        value.fields("name", "location", "alive", "energy", "abilities", "attributes", "injuries", "affiliations", "goals")
        val name = value.text("name")
        val location = value.text("location")
        val alive = value.boolean("alive")
        val energy = value.unsigned16("energy").toInt()
        val abilities = value.getJSONObject("abilities")
        val abilityRows = abilities.keys().asSequence().map { key ->
            require(identifier.matches(key))
            PlayerAbility(key, abilities.unsigned16(key).toInt())
        }.sortedBy { it.id }.toList()
        val attributes = value.getJSONObject("attributes")
        val attributeRows = attributes.keys().asSequence().map { key ->
            localUtf8(key)
            val number = attributes.integer(key).also { require(it in -32768..32767) }
            PlayerAttribute(key, number.toInt())
        }.sortedBy { it.name }.toList()
        return PlayerSelfProfile(observer, name, location, alive, energy, abilityRows, attributeRows,
            strings(value.getJSONArray("injuries"), ids = false),
            strings(value.getJSONArray("affiliations"), ids = false),
            strings(value.getJSONArray("goals"), ids = false)).detachedCopy()
    }

    private data class PresentedInput(val text: String, val address: MessageAddress? = null)

    private fun intent(value: JSONObject, observer: String): PresentedInput {
        value.fields("kind", "value")
        return when (value.text("kind")) {
            "actions" -> value.getJSONArray("value").let { actions ->
                require(actions.length() in 1..8)
                for (i in 0 until actions.length()) action(actions.getJSONObject(i))
                // The presentation DTO carries these u64s as lossless strings. Render the
                // original numeric Action JSON from a copy; never mutate the native frame.
                val rendered = JSONArray(actions.toString())
                for (i in 0 until rendered.length()) {
                    val command = rendered.getJSONObject(i)
                    when (command.text("op")) {
                        "promise" -> command.put("deadline", command.unsigned64("deadline"))
                        "believe" -> command.put("claim_event", command.unsigned64("claim_event", positive = true))
                    }
                }
                PresentedInput(rendered.toString())
            }
            "dialogue", "group_dialogue" -> dialogue(value.getJSONObject("value"),
                value.text("kind") == "group_dialogue", observer)
            "free_text" -> value.getJSONObject("value").let {
                it.fields("kind", "text"); require(it.text("kind") in setOf("action", "dialogue"))
                PresentedInput(it.text("text", 2048))
            }
            else -> error("Unknown accepted intent")
        }
    }

    private fun dialogue(value: JSONObject, group: Boolean, observer: String): PresentedInput {
        val keys = mutableListOf("text", "audience")
        if (group) keys += "speaker"
        if (value.has("interpretation")) keys += "interpretation"
        value.fields(*keys.toTypedArray())
        val audience = strings(value.getJSONArray("audience"), ids = true)
        require(audience.isNotEmpty())
        val speaker = if (group) value.id("speaker").also {
            require(audience.size in 2..6 && it in audience && observer !in audience)
        } else null
        val resolved = value.text("text", 2048)
        // Match Intent::original_input. Never substitute a model interpretation or
        // model profile for the player's own words in an inherited conversation.
        val text = if (value.has("interpretation")) value.getJSONObject("interpretation").let {
            if (it.has("model_profile")) {
                it.fields("original", "label", "model_profile")
                require(it.text("model_profile", 64).matches(Regex("[a-zA-Z0-9._-]+")))
            } else it.fields("original", "label")
            val label = it.text("label", 640)
            require(label.isNotBlank() && label.codePointCount(0, label.length) <= 160 && label.none(Char::isISOControl))
            it.text("original", 2048).also { original ->
                require(original.isNotBlank() && original.none { ch -> ch.isISOControl() && ch != '\n' && ch != '\t' })
            }
        } else resolved
        return PresentedInput(text, MessageAddress(audience.joinToString(", "), speaker))
    }

    /** Closed existing Command shapes; no availability, cost or world-state rules are executed. */
    private fun action(value: JSONObject) {
        when (value.text("op")) {
            "give" -> { value.fields("op", "item", "to", "quantity"); value.id("item"); value.id("to"); value.unsigned16("quantity") }
            "consume" -> { value.fields("op", "item"); value.id("item") }
            "use_ability", "learn" -> { value.fields("op", "ability"); value.id("ability") }
            "move" -> { value.fields("op", "to"); value.text("to") }
            "say" -> { value.fields("op", "text", "audience"); value.text("text", 2048); strings(value.getJSONArray("audience"), ids = true) }
            "believe" -> { value.fields("op", "claim_event"); value.unsigned64("claim_event", positive = true) }
            "discover" -> { value.fields("op", "fact"); value.id("fact") }
            "promise" -> {
                value.fields("op", "id", "to", "terms", "deadline", "return_item")
                value.id("id"); value.id("to"); value.text("terms", 2048); value.unsigned64("deadline")
                if (!value.isNull("return_item")) value.id("return_item")
            }
            "complete_promise" -> { value.fields("op", "id"); value.id("id") }
            "wait" -> { value.fields("op", "ticks"); value.unsigned16("ticks") }
            else -> error("Unknown accepted command")
        }
    }

    private fun scope(value: JSONObject): PlayDraftScope {
        value.fields("story", "branch")
        return PlayDraftScope(value.id("story"), value.id("branch"))
    }
    private fun strings(values: JSONArray, ids: Boolean): List<String> {
        val seen = mutableSetOf<String>()
        val result = mutableListOf<String>()
        for (index in 0 until values.length()) {
            val text = values.get(index) as String
            localUtf8(text)
            require(seen.add(text) && (!ids || identifier.matches(text)))
            result += text
        }
        return result
    }
    private fun JSONObject.fields(vararg keys: String) = require(this.keys().asSequence().toSet() == keys.toSet())
    private fun JSONObject.text(key: String, cap: Int = MAX_BYTES): String = (get(key) as String).also {
        require(localUtf8(it).size <= cap)
    }
    private fun JSONObject.id(key: String): String = text(key, 64).also { require(identifier.matches(it)) }
    private fun JSONObject.boolean(key: String) = get(key) as Boolean
    private fun JSONObject.integer(key: String) = integer(get(key))
    private fun JSONObject.unsigned16(key: String) = integer(key).also { require(it in 0..65535) }
    private fun JSONObject.unsigned64(key: String, positive: Boolean = false): BigInteger {
        val digits = text(key, 20)
        require(unsignedDecimal.matches(digits) && (digits.length < 20 || digits <= "18446744073709551615"))
        require(!positive || digits != "0")
        return BigInteger(digits)
    }
    private fun integer(value: Any): Long {
        require(value is Int || value is Long)
        return (value as Number).toLong()
    }
}
