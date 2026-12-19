/* Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0 */
package org.locallore.app

import androidx.lifecycle.ViewModelStore
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.junit.After
import org.junit.Assert.*
import org.junit.Before
import org.junit.Test

/** Shell/controller integration: no independent gameplay or archive validator. */
@OptIn(ExperimentalCoroutinesApi::class)
class ArchiveShellTest {
    private val dispatcher = StandardTestDispatcher()
    private val models = ViewModelStore()
    private val original = SavedStory("original", "main", "Original", 1)
    private val imported = SavedStory("imported", "main", "Imported", 1)
    @Before fun setup() { Dispatchers.setMain(dispatcher) }
    @After fun cleanup() { models.clear(); Dispatchers.resetMain() }
    private inner class StoryGateway : DemoGateway {
        override val durable = true
        override val storyRecords = true
        var selected = original
        var initiallyEmpty = false
        var failCatalog = false
        var importedExists = false
        var mutations = 0
        var resumes = 0
        var snapshots = 0
        var textSubmissions = 0
        override suspend fun respondText(input: PlayInput, revision: Long): DemoResult {
            textSubmissions++; return DemoResult.Rejected("Inventory")
        }
        override suspend fun respond(action: DemoAction, revision: Long, mode: DemoMode): DemoResult {
            mutations++; return DemoResult.Rejected("Inventory")
        }
        override suspend fun initialize() = if (initiallyEmpty) saved().copy(
            selected = null, stories = emptyList(), revision = 0) else saved()
        override suspend fun unselectedCatalog(): SavedSnapshot {
            if (failCatalog) throw WorkspaceFailure("Busy")
            return saved().copy(selected = null, revision = 0)
        }
        override suspend fun snapshot(): SavedSnapshot { snapshots++; return saved() }
        override suspend fun createSaved(): SavedSnapshot { mutations++; return saved() }
        override suspend fun resumeSaved(story: SavedStory): SavedSnapshot { resumes++; selected = story; return saved() }
        override suspend fun recoverSaved(): SavedSnapshot { mutations++; return saved() }
        private fun saved() = SavedSnapshot(selected.revision, "Not in your inventory", emptyList(),
            "/synthetic/stories.sqlite3", 1, listOfNotNull(original.takeUnless { initiallyEmpty }, imported.takeIf { importedExists }),
            selected, textProvider = TextProvider.SCRIPTED, databaseSchemaVersion = 2)
    }
    private inner class Archives(private val story: StoryGateway) : ArchiveGateway {
        var receipt: ArchiveImported? = ArchiveImported("imported", "main", 1, 1)
        var preview = ArchivePreview(1, "imported", "Imported", "main", mapOf("main" to 1L),
            1, 100, "a".repeat(64), "Full private synthetic archive", false)
        var commits = 0
        var closes = 0
        val exportRequests = mutableListOf<SavedStory>()
        override suspend fun prepareExport(story: SavedStory): ArchivePrepared {
            exportRequests += story
            return ArchivePrepared(1, preview.copy(storyId = story.story, title = story.title,
                branchHeads = mapOf(story.branch to story.revision)))
        }
        override suspend fun prepareImport(bytes: ByteArray) = ArchivePrepared(2, preview)
        override suspend fun exportBytes(token: Long) = "synthetic".toByteArray()
        override suspend fun commitImport(token: Long): ArchiveImported {
            commits++
            story.importedExists = true
            return receipt ?: throw ArchiveFailure("Integrity")
        }
        override fun cancel() {}
        override fun close() { closes++ }
    }
    private fun model(story: StoryGateway, archives: Archives) =
        ShellViewModel(story, archiveGateway = archives).also { models.put("archive-shell", it) }

