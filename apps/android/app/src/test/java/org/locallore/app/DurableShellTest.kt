/* Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0 */
package org.locallore.app

import androidx.lifecycle.ViewModelStore
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.NonCancellable
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import kotlinx.coroutines.withContext
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test

/** JVM controller tests. Real SQLite/JNI restart equality is separately covered by native tests. */
@OptIn(ExperimentalCoroutinesApi::class)
class DurableShellTest {
    private val dispatcher = StandardTestDispatcher()
    private val store = ViewModelStore()
    @Before fun setup() { Dispatchers.setMain(dispatcher) }
    @After fun cleanup() { store.clear(); Dispatchers.resetMain() }
    private val old = SavedStory("saved-a", "main", "Lantern Quay", 1)
    private val fresh = SavedStory("saved-b", "main", "Lantern Quay", 0)
    private fun saved(selected: SavedStory = old) = SavedSnapshot(selected.revision,
        if (selected == old) "Not in your inventory" else "You",
        if (selected == old) listOf(SceneMessage(1, "Recorded action", true), SceneMessage(2, "Saved narration", false)) else emptyList(),
        "/synthetic/no-backup/stories.sqlite3", 1, listOf(old, fresh), selected, rulesProfile = "fantasy_v1")
    private fun model(gateway: DemoGateway) = ShellViewModel(gateway).also { store.put("model", it) }
    private open inner class Durable : DemoGateway {
        override val durable = true
        var current = saved()
        var closes = 0
        override suspend fun initialize() = current
        override suspend fun snapshot(): SavedSnapshot? = current
        override suspend fun respond(action: DemoAction, revision: Long, mode: DemoMode): DemoResult = DemoResult.Prepared(0, 1)
        override suspend fun commitAsync(result: DemoResult): DemoResult = DemoResult.Accepted(1, "untrusted presentation", "unpublished draft")
        override suspend fun createSaved(): SavedSnapshot { current = saved(fresh); return current }
        override suspend fun resumeSaved(story: SavedStory): SavedSnapshot { current = saved(story); return current }
        override fun close() { closes++ }
    }

    @Test fun initializationRestoresOnlyAuthoritativeSnapshotAndShowsPersistence() = runTest(dispatcher) {
        val model = model(Durable())
        assertTrue(model.state.value.busy)
        model.submit(DemoAction.GIVE_POTION)
        advanceUntilIdle()
        assertTrue(model.state.value.persistent)
        assertEquals(1, model.state.value.schemaVersion)
        assertEquals("fantasy_v1", model.state.value.rulesProfile)
        assertEquals(1L, model.state.value.revision)
        assertEquals("Saved narration", model.state.value.messages.last().text)
        assertEquals(2, model.state.value.stories.size)

        val initial = object : Durable() {
            var attempts = 0
            override suspend fun initialize(): SavedSnapshot {
                if (++attempts == 1) throw CancellationException("PRIVATE startup detail")
                return current
            }
        }
        val opening = model(initial); advanceUntilIdle()
        val interrupted = opening.state.value
        assertTrue(interrupted.recoveryRequired)
        assertTrue(interrupted.awaitingDraftScope)
        assertFalse(interrupted.notice.orEmpty().contains("PRIVATE"))
        assertNull(interrupted.selectedStory)
        opening.recover(interrupted); advanceUntilIdle()
        assertEquals(2, initial.attempts)
        assertFalse(opening.state.value.recoveryRequired)
        assertEquals(old, opening.state.value.selectedStory)
    }
    @Test fun acceptedResultCannotInventTranscriptOutsideSavedReceipts() = runTest(dispatcher) {
        val model = model(Durable()); advanceUntilIdle()
        model.submit(DemoAction.GIVE_POTION); advanceUntilIdle()
        assertEquals(listOf("Recorded action", "Saved narration"), model.state.value.messages.map { it.text })
        assertEquals("Not in your inventory", model.state.value.potionOwner)
    }

    @Test fun acceptedTurnWithoutSnapshotRetainsCanonUntilRecovery() = runTest(dispatcher) {
        val selected = old.copy(revision = 2)
        val previous = saved()
        val recovered = previous.copy(
            revision = selected.revision,
            potionOwner = "Story companion",
            messages = previous.messages + listOf(
                SceneMessage(3, "Second recorded action", true),
                SceneMessage(4, "Recovered receipt narration", false),
            ),
            stories = listOf(selected, fresh),
            selected = selected,
        )
        assertMissingTurnSnapshot(DemoResult.Prepared(0, 1), 1, recovered)
        assertMissingTurnSnapshot(DemoResult.Prepared(0, 1), 1, recovered, interrupt = true)
    }

