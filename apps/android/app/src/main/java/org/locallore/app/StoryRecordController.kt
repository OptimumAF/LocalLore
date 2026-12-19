/* Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0 */
package org.locallore.app

import java.nio.charset.CharacterCodingException
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.currentCoroutineContext
import kotlinx.coroutines.ensureActive
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.launch

/** Owner-thread UI adapter. Reads cannot prepare, commit, or cancel gameplay. */
internal class StoryRecordController(private val reader: StoryRecordReader, private val scope: CoroutineScope) {
    private val mutable = MutableStateFlow(StoryRecordState())
    private val publishedFrames = MutableStateFlow(StoryRecordFrame(mutable.value))
    val state = mutable.asStateFlow()
    val frames = publishedFrames.asStateFlow()
    private var generation = 0L
    private var pending: Job? = null
    private var disposed = false
    private var pageBoundary: Pair<StoryRecordQuery, Pair<Int, Long>>? = null
    // Only cursors from accepted pages. The first page has a null cursor.
    // Always re-read through the same lens instead of retaining visible rows.
    private val previousPages = ArrayDeque<String?>()

    private fun publish(value: StoryRecordState) {
        mutable.value = value
        // A slow UI collector must receive the latest exact state even when its values repeat.
        publishedFrames.value = StoryRecordFrame(mutable.value)
    }