    @Test fun emptyCatalogAllowsImportWithoutCreatingAPlaceholderOrAutoOpening() = runTest(dispatcher) {
        val story = StoryGateway().apply { initiallyEmpty = true }
        val archives = Archives(story)
        val model = model(story, archives)
        advanceUntilIdle()
        val empty = model.state.value
        assertNull(empty.selectedStory)
        assertTrue(empty.canOpenArchive)
        assertFalse(empty.copy(schemaVersion = null).canOpenArchive)
        assertFalse(empty.copy(recoveryRequired = true).canOpenArchive)
        model.openArchive(empty.copy())
        assertFalse(model.archive.value.visible)
        model.openArchive(empty)
        assertTrue(model.archive.value.visible)
        assertNull(model.archive.value.selected)
        val controller = checkNotNull(model.archiveController)
        controller.prepareExport()
        advanceUntilIdle()
        assertTrue(archives.exportRequests.isEmpty())
        assertTrue(model.beginArchiveImportPicker())
        model.completeArchiveImport { byteArrayOf(1) }; advanceUntilIdle()
        assertEquals(0, archives.commits)
        controller.confirmImport(checkNotNull(model.archive.value.prepared)); advanceUntilIdle()
        story.failCatalog = true
        controller.dismiss(); advanceUntilIdle()
        assertTrue(model.state.value.recoveryRequired)
        assertFalse(model.state.value.canOpenArchive)
        story.failCatalog = false
        model.recover(model.state.value); advanceUntilIdle()
        assertEquals(1, archives.commits)
        assertNull(model.state.value.selectedStory)
        assertEquals(listOf(imported), model.state.value.stories)
        assertEquals(0, story.resumes)
        assertEquals(0, story.mutations)
        assertEquals(0, story.snapshots)
        model.resume(imported); advanceUntilIdle()
        assertEquals(1, story.resumes)
        assertEquals(imported, model.state.value.selectedStory)
    }

    @Test fun emptyCatalogCanExplicitlyOpenOnlyTheConfirmedArchive() = runTest(dispatcher) {
        val story = StoryGateway().apply { initiallyEmpty = true }
        val archives = Archives(story)
        val model = model(story, archives)
        advanceUntilIdle()
        model.openArchive(model.state.value)
        assertTrue(model.beginArchiveImportPicker())
        model.completeArchiveImport { byteArrayOf(2) }; advanceUntilIdle()
        val controller = checkNotNull(model.archiveController)
        controller.confirmImport(checkNotNull(model.archive.value.prepared)); advanceUntilIdle()
        assertEquals(0, story.resumes)
        controller.openImported(checkNotNull(model.archive.value.imported)); advanceUntilIdle()
        assertEquals(imported, model.state.value.selectedStory)
        assertEquals(1, story.resumes)
        assertEquals(0, story.mutations)
        assertEquals(0, story.snapshots)
    }

    @Test fun staleArchiveOpenerCannotBorrowAReplacementStory() = runTest(dispatcher) {
        val story = StoryGateway().apply { importedExists = true }
        val model = model(story, Archives(story))
        advanceUntilIdle()
        val prior = model.state.value
        model.resume(imported)
        advanceUntilIdle()
        val current = model.state.value
        assertEquals(imported, current.selectedStory)

        model.openArchive(prior)
        assertFalse("The old control opened the replacement archive review", model.archive.value.visible)
        assertSame(current, model.state.value)

        model.openArchive(current)
        assertTrue(model.state.value.archiveActive)
        assertEquals(imported, model.archive.value.selected)
    }

    @Test fun staleArchiveOpenerCannotBorrowAReplacementHeadOrEqualCopiedFrame() = runTest(dispatcher) {
        val story = StoryGateway()
        val archives = Archives(story)
        val model = model(story, archives)
        advanceUntilIdle()
        val prior = model.state.value
        val advanced = original.copy(revision = original.revision + 1)
        story.selected = advanced
        model.recover()
        advanceUntilIdle()
        val current = model.state.value
        assertEquals(advanced, current.selectedStory)

        model.openArchive(prior)
        model.openArchive(current.copy())
        assertFalse("A stale frame opened the current archive review", model.archive.value.visible)
        assertSame(current, model.state.value)

        model.openArchive(current)
        model.archiveController!!.prepareExport(model.archive.value)
        advanceUntilIdle()
        assertEquals(listOf(advanced), archives.exportRequests)
        assertEquals(mapOf(advanced.branch to advanced.revision), model.archive.value.prepared?.preview?.branchHeads)
    }