    @Test fun rejectedTurnWithoutSnapshotRequiresRecoveryBeforeAnotherSend() = runTest(dispatcher) {
        assertMissingTurnSnapshot(DemoResult.Rejected("Inventory"), 0, saved())
    }

    private fun TestScope.assertMissingTurnSnapshot(
        prepared: DemoResult,
        expectedCommits: Int,
        recovered: SavedSnapshot,
        interrupt: Boolean = false,
    ) {
        var responses = 0
        var commits = 0
        var recoveries = 0
        val gateway = object : Durable() {
            override suspend fun snapshot(): SavedSnapshot? {
                if (interrupt) throw CancellationException("PRIVATE read after commit")
                return null
            }
            override suspend fun respond(action: DemoAction, revision: Long, mode: DemoMode): DemoResult {
                responses++
                return prepared
            }
            override suspend fun commitAsync(result: DemoResult): DemoResult {
                commits++
                return DemoResult.Accepted(2, "untrusted presentation", "unpublished draft")
            }
            override suspend fun recoverSaved(): SavedSnapshot {
                recoveries++
                return recovered
            }
        }
        val model = model(gateway)
        advanceUntilIdle()
        val before = model.state.value

        model.submit(DemoAction.GIVE_POTION)
        advanceUntilIdle()
        val after = model.state.value
        assertEquals(before, after.copy(notice = before.notice, recoveryRequired = before.recoveryRequired))
        assertTrue(after.recoveryRequired)
        assertTrue(after.notice.orEmpty().contains(if (interrupt) "Recover saved progress" else "Retry recovery"))
        assertFalse(after.notice.orEmpty().contains("PRIVATE"))
        assertEquals(1, responses)
        assertEquals(expectedCommits, commits)

        model.submit(DemoAction.GIVE_POTION)
        advanceUntilIdle()
        assertEquals(1, responses)
        assertEquals(expectedCommits, commits)
        assertEquals(0, recoveries)

        model.recover()
        advanceUntilIdle()
        val restored = model.state.value
        assertFalse(restored.recoveryRequired)
        assertEquals(recovered.revision, restored.revision)
        assertEquals(recovered.potionOwner, restored.potionOwner)
        assertEquals(recovered.messages, restored.messages)
        assertEquals(recovered.stories, restored.stories)
        assertEquals(recovered.selected, restored.selectedStory)
        assertEquals(1, recoveries)
        assertEquals(1, responses)
        assertEquals(expectedCommits, commits)
    }

