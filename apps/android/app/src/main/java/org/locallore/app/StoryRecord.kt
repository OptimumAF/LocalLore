/* Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0 */
package org.locallore.app

/** Display contracts only. Rust owns eligibility, values, provenance and canonical history. */
enum class StoryRecordSection(val wire: String, val label: String) {
    PROGRESSION("profiles", "Progression"),
    HISTORY("history", "History"),
    RELATIONSHIPS("relationships", "Relationships"),
    KNOWLEDGE("knowledge", "Knowledge"),
    PROMISES("promises", "Promises"),
}

enum class StoryRecordOrigin(val wire: String, val label: String) {
    CANONICAL_FIELD("canonical_field", "Canonical field"),
    CANONICAL_TRUTH("canonical_truth", "Known world fact"),
    RECORDED_STATEMENT("recorded_statement", "Recorded statement"),
    SUBJECTIVE_BELIEF("subjective_belief", "Belief · not established fact"),
    RECORDED_DISCOVERY("recorded_discovery", "Discovery"),
    RECORDED_OBSERVATION("recorded_observation", "Recorded observation"),
    RECORDED_MESSAGE("recorded_message", "Recorded message"),
    DERIVED_COMPARISON("derived_comparison", "Derived comparison"),
    KNOWN_AS_OBSERVED("known_as_observed", "Known as observed"),
    AUTHOR_CORRECTION("author_correction", "History correction"),
}

data class StoryRecordContext(val story: SavedStory, val revision: Long)
/** Native display values, never inferred from deadline, prose or the device clock. */
enum class StoryRecordPromiseStatus(val wire: String, val label: String) {
    OPEN("open", "Open"),
    OVERDUE("overdue", "Overdue"),
    FULFILLED("fulfilled", "Fulfilled"),
}

/** Fixed Query2 serialized-row searches, applied by Rust before counting/paging. */
enum class StoryRecordPromiseFilter(val label: String, val status: StoryRecordPromiseStatus?) {
    ALL("All", null),
    OPEN("Open", StoryRecordPromiseStatus.OPEN),
    OVERDUE("Overdue", StoryRecordPromiseStatus.OVERDUE),
    FULFILLED("Fulfilled", StoryRecordPromiseStatus.FULFILLED),
}

/** Existing native player-visible record types; observations are not current world truth. */
enum class StoryRecordKnowledgeFilter(val label: String, val origin: StoryRecordOrigin?) {
    ALL("All", null),
    OBSERVED("Known as observed", StoryRecordOrigin.KNOWN_AS_OBSERVED),
    STATEMENTS("Statements", StoryRecordOrigin.RECORDED_STATEMENT),
    BELIEFS("Beliefs", StoryRecordOrigin.SUBJECTIVE_BELIEF),
    DISCOVERIES("Discoveries", StoryRecordOrigin.RECORDED_DISCOVERY),
}

/** An eligible native relationship target ID, not an NPC name or profile grant. */
data class StoryRecordRelationshipTarget(val id: String)

data class StoryRecordQuery(
    val context: StoryRecordContext,
    val section: StoryRecordSection = StoryRecordSection.PROGRESSION,
    val search: String = "",
    val cursor: String? = null,
    val version: Int = 2,
    val promiseFilter: StoryRecordPromiseFilter = StoryRecordPromiseFilter.ALL,
    val relationshipTarget: StoryRecordRelationshipTarget? = null,
    val knowledgeFilter: StoryRecordKnowledgeFilter = StoryRecordKnowledgeFilter.ALL,
)
data class StoryRecordEntry(
    val key: String,
    val title: String,
    val text: String,
    val origin: StoryRecordOrigin,
    val sources: List<String> = emptyList(),
    val eventSources: List<Long> = emptyList(),
    val event: StoryRecordEvent? = null,
    val scopedEventSources: List<StoryRecordScopedEvent> = emptyList(),
    val promiseStatus: StoryRecordPromiseStatus? = null,
    val relationshipTarget: StoryRecordRelationshipTarget? = null,
    val attendance: StoryRecordAttendance? = null,
)

/** Display labels from a single player-visible event, never a grant to inspect another actor. */
data class StoryRecordAttendance(val participants: String, val witnesses: String)

data class StoryRecordScope(val story: String, val branch: String)
data class StoryRecordScopedEvent(val originalScope: StoryRecordScope, val sequence: Long)
data class StoryRecordEvent(val sequence: Long, val turn: String, val storyTime: Long,
    val originalScope: StoryRecordScope? = null)

data class StoryRecordEventDetail(
    val reference: Long,
    val loading: Boolean = true,
    val entry: StoryRecordEntry? = null,
    val problem: StoryRecordProblem? = null,
    val scopedReference: StoryRecordScopedEvent? = null,
    internal val viewToken: Any = Any(),
    internal val readId: Long = 0,
)
data class StoryRecordPage(
    val query: StoryRecordQuery,
    val storyTime: Long,
    val total: Int,
    val entries: List<StoryRecordEntry>,
    val nextCursor: String?,
    val limitations: List<String> = emptyList(),
    val lastTurnMemory: String? = null,
)
enum class StoryRecordProblem(val message: String) {
    STALE("The story changed. Close this view and recover saved progress before reopening it."),
    UNAVAILABLE("The story record is unavailable. Close it or try again."),
    INVALID_RESPONSE("The local engine returned an invalid record. Nothing was changed by browsing."),
    BAD_SEARCH("The search is too long or contains unsupported characters."),
    TOO_LARGE("This record is too large to display safely."),
    EVENT_UNAVAILABLE("This event is not available in the current player view."),
}
class StoryRecordFailure(val problem: StoryRecordProblem) : Exception("Story record unavailable")
fun interface StoryRecordReader {
    suspend fun readStoryRecord(query: StoryRecordQuery): StoryRecordPage
}
data class StoryRecordState(
    val visible: Boolean = false,
    val loading: Boolean = false,
    val context: StoryRecordContext? = null,
    val section: StoryRecordSection = StoryRecordSection.PROGRESSION,
    val search: String = "",
    val cursor: String? = null,
    val storyTime: Long? = null,
    val total: Int = 0,
    val entries: List<StoryRecordEntry> = emptyList(),
    val nextCursor: String? = null,
    val limitations: List<String> = emptyList(),
    val problem: StoryRecordProblem? = null,
    val eventDetail: StoryRecordEventDetail? = null,
    val promiseFilter: StoryRecordPromiseFilter = StoryRecordPromiseFilter.ALL,
    val relationshipTarget: StoryRecordRelationshipTarget? = null,
    val knowledgeFilter: StoryRecordKnowledgeFilter = StoryRecordKnowledgeFilter.ALL,
    val pageNumber: Int = 1,
    val lastTurnMemory: String? = null,
)

internal const val STORY_RECORD_PAGE_ROWS = 8
internal const val STORY_RECORD_SEARCH_BYTES = 256