    fun open(context: StoryRecordContext) {
        if (!disposed) load(StoryRecordQuery(context))
    }
    fun select(section: StoryRecordSection) {
        val context = mutable.value.context ?: return
        if (!disposed) load(StoryRecordQuery(context, section, mutable.value.search))
    }
    fun search(text: String) {
        val current = mutable.value
        val context = current.context ?: return
        if (!disposed && !current.loading) load(StoryRecordQuery(context, current.section, text))
    }
    fun promiseFilter(filter: StoryRecordPromiseFilter) {
        val current = mutable.value
        val context = current.context ?: return
        if (!disposed && current.visible && !current.loading && current.section == StoryRecordSection.PROMISES)
            load(StoryRecordQuery(context, current.section, promiseFilter = filter))
    }
    fun knowledgeFilter(filter: StoryRecordKnowledgeFilter) {
        val current = mutable.value
        val context = current.context ?: return
        if (!disposed && current.visible && !current.loading && current.eventDetail == null &&
            current.section == StoryRecordSection.KNOWLEDGE)
            load(StoryRecordQuery(context, current.section, knowledgeFilter = filter))
    }
    fun focusRelationship(entry: StoryRecordEntry) {
        val current = mutable.value
        val context = current.context ?: return
        val target = entry.relationshipTarget ?: return
        if (!disposed && current.visible && !current.loading && current.problem == null &&
            current.eventDetail == null && current.section == StoryRecordSection.RELATIONSHIPS &&
            current.entries.any { it === entry })
            load(StoryRecordQuery(context, current.section, relationshipTarget = target))
    }
    fun allRelationships() {
        val current = mutable.value
        val context = current.context ?: return
        if (!disposed && current.visible && !current.loading && current.eventDetail == null &&
            current.section == StoryRecordSection.RELATIONSHIPS)
            load(StoryRecordQuery(context, current.section))
    }
    fun next() {
        val current = mutable.value
        val query = pageBoundary?.first ?: return
        if (disposed || current.loading || current.eventDetail != null || current.nextCursor == null) return
        previousPages.addLast(current.cursor)
        load(query.copy(cursor = current.nextCursor), paging = true)
    }
    fun previous() {
        val current = mutable.value
        val query = pageBoundary?.first ?: return
        if (disposed || current.loading || current.eventDetail != null || previousPages.isEmpty()) return
        load(query.copy(cursor = previousPages.removeLast()), paging = true)
    }
    fun first() {
        val current = mutable.value
        val context = current.context ?: return
        if (!disposed && !current.loading) load(StoryRecordQuery(context, current.section, current.search,
            promiseFilter = current.promiseFilter, relationshipTarget = current.relationshipTarget,
            knowledgeFilter = current.knowledgeFilter))
    }
    fun retry() {
        val current = mutable.value
        val context = current.context ?: return
        if (!disposed && !current.loading) load(StoryRecordQuery(context, current.section, current.search, current.cursor,
            promiseFilter = current.promiseFilter, relationshipTarget = current.relationshipTarget,
            knowledgeFilter = current.knowledgeFilter), paging = true)
    }
    fun openEvent(sequence: Long) {
        val current = mutable.value
        if (current.eventDetail == null) readEvent(current, sequence)
    }
    fun retryEvent() {
        val current = mutable.value
        val detail = current.eventDetail ?: return
        if (!detail.loading) readEvent(current, detail.reference, detail.scopedReference)
    }
    fun retryEvent(expected: StoryRecordEventDetail) {
        val current = mutable.value
        val detail = current.eventDetail ?: return
        if (detail === expected && !detail.loading && detail.problem != null)
            readEvent(current, detail.reference, detail.scopedReference)
    }
    fun openScopedEvent(reference: StoryRecordScopedEvent) {
        val current = mutable.value
        if (current.eventDetail == null) readEvent(current, reference.sequence, reference)
    }
    private fun readEvent(current: StoryRecordState, sequence: Long, reference: StoryRecordScopedEvent? = null) {
        val context = current.context ?: return
        if (disposed || !current.visible || current.loading || current.problem != null ||
            sequence !in 1..context.revision) return
        if (reference == null && current.entries.none { sequence in it.eventSources }) return
        if (reference != null && current.entries.none { reference in it.scopedEventSources }) return
        val search = if (reference == null) "\"sequence\":$sequence," else {
            val original = reference.originalScope
            if (original.story != context.story.story || !validStoryRecordTurn(original.story) ||
                !validStoryRecordTurn(original.branch)) return
            // Search the exact serialized EventRow prefix in the CURRENT player
            // lens. Never open another branch session or flatten an ancestor ID.
            "\"event\":{\"sequence\":$sequence,\"scope\":{\"story\":\"${original.story}\",\"branch\":\"${original.branch}\"}"
        }
        val query = StoryRecordQuery(context, StoryRecordSection.HISTORY, search,
            version = if (reference == null) 1 else 2)
        val ticket = ++generation
        pending?.cancel()
        // A retry replaces the rendered result, but stays in the same open detail.
        val detail = StoryRecordEventDetail(sequence, scopedReference = reference,
            viewToken = current.eventDetail?.viewToken ?: Any(), readId = ticket)
        publish(current.copy(eventDetail = detail))
        launchRead(ticket, detail = true) {
            try {
                val page = reader.readStoryRecord(query)
                currentCoroutineContext().ensureActive()
                if (disposed || ticket != generation) return@launchRead
                check(page.query == query && page.storyTime == current.storyTime && page.nextCursor == null)
                if (page.total == 0 && page.entries.isEmpty())
                    throw StoryRecordFailure(StoryRecordProblem.EVENT_UNAVAILABLE)
                check(page.total == 1 && page.entries.size == 1)
                val entry = page.entries.single()
                validateEntry(entry, query, page.storyTime)
                check(entry.origin == StoryRecordOrigin.RECORDED_OBSERVATION && entry.event?.sequence == sequence)
                check(entry.event?.originalScope == reference?.originalScope)
                publish(mutable.value.copy(eventDetail = detail.copy(loading = false, entry = freeze(entry))))
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (failure: Exception) {
                if (!disposed && ticket == generation) publish(mutable.value.copy(
                    eventDetail = detail.copy(loading = false,
                        problem = (failure as? StoryRecordFailure)?.problem ?: StoryRecordProblem.INVALID_RESPONSE)))
            }
        }
    }
    fun back(expected: StoryRecordEventDetail) {
        if (mutable.value.eventDetail?.viewToken === expected.viewToken) back()
    }
    fun back() {
        if (mutable.value.eventDetail == null) return
        generation++
        pending?.cancel()
        pending = null
        publish(mutable.value.copy(eventDetail = null))
    }
    private fun load(query: StoryRecordQuery, paging: Boolean = false) {
        val identity = query.copy(cursor = null)
        if (!paging || pageBoundary?.first != identity) {
            previousPages.clear()
            pageBoundary = null
        }
        val boundary = pageBoundary?.second
        val ticket = ++generation
        pending?.cancel()
        publish(StoryRecordState(visible = true, loading = true, context = query.context,
            section = query.section, search = query.search, cursor = query.cursor, promiseFilter = query.promiseFilter,
            relationshipTarget = query.relationshipTarget, knowledgeFilter = query.knowledgeFilter))
        if (!validStoryRecordSearch(query.search)) {
            publish(mutable.value.copy(loading = false, problem = StoryRecordProblem.BAD_SEARCH))
            return
        }
        launchRead(ticket, detail = false) {
            try {
                val page = reader.readStoryRecord(query)
                currentCoroutineContext().ensureActive()
                if (disposed || ticket != generation) return@launchRead
                check(page.query == query && page.storyTime >= 0 && page.total in 0..65536)
                check(page.entries.size <= STORY_RECORD_PAGE_ROWS && page.total >= page.entries.size)
                check(page.entries.map { it.key }.toSet().size == page.entries.size)
                val eventIds = page.entries.mapNotNull { it.event?.sequence }
                check(eventIds.toSet().size == eventIds.size)
                page.entries.forEach { validateEntry(it, query, page.storyTime) }
                if (boundary != null) check(page.total == boundary.first && page.storyTime == boundary.second)
                check(page.nextCursor == null || (page.nextCursor != query.cursor && page.entries.isNotEmpty() &&
                    previousPages.size + 1 < page.total && page.nextCursor !in previousPages &&
                    page.nextCursor.toByteArray(Charsets.UTF_8).size in 1..128))
                pageBoundary = identity to (page.total to page.storyTime)
                publish(mutable.value.copy(loading = false, storyTime = page.storyTime, total = page.total,
                    pageNumber = previousPages.size + 1,
                    lastTurnMemory = page.lastTurnMemory,
                    entries = page.entries.map(::freeze),
                    nextCursor = page.nextCursor, limitations = page.limitations.toList()))
            } catch (cancelled: CancellationException) { throw cancelled }
            catch (failure: Exception) {
                if (!disposed && ticket == generation) publish(mutable.value.copy(loading = false,
                    problem = (failure as? StoryRecordFailure)?.problem ?: StoryRecordProblem.INVALID_RESPONSE))
            }
        }
    }
    private fun launchRead(ticket: Long, detail: Boolean, block: suspend () -> Unit) {
        val job = scope.launch(start = CoroutineStart.LAZY) {
            currentCoroutineContext().ensureActive()
            block()
        }
        pending = job
        job.invokeOnCompletion { failure ->
            if (failure is CancellationException) {
                // Completion may run on a cancelling thread. Only queue a finite state
                // settlement on the owner dispatcher; never retry or read from cleanup.
                scope.launch(NonCancellable) {
                    if (!disposed && ticket == generation) {
                        val current = mutable.value
                        if (detail) {
                            current.eventDetail?.takeIf { it.loading }?.let {
                                publish(current.copy(eventDetail = it.copy(loading = false,
                                    entry = null, problem = StoryRecordProblem.UNAVAILABLE)))
                            }
                        } else if (current.loading) {
                            publish(current.copy(loading = false, problem = StoryRecordProblem.UNAVAILABLE))
                        }
                    }
                    if (pending === job) pending = null
                }
            }
        }
        // Registration precedes start so cancellation before dispatcher entry also settles.
        job.start()
    }
    fun dismiss() {
        generation++
        pending?.cancel()
        pending = null
        previousPages.clear()
        pageBoundary = null
        publish(StoryRecordState())
    }
    fun dispose() { disposed = true; dismiss() }

    private fun freeze(entry: StoryRecordEntry) = entry.copy(sources = entry.sources.toList(),
        eventSources = entry.eventSources.toList(), scopedEventSources = entry.scopedEventSources.toList())

    private fun validateEntry(entry: StoryRecordEntry, query: StoryRecordQuery, time: Long) {
        query.knowledgeFilter.origin?.let { check(query.section == StoryRecordSection.KNOWLEDGE && entry.origin == it) }
        if (entry.relationshipTarget != null) check(query.section == StoryRecordSection.RELATIONSHIPS &&
            entry.origin == StoryRecordOrigin.CANONICAL_FIELD && validStoryRecordTurn(entry.relationshipTarget.id))
        if (query.relationshipTarget != null) check(entry.relationshipTarget == query.relationshipTarget)
        if (entry.promiseStatus != null) check(query.section == StoryRecordSection.PROMISES && query.version == 2 &&
            entry.origin == StoryRecordOrigin.DERIVED_COMPARISON)
        if (query.promiseFilter.status != null) check(entry.promiseStatus == query.promiseFilter.status)
        check(entry.key.isNotEmpty() && entry.eventSources.size <= 64 && entry.scopedEventSources.size <= 64)
        check(entry.eventSources.all { it in 1..query.context.revision } &&
            entry.eventSources.toSet().size == entry.eventSources.size)
        check(entry.scopedEventSources.distinct().size == entry.scopedEventSources.size)
        check(entry.scopedEventSources.all { ref ->
            ref.sequence in 1..query.context.revision && ref.originalScope.story == query.context.story.story &&
                validStoryRecordTurn(ref.originalScope.story) && validStoryRecordTurn(ref.originalScope.branch)
        })
        check(if (query.version == 1) entry.scopedEventSources.isEmpty() else entry.eventSources.isEmpty())
        if (entry.origin == StoryRecordOrigin.AUTHOR_CORRECTION)
            check(query.version == 2 && query.section == StoryRecordSection.HISTORY &&
                entry.sources.isEmpty() && entry.eventSources.isEmpty() &&
                entry.scopedEventSources.isEmpty() && entry.event == null)
        if (entry.origin == StoryRecordOrigin.RECORDED_OBSERVATION) {
            val event = checkNotNull(entry.event)
            check(query.section == StoryRecordSection.HISTORY && event.sequence in 1..query.context.revision &&
                event.storyTime in 0..time && validStoryRecordTurn(event.turn))
            if (query.version == 1) check(event.originalScope == null && entry.eventSources == listOf(event.sequence))
            else check(event.originalScope != null &&
                entry.scopedEventSources == listOf(StoryRecordScopedEvent(event.originalScope, event.sequence)))
        } else check(entry.event == null && entry.attendance == null)
    }
}

internal fun validStoryRecordSearch(text: String): Boolean {
    if (text.length > STORY_RECORD_SEARCH_BYTES || text.any { it.isISOControl() }) return false
    return try { localUtf8(text).size <= STORY_RECORD_SEARCH_BYTES }
    catch (_: CharacterCodingException) { false }
}

internal fun validStoryRecordTurn(value: String) = value.length in 1..64 &&
    value.all { it in 'a'..'z' || it in 'A'..'Z' || it in '0'..'9' || it == '-' || it == '_' }
