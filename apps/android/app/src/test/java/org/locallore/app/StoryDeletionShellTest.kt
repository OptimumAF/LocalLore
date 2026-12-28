/* Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0 */
package org.locallore.app

import androidx.lifecycle.ViewModelStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.*
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test

@OptIn(ExperimentalCoroutinesApi::class)
class StoryDeletionShellTest {
    private val dispatcher = StandardTestDispatcher()
    private val owners = ViewModelStore()
    private val original = SavedStory("original", "main", "Original", 1)
    @Before fun setup() { Dispatchers.setMain(dispatcher) }
    @After fun cleanup() { owners.clear(); Dispatchers.resetMain() }
    private inner class Stories : DemoGateway {
        override val durable = true
        override val storyRecords = true
        var textSubmissions = 0
        override suspend fun respondText(input: PlayInput, revision: Long): DemoResult {
            textSubmissions++; return DemoResult.Rejected("Inventory")
        }
        var mutations = 0; var reconciles = 0; var empty = false
        var refreshFailure: Exception? = null
        fun saved() = SavedSnapshot(if (empty) 0 else 1, if (empty) "" else "Not in your inventory", emptyList(),
            "/synthetic/stories.sqlite3", 1, if (empty) emptyList() else listOf(original),
            if (empty) null else original, textProvider = TextProvider.SCRIPTED, databaseSchemaVersion = 2)
        override suspend fun initialize() = saved()
        override suspend fun snapshot() = saved()
        override suspend fun reconcileSaved(): SavedSnapshot {
            reconciles++
            refreshFailure?.let { throw it }
            return saved()
        }
        override suspend fun respond(action: DemoAction, revision: Long, mode: DemoMode): DemoResult {
            mutations++; return DemoResult.Rejected("Inventory")
        }
        override suspend fun createSaved(): SavedSnapshot { mutations++; return saved() }
        override suspend fun resumeSaved(story: SavedStory): SavedSnapshot { mutations++; return saved() }
        override suspend fun recoverSaved(): SavedSnapshot { mutations++; return saved() }
    }
    private inner class Deletes(val stories: Stories, val acknowledged: Boolean = false) : StoryDeletionGateway {
        var closes = 0
        override suspend fun prepare(story: SavedStory) = StoryDeletionPrepared(1,
            StoryDeletionPreview(1, original.story, original.title, "main", mapOf("main" to 1), 1, 0, 0, 0,
                mapOf("turns" to 1, "branches" to 1), "Synthetic logical deletion"))
        override suspend fun commit(token: Long): StoryDeleted {
            stories.empty = true
            if (acknowledged) return StoryDeleted(original.story, 1, 1)
            // A lost acknowledgement after the actual commit must still publish an empty library.
            throw StoryDeletionFailure("Cancelled")
        }
        override fun cancel() {}
        override fun close() { closes++ }
    }
    @Test fun guardFencesGameplayAndUncertainCommitReconcilesEmptyWithoutCreating() = runTest(dispatcher) {
        val stories = Stories(); val deletes = Deletes(stories)
        val model = ShellViewModel(stories, deletionGateway = deletes).also { owners.put("delete", it) }
        advanceUntilIdle(); model.openDeletion(); advanceUntilIdle()
        assertTrue(model.state.value.deletionActive)
        model.reset(); model.submit(DemoAction.GIVE_POTION); model.resume(original); model.recover(); model.openArchive()
        model.openDiagnostics(); model.setMode(DemoMode.FAILED); advanceUntilIdle()
        assertEquals(0, stories.mutations); assertFalse(model.diagnostics.value.visible)
        val controller = checkNotNull(model.deletionController)
        controller.confirm(checkNotNull(controller.state.value.prepared)); advanceUntilIdle()
        assertTrue(model.state.value.deletionActive); assertEquals(0, stories.reconciles)
        controller.dismiss(); advanceUntilIdle()
        assertFalse(model.state.value.deletionActive); assertEquals(1, stories.reconciles)
        assertNull(model.state.value.selectedStory); assertTrue(model.state.value.stories.isEmpty())
        assertEquals(0L, model.state.value.revision); assertTrue(model.state.value.messages.isEmpty())
        model.submit(DemoAction.GIVE_POTION); advanceUntilIdle(); assertEquals(0, stories.mutations)
        model.submitText(PlayInput(PlayInputKind.ACTION, "I give my last potion to Mira."))
        advanceUntilIdle(); assertEquals(0, stories.textSubmissions)
        model.reset(); advanceUntilIdle(); assertEquals(1, stories.mutations)

        // The inverse failure is a successful commit followed by a failed Library read.
        val fresh = Stories().apply { refreshFailure = kotlinx.coroutines.CancellationException() }
        var hint: PlayDraftScope? = null
        val navigation = object : SavedNavigationStore {
            override suspend fun load() = hint
            override suspend fun save(value: PlayDraftScope?) { hint = value }
        }
        val second = ShellViewModel(fresh, deletionGateway = Deletes(fresh, acknowledged = true), navigationStore = navigation)
            .also { owners.put("confirmed", it) }
        advanceUntilIdle()
        val previous = checkNotNull(hint)
        second.openDeletion(); advanceUntilIdle()
        val delete = checkNotNull(second.deletionController)
        delete.confirm(checkNotNull(delete.state.value.prepared)); advanceUntilIdle()
        assertNotNull(delete.state.value.deleted)
        delete.dismiss(); advanceUntilIdle()
        val failed = second.state.value
        assertNull(failed.selectedStory)
        assertTrue(failed.stories.isEmpty() && failed.recoveryRequired)
        assertNull(navigationHintToSave(previous, failed))
        assertNull(hint)
        assertTrue(failed.notice.orEmpty().contains("Deletion completed"))
        assertFalse(failed.notice.orEmpty().contains("retained"))
        fresh.refreshFailure = WorkspaceFailure("Busy")
        second.recover(failed); advanceUntilIdle()
        assertFalse(second.state.value.busy)
        assertTrue(second.state.value.recoveryRequired)
        assertNull(second.state.value.selectedStory)
        fresh.refreshFailure = null
        second.recover(second.state.value); advanceUntilIdle()
        assertEquals(3, fresh.reconciles)
        assertFalse(second.state.value.recoveryRequired)
        assertFalse(second.state.value.deletionRefreshPending)
        assertTrue(second.state.value.stories.isEmpty())
        assertEquals(0, fresh.mutations)
    }
    @Test fun lostAcknowledgementAndFailedRefreshHideStoryUntilReconciliation() = runTest(dispatcher) {
        val stories = Stories().apply { refreshFailure = WorkspaceFailure("Full") }
        val model = ShellViewModel(stories, deletionGateway = Deletes(stories)).also { owners.put("lost", it) }
        advanceUntilIdle()
        val before = PlayDraftScope(original.story, original.branch)
        model.openDeletion(); advanceUntilIdle()
        val controller = checkNotNull(model.deletionController)
        controller.confirm(checkNotNull(controller.state.value.prepared)); advanceUntilIdle()
        assertTrue(stories.empty)
        assertNull(controller.state.value.deleted)
        controller.dismiss(); advanceUntilIdle()
        val failed = model.state.value
        assertTrue(failed.recoveryRequired)
        assertNull(failed.selectedStory)
        assertTrue(failed.stories.isEmpty() && failed.awaitingDraftScope)
        assertNull(navigationHintToSave(before, failed))
        assertTrue(failed.notice.orEmpty().contains("Free storage space"))
        assertFalse(failed.notice.orEmpty().contains("retained"))
        assertFalse(failed.notice.orEmpty().contains("Deletion completed"))
        stories.refreshFailure = null
        model.recover(failed); advanceUntilIdle()
        assertFalse(model.state.value.recoveryRequired || model.state.value.awaitingDraftScope)
        assertTrue(model.state.value.stories.isEmpty())
        assertEquals(2, stories.reconciles)
        assertEquals(0, stories.mutations)
    }
    @Test fun disposedOwnerClosesGatewayAndRetainedCallbacksCannotReopen() = runTest(dispatcher) {
        val stories = Stories(); val deletes = Deletes(stories)
        val model = ShellViewModel(stories, deletionGateway = deletes).also { owners.put("delete", it) }
        advanceUntilIdle(); model.openDeletion(); advanceUntilIdle(); owners.clear()
        model.openDeletion(); model.reset(); advanceUntilIdle()
        assertEquals(1, deletes.closes); assertEquals(0, stories.mutations); assertEquals(0, stories.reconciles)
    }
    @Test fun deletionConsentFencesTextAndRecordCallbacksUntilDismissed() = runTest(dispatcher) {
        val stories = Stories(); val model = ShellViewModel(stories, deletionGateway = Deletes(stories))
            .also { owners.put("delete", it) }
        advanceUntilIdle(); model.openStoryRecord(); advanceUntilIdle()
        assertTrue(model.storyRecord.value.visible)
        model.openDeletion(); advanceUntilIdle()
        assertTrue(model.state.value.deletionActive); assertFalse(model.storyRecord.value.visible)
        val input = PlayInput(PlayInputKind.ACTION, "I give my last potion to Mira.")
        model.submitText(input); model.openStoryRecord(); advanceUntilIdle()
        assertEquals(0, stories.textSubmissions); assertFalse(model.storyRecord.value.visible)
        model.deletionController!!.dismiss(); advanceUntilIdle()
        assertFalse(model.state.value.deletionActive)
        model.submitText(input); advanceUntilIdle(); assertEquals(1, stories.textSubmissions)
        model.openStoryRecord(); advanceUntilIdle(); assertTrue(model.storyRecord.value.visible)
    }
}