    @Test fun newStoryRetainsLibraryAndResumeRestoresEarlierCanon() = runTest(dispatcher) {
        val model = model(Durable()); advanceUntilIdle()
        model.reset(); advanceUntilIdle()
        assertEquals(fresh, model.state.value.selectedStory)
        assertTrue(model.state.value.messages.isEmpty())
        assertEquals(listOf(old, fresh), model.state.value.stories)
        model.resume(old); advanceUntilIdle()
        assertEquals(old, model.state.value.selectedStory)
        assertEquals("Saved narration", model.state.value.messages.last().text)
    }
    @Test fun uncertainCommitBlocksNewTurnsAndRecoveryPublishesSavedHistory() = runTest(dispatcher) {
        var responses = 0
        var recovered = 0
        val gateway = object : Durable() {
            override suspend fun respond(action: DemoAction, revision: Long, mode: DemoMode): DemoResult {
                responses++; return DemoResult.Prepared(0, 1)
            }
            override suspend fun commitAsync(result: DemoResult): DemoResult = error("PRIVATE lost reply")
            override suspend fun recoverSaved(): SavedSnapshot { recovered++; return current }
        }
        val model = model(gateway); advanceUntilIdle()
        model.submit(DemoAction.GIVE_POTION); advanceUntilIdle()
        assertTrue(model.state.value.recoveryRequired)
        assertFalse(model.state.value.notice!!.contains("PRIVATE"))
        model.submit(DemoAction.GIVE_POTION); advanceUntilIdle(); assertEquals(1, responses)
        model.recover(); advanceUntilIdle()
        assertFalse(model.state.value.recoveryRequired); assertEquals(1, recovered)
        assertEquals("Saved narration", model.state.value.messages.last().text)

        val input = PlayInput(PlayInputKind.DIALOGUE, "Did you see the lamp?\nJust tell me what you saw.")
        val interrupted = object : Durable() {
            var sends = 0
            var commits = 0
            init { current = current.copy(textProvider = TextProvider.LOCAL) }
            override suspend fun respondText(input: PlayInput, revision: Long): DemoResult {
                sends++
                return DemoResult.Prepared(0, 1)
            }
            override suspend fun commitAsync(result: DemoResult): DemoResult {
                commits++
                val selected = old.copy(revision = 2)
                current = current.copy(revision = 2, selected = selected, stories = listOf(selected, fresh),
                    messages = current.messages + listOf(SceneMessage(3, input.text, true), SceneMessage(4, "One light.", false)))
                throw CancellationException("PRIVATE after commit")
            }
            override suspend fun recoverSaved() = current
        }
        val log = DiagnosticLog()
        val editor = ShellViewModel(interrupted, log).also { store.put("editor", it) }
        advanceUntilIdle(); editor.submitText(input); advanceUntilIdle()
        val pending = editor.state.value
        assertTrue(pending.recoveryRequired)
        assertFalse(pending.busy || pending.preparingResponse)
        assertFalse(pending.notice.orEmpty().contains("PRIVATE"))
        assertTrue(log.snapshot().json.contains("\"phase\":\"COMMIT\",\"outcome\":\"UNKNOWN\""))
        assertEquals(1L, pending.revision)
        editor.submitText(input); advanceUntilIdle()
        editor.recover(pending); advanceUntilIdle()
        assertFalse(editor.state.value.recoveryRequired)
        assertEquals(listOf(input.text, "One light."), editor.state.value.messages.takeLast(2).map { it.text })
        assertEquals(1, interrupted.sends)
        assertEquals(1, interrupted.commits)
    }
    @Test fun cancelReconcilesCommittedCanonRatherThanClaimingRollback() = runTest(dispatcher) {
        val prepared = CompletableDeferred<DemoResult>()
        val gateway = object : Durable() {
            override suspend fun respond(action: DemoAction, revision: Long, mode: DemoMode) =
                withContext(NonCancellable) { prepared.await() }
            override suspend fun cancelSaved() = current
        }
        val model = model(gateway); advanceUntilIdle()
        model.submit(DemoAction.GIVE_POTION); runCurrent()
        model.cancel(); runCurrent()
        prepared.complete(DemoResult.Accepted(999, "Wrong", "Obsolete")); advanceUntilIdle()
        assertEquals(1L, model.state.value.revision)
        assertEquals("Saved narration", model.state.value.messages.last().text)
        assertFalse(model.state.value.notice!!.contains("Nothing changed"))
    }
    @Test fun disposalFencesLateOpeningAndRetainedResumeCallbacks() = runTest(dispatcher) {
        val opened = CompletableDeferred<SavedSnapshot>()
        val gateway = object : Durable() {
            override suspend fun initialize() = withContext(NonCancellable) { opened.await() }
        }
        val model = model(gateway); runCurrent(); store.clear()
        model.reset(); model.resume(old); model.recover()
        opened.complete(saved()); advanceUntilIdle()
        assertEquals(1, gateway.closes)
        assertTrue(model.state.value.messages.isEmpty())
    }
    @Test fun surfaceStopCannotDiscardTheCompletionOfSavedStoryOpeningOrSwitching() = runTest(dispatcher) {
        val switching = CompletableDeferred<SavedSnapshot>()
        var cancels = 0
        val gateway = object : Durable() {
            override suspend fun resumeSaved(story: SavedStory): SavedSnapshot = switching.await()
            override suspend fun cancelSaved(): SavedSnapshot { cancels++; return current }
        }
        val model = model(gateway); advanceUntilIdle()
        model.resume(fresh); runCurrent()
        model.cancel(); runCurrent()
        assertTrue(model.state.value.busy)
        switching.complete(saved(fresh)); advanceUntilIdle()
        assertEquals(fresh, model.state.value.selectedStory)
        assertEquals(0, cancels)
    }
}