    @Test fun archiveGuardFencesRetainedStoryCallbacksAndRestoresLibraryAfterDismissal() = runTest(dispatcher) {
        val story = StoryGateway(); val archives = Archives(story); val model = model(story, archives)
        advanceUntilIdle(); model.openArchive()
        assertTrue(model.state.value.archiveActive)
        model.submit(DemoAction.GIVE_POTION); model.reset(); model.resume(imported); model.recover(); model.setMode(DemoMode.FAILED)
        advanceUntilIdle()
        assertEquals(0, story.mutations); assertEquals(0, story.resumes)
        assertEquals(DemoMode.ACCEPTED, model.state.value.mode)
        model.archiveController!!.dismiss(); advanceUntilIdle()
        assertFalse(model.state.value.archiveActive)
        assertEquals(1, story.snapshots)
        assertEquals(original, model.state.value.selectedStory)
    }

    @Test fun cancelledOutstandingPickerKeepsGuardUntilCallbackDrainsAndCannotWrite() = runTest(dispatcher) {
        val story = StoryGateway(); val model = model(story, Archives(story))
        advanceUntilIdle(); model.openArchive(); model.archiveController!!.prepareExport(); advanceUntilIdle()
        assertTrue(model.beginArchiveExportPicker(model.archive.value.prepared!!))
        model.archiveController!!.dismiss(); advanceUntilIdle()
        assertTrue(model.state.value.archiveActive)
        var writes = 0
        model.completeArchiveExport { writes++ }; advanceUntilIdle()
        assertEquals(0, writes)
        assertFalse(model.state.value.archiveActive)
        model.completeArchiveExport { writes++ }; advanceUntilIdle()
        assertEquals(0, writes)
    }

    @Test fun archiveConsentFencesTextAndRecordCallbacksUntilDismissed() = runTest(dispatcher) {
        val story = StoryGateway(); val model = model(story, Archives(story))
        advanceUntilIdle()
        model.openStoryRecord(); advanceUntilIdle()
        assertTrue(model.storyRecord.value.visible)
        model.openArchive(); advanceUntilIdle()
        assertTrue(model.state.value.archiveActive)
        assertFalse(model.storyRecord.value.visible)
        val input = PlayInput(PlayInputKind.ACTION, "I give my last potion to Mira.")
        model.submitText(input); model.openStoryRecord(); advanceUntilIdle()
        assertEquals(0, story.textSubmissions)
        assertFalse(model.storyRecord.value.visible)
        model.archiveController!!.dismiss(); advanceUntilIdle()
        assertFalse(model.state.value.archiveActive)
        model.submitText(input); advanceUntilIdle()
        assertEquals(1, story.textSubmissions)
        model.openStoryRecord(); advanceUntilIdle()
        assertTrue(model.storyRecord.value.visible)
    }

    @Test fun confirmedImportDoesNotAutoResumeAndExplicitOpenCreatesFreshSession() = runTest(dispatcher) {
        val story = StoryGateway(); val archives = Archives(story)
        val model = model(story, archives)
        archives.preview = archives.preview.copy(title = original.title)
        advanceUntilIdle(); model.openArchive()
        assertTrue(model.beginArchiveImportPicker())
        model.completeArchiveImport { byteArrayOf(1) }; advanceUntilIdle()
        assertFalse(story.importedExists)
        model.archiveController!!.confirmImport(model.archive.value.prepared!!); advanceUntilIdle()
        assertTrue(story.importedExists)
        assertEquals(0, story.resumes)
        assertEquals(original, model.state.value.selectedStory)
        assertEquals(1, archives.commits) // A shared title does not imply a shared story.
        model.archiveController!!.openImported(model.archive.value.imported!!); advanceUntilIdle()
        assertEquals(1, story.resumes)
        assertEquals(imported, model.state.value.selectedStory)
        assertFalse(model.state.value.archiveActive)
        assertEquals(2, model.state.value.stories.size)

        model.resume(original); advanceUntilIdle()
        assertEquals(2, story.resumes)
        model.openArchive()
        archives.preview = archives.preview.copy(title = "A different title", branchHeads = mapOf("main" to 9L))
        assertTrue(model.beginArchiveImportPicker())
        model.completeArchiveImport { byteArrayOf(2) }; advanceUntilIdle()
        val conflict = model.archive.value
        assertEquals(imported, conflict.localConflict) // A different local story from the current selection.
        assertEquals(9L, conflict.prepared!!.preview.branchHeads["main"])
        model.archiveController!!.confirmImport(conflict.prepared, conflict); advanceUntilIdle()
        assertEquals(1, archives.commits)
        assertNull(model.archive.value.imported)
        assertTrue(model.beginArchiveImportPicker())
        assertNull(model.archive.value.localConflict)
        model.completeArchiveImport(null)
        model.archiveController!!.dismiss(); advanceUntilIdle()
        assertEquals(original, model.state.value.selectedStory)
        assertEquals(2, story.resumes)
        assertEquals(listOf(original, imported), model.state.value.stories)

        // Even a real, selectable local root cannot borrow the reviewed import.
        for (mismatch in listOf(
            ArchiveImported(original.story, original.branch, 1, 1),
            ArchiveImported(imported.story, "other", 1, 1),
            ArchiveImported(imported.story, imported.branch, 2, 1),
            ArchiveImported(imported.story, imported.branch, 1, 2),
            null,
        )) {
            val local = StoryGateway()
            val bad = Archives(local).apply { receipt = mismatch }
            val shell = model(local, bad)
            advanceUntilIdle(); shell.openArchive()
            assertTrue(shell.beginArchiveImportPicker())
            shell.completeArchiveImport { byteArrayOf(3) }; advanceUntilIdle()
            val accepted = checkNotNull(shell.archive.value.prepared)
            val controller = checkNotNull(shell.archiveController)
            controller.confirmImport(accepted); advanceUntilIdle()
            mismatch?.let(controller::openImported)
            controller.cancel()
            advanceUntilIdle()
            assertEquals(0, local.resumes)
            assertNull(shell.archive.value.imported)
            assertNull(shell.archive.value.prepared)
            assertTrue(shell.archive.value.refreshRequired)
            assertTrue(shell.archive.value.notice.orEmpty().contains("may already have"))
            assertFalse(shell.beginArchiveImportPicker())
            controller.confirmImport(accepted); controller.prepareExport(); advanceUntilIdle()
            assertTrue(bad.exportRequests.isEmpty())
            assertEquals(1, bad.commits)
            controller.dismiss(); advanceUntilIdle()
            assertEquals(listOf(original, imported), shell.state.value.stories)
            assertEquals(original, shell.state.value.selectedStory)
        }
    }

    @Test fun shellExportPickerRequiresTheRenderedPreviewAndCannotBypassDisposal() = runTest(dispatcher) {
        val story = StoryGateway(); val model = model(story, Archives(story))
        advanceUntilIdle(); model.openArchive(); model.archiveController!!.prepareExport(); advanceUntilIdle()
        val first = model.archive.value.prepared!!
        val retained = { model.beginArchiveExportPicker(first) }
        model.archiveController!!.prepareExport(); advanceUntilIdle()
        val current = model.archive.value.prepared!!
        assertEquals(first, current)
        assertNotSame(first, current)
        assertFalse(retained())
        assertFalse(model.beginArchiveExportPicker(current.copy()))
        assertFalse(model.archive.value.awaitingPicker)
        assertSame(current, model.archive.value.prepared)
        assertTrue(model.beginArchiveExportPicker(current))
        assertFalse(model.beginArchiveExportPicker(current))
        model.completeArchiveExport(null); advanceUntilIdle()
        assertFalse(model.archive.value.awaitingPicker)
        assertEquals(0, story.resumes)
        assertEquals(0, story.mutations)
        models.clear()
        assertFalse(model.beginArchiveExportPicker(current))
    }

    @Test fun clearedShellCannotRunRetainedPickerOrReopenArchive() = runTest(dispatcher) {
        val story = StoryGateway(); val archives = Archives(story); val model = model(story, archives)
        advanceUntilIdle(); model.openArchive()
        assertTrue(model.beginArchiveImportPicker())
        models.clear()
        var reads = 0
        model.completeArchiveImport { reads++; byteArrayOf(1) }
        model.openArchive(); advanceUntilIdle()
        assertEquals(0, reads)
        assertEquals(1, archives.closes)
        assertEquals(0, story.mutations)
    }
}
