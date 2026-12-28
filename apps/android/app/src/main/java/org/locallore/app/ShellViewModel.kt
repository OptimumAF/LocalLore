/* Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0 */
package org.locallore.app

import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import java.io.IOException
import java.util.Collections
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineStart
import kotlinx.coroutines.Job
import kotlinx.coroutines.channels.Channel
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.collect
import kotlinx.coroutines.launch

/** Transient current-view identity, never storage or gameplay authority. */
internal class ShellFrame(val state: ShellState)

class ShellViewModel internal constructor(
    private val gateway: DemoGateway,
    private val diagnosticLog: DiagnosticLog = DiagnosticLog(),
    archiveGateway: ArchiveGateway? = null,
    deletionGateway: StoryDeletionGateway? = null,
    branchDeletionGateway: BranchDeletionGateway? = null,
    forkGateway: BranchForkGateway? = null,
    private val forkContextProvider: ((SavedStory, Long, Long) -> BranchForkContext?)? = null,
    private val forkRecoveryStore: ForkRecoveryPersistence? = null,
    creationGateway: StoryCreationGateway? = gateway as? StoryCreationGateway,
    navigationStore: SavedNavigationStore? = null,
) : ViewModel() {
    private val mutable = MutableStateFlow(ShellState())
    private val publishedFrames = MutableStateFlow(ShellFrame(mutable.value))
    val state: StateFlow<ShellState> = mutable.asStateFlow()
    internal val frames = publishedFrames.asStateFlow()
    private val navigationUpdates = navigationStore?.let { store ->
        Channel<PlayDraftScope?>(Channel.CONFLATED).also { updates ->
            // One writer prevents a slow earlier selection from overwriting a later one.
            viewModelScope.launch {
                var hasWritten = false
                var lastWritten: PlayDraftScope? = null
                for (selection in updates) {
                    if (hasWritten && lastWritten == selection) continue
                    hasWritten = false // An I/O failure can leave either value on disk.
                    try {
                        store.save(selection)
                        lastWritten = selection
                        hasWritten = true
                    } catch (_: IOException) {
                        // The selection hint is optional; a later snapshot can retry it.
                    } catch (_: SecurityException) {
                        // Keep the confirmed native snapshot when local hint storage is unavailable.
                    }
                }
            }
        }
    }
    private var generation = 0L
    private var messageId = 0L
    private var pending: Job? = null
    private val diagnosticController = DiagnosticsController(diagnosticLog, viewModelScope)
    val diagnostics = diagnosticController.state
    private val recordController = StoryRecordController(StoryRecordReader(gateway::readStoryRecord), viewModelScope)
    val storyRecord = recordController.state
    internal val storyRecordFrames = recordController.frames
    val hasStoryRecords: Boolean get() = gateway.storyRecords
    private var disposed = false
    private fun publish(value: ShellState) {
        mutable.value = value
        publishedFrames.value = ShellFrame(mutable.value)
    }

    private fun currentLibraryView(rendered: ShellState) = !disposed && mutable.value === rendered &&
        rendered.persistent && gateway.durable && !rendered.busy && !workflowBlocksActions() &&
        !rendered.archiveActive && !rendered.deletionActive

    internal val creationController = creationGateway?.let { StoryCreationController(it, viewModelScope, ::creationClosed) }
    internal val creation = creationController?.state ?: MutableStateFlow(StoryCreationUiState()).asStateFlow()
    internal val creationFrames = creationController?.frames ?: MutableStateFlow(StoryCreationFrame(creation.value)).asStateFlow()
    internal val archiveController = archiveGateway?.let { ArchiveController(it, viewModelScope, ::archiveClosed) }
    val archive = archiveController?.state ?: MutableStateFlow(ArchiveUiState()).asStateFlow()
    internal val archiveFrames = archiveController?.frames ?: MutableStateFlow(ArchiveFrame(archive.value)).asStateFlow()
    private var archiveImportPicker: Long? = null
    private var archiveExportPicker: Long? = null
    internal val deletionController = deletionGateway?.let { StoryDeletionController(viewModelScope, it, ::deletionClosed) }
    internal val deletion = deletionController?.state ?: MutableStateFlow(StoryDeletionUiState()).asStateFlow()
    internal val deletionFrames = deletionController?.frames ?: MutableStateFlow(StoryDeletionFrame(deletion.value)).asStateFlow()
    internal val branchDeletionController = branchDeletionGateway?.let {
        BranchDeletionController(viewModelScope, it, ::branchDeletionClosed)
    }
    internal val branchDeletion = branchDeletionController?.state ?: MutableStateFlow(BranchDeletionUiState()).asStateFlow()
    internal val branchDeletionFrames = branchDeletionController?.frames ?: MutableStateFlow(BranchDeletionFrame(branchDeletion.value)).asStateFlow()

    private var forkEpoch = 0L
    private var forkRecoveryIdentity: BranchForkRecovery? = null
    private val mutableForkVisible = MutableStateFlow(false)
    internal val forkVisible = mutableForkVisible.asStateFlow()
    private val mutableForkProblem = MutableStateFlow<String?>(null)
    internal val forkProblem = mutableForkProblem.asStateFlow()
    private val mutableForkRecoveryPending = MutableStateFlow(false)
    internal val forkRecoveryPending = mutableForkRecoveryPending.asStateFlow()
    internal val forkController = forkGateway?.let {
        check(forkContextProvider != null && forkRecoveryStore != null)
        BranchForkController(viewModelScope, it, ::saveForkRecovery)
    }
    internal val fork = forkController?.state ?: MutableStateFlow(BranchForkUiState()).asStateFlow()
    internal val forkAvailable: Boolean get() = forkController != null
    private fun workflowBlocksActions() = mutableForkVisible.value || fork.value.busy || mutable.value.creationActive
    private fun saveForkRecovery(value: BranchForkRecovery?) {
        checkNotNull(forkRecoveryStore).save(value)
        forkRecoveryIdentity = value
        mutableForkRecoveryPending.value = value != null
        mutableForkProblem.value = null
    }
    private fun invalidateForkContext() {
        forkEpoch++
        mutableForkVisible.value = false
        forkController?.contextChanged(null)
        publish(mutable.value.copy(forkActive = fork.value.busy))
    }
    private fun synchronizeForkContext(next: ShellState = mutable.value): BranchForkContext? {
        val selected = next.selectedStory
        val context = if (!disposed && next.persistent && !next.busy && !next.archiveActive && !next.deletionActive && !next.creationActive &&
            !next.recoveryRequired && !storyRecord.value.visible && !diagnostics.value.visible && selected != null)
            try { forkContextProvider?.invoke(selected, next.revision, forkEpoch) } catch (_: Exception) { null }
        else null
        forkController?.contextChanged(context)
        return context
    }
    private fun currentForkView(view: BranchForkUiState) =
        !disposed && mutableForkVisible.value && fork.value === view

    internal fun openFork(view: ShellState = mutable.value) {
        if (!currentLibraryView(view)) return
        val before = mutable.value
        val controller = forkController ?: return
        if (disposed || workflowBlocksActions() || before.busy || before.archiveActive || before.deletionActive ||
            before.recoveryRequired || !before.persistent) return
        diagnosticController.dismiss(); recordController.dismiss()
        val context = synchronizeForkContext()
        val saved = forkRecoveryIdentity
        if (saved != null) controller.restore(saved)
        else if (mutableForkProblem.value == null) {
            if (context == null) {
                publish(mutable.value.copy(notice = "A coherent saved timeline is required before preparing a fork."))
                return
            }
            controller.prepare(context.head)
        }
        mutableForkVisible.value = true
        publish(mutable.value.copy(forkActive = true))
    }
    internal fun prepareForkBoundary(rendered: BranchForkInput?, atRevision: Long, view: BranchForkUiState = fork.value) {
        if (!currentForkView(view) || fork.value.busy || forkRecoveryIdentity != null || mutableForkProblem.value != null ||
            fork.value.input !== rendered) return
        val context = synchronizeForkContext() ?: return
        if (!currentForkView(view) || fork.value.input !== rendered || context.head != mutable.value.revision) return
        if (rendered != null && (fork.value.uncertain || fork.value.outcome != null || fork.value.lookupOnly ||
                rendered.parent != context.parent || rendered.expectedParentRevision != context.head)) return
        // Editing an unsubmitted boundary keeps its fixed child ID; never reroll a retry.
        if (rendered == null) forkController?.prepare(atRevision)
        else forkController?.prepare(atRevision, rendered.childBranch)
    }
    internal fun confirmFork(rendered: BranchForkInput, consent: Boolean, view: BranchForkUiState = fork.value) {
        if (!currentForkView(view) || mutableForkProblem.value != null) return
        synchronizeForkContext()
        if (!currentForkView(view)) return
        forkController?.confirm(rendered, consent)
    }
    internal fun retryFork(consent: Boolean, view: BranchForkUiState = fork.value) {
        if (!currentForkView(view) || mutable.value.busy) return
        synchronizeForkContext()
        if (!currentForkView(view)) return
        forkController?.retryExact(consent)
    }
    internal fun lookupFork(view: BranchForkUiState = fork.value) {
        if (!currentForkView(view) || mutable.value.busy || mutable.value.archiveActive || mutable.value.deletionActive) return
        synchronizeForkContext()
        if (!currentForkView(view)) return
        forkController?.lookup()
    }
    internal fun forgetFork(consent: Boolean, view: BranchForkUiState = fork.value) {
        if (!currentForkView(view) || mutable.value.busy) return
        forkController?.forgetRecovery(consent)
    }
    internal fun cancelFork(view: BranchForkUiState = fork.value) { if (currentForkView(view)) forkController?.cancel() }
    internal fun closeFork(view: BranchForkUiState = fork.value) {
        if (!currentForkView(view)) return
        if (fork.value.busy) { forkController?.cancel(); return }
        forkController?.dismiss()
        mutableForkVisible.value = false
        publish(mutable.value.copy(forkActive = false))
        if (forkRecoveryIdentity != null && !mutable.value.busy)
            savedOperation("Timeline request closed. The original selection is retained; recovery remains explicit.") { gateway.snapshot() }
        else synchronizeForkContext()
    }
    internal fun resumeFork(rendered: BranchForkOutcome, view: BranchForkUiState = fork.value) {
        val before = mutable.value
        val current = fork.value
        if (!currentForkView(view) || current.busy || before.busy || current.outcome !== rendered) return
        val input = current.input ?: return
        if (!matchesForkOutcome(rendered, input)) return
        forkController?.dismiss()
        mutableForkVisible.value = false
        publish(before.copy(forkActive = false))
        savedOperation("New timeline resumed. Original history and downstream choices remain unchanged.") {
            // A lookup can observe a story restored by another owner after this UI's catalog.
            // Refresh only on this explicit resume action; never create/select on lookup alone.
            val saved = gateway.snapshot() ?: throw WorkspaceFailure("NotFound")
            val root = saved.stories.singleOrNull { it.story == rendered.scope.story }
                ?: throw WorkspaceFailure("NotFound")
            gateway.resumeSaved(SavedStory(rendered.scope.story, rendered.scope.branch, root.title, rendered.headRevision))
        }
    }
    internal fun stopFork() { if (!disposed) invalidateForkContext() }

    fun openBranchDeletion(rendered: ShellState = mutable.value) {
        val before = mutable.value
        if (before !== rendered || disposed || workflowBlocksActions() || before.busy || before.archiveActive ||
            before.deletionActive || before.recoveryRequired || !before.persistent) return
        val controller = branchDeletionController ?: return
        val selected = before.selectedStory ?: return
        val root = before.stories.firstOrNull { it.story == selected.story } ?: return
        if (selected.branch == root.branch) return
        diagnosticController.dismiss()
        recordController.dismiss()
        invalidateForkContext()
        publish(before.copy(deletionActive = true))
        controller.open(selected.copy(title = root.title, revision = before.revision), root.branch)
    }
    private fun branchDeletionClosed(deleted: BranchDeleted?, uncertain: Boolean) {
        if (disposed) return
        val notice = when {
            uncertain -> "Deletion could not be confirmed and may already have completed. Saved timelines refreshed from local storage."
            deleted != null -> "Timeline removed. Showing the retained saved history."
            else -> "Saved timelines refreshed from local storage."
        }
        refreshAfterDeletion(deleted != null, uncertain, notice)
    }

    fun openDeletion(rendered: ShellState = mutable.value) {
        val before = mutable.value
        if (before !== rendered || disposed || workflowBlocksActions() || before.busy || before.archiveActive ||
            before.deletionActive || before.recoveryRequired || !before.persistent) return
        val controller = deletionController ?: return
        val selected = before.selectedStory ?: return
        val root = before.stories.firstOrNull { it.story == selected.story } ?: return
        diagnosticController.dismiss()
        recordController.dismiss()
        invalidateForkContext()
        publish(before.copy(deletionActive = true))
        controller.open(root)
    }
    private fun deletionClosed(deleted: StoryDeleted?, uncertain: Boolean) {
        if (disposed) return
        val notice = when {
            uncertain -> "Deletion could not be confirmed. Check the refreshed library before trying again."
            deleted != null -> "Story and all its timelines deleted."
            else -> "Saved-story library refreshed."
        }
        refreshAfterDeletion(deleted != null, uncertain, notice)
    }

    private fun refreshAfterDeletion(confirmed: Boolean, uncertain: Boolean, notice: String) {
        val before = mutable.value
        if (confirmed || uncertain) {
            // Losing the acknowledgment can happen after commit. Clear cached history
            // before I/O. Only an authoritative refresh may reveal a surviving scope.
            publish(ShellState(busy = true, persistent = true,
                deletionRefresh = if (confirmed) DeletionRefresh.CONFIRMED else DeletionRefresh.UNCONFIRMED,
                mode = before.mode, potionOwner = "", storageLocation = before.storageLocation,
                schemaVersion = before.schemaVersion, databaseSchemaVersion = before.databaseSchemaVersion))
            navigationUpdates?.trySend(null)
        } else publish(before.copy(deletionActive = false))
        savedOperation(notice) { checkNotNull(gateway.reconcileSaved()) }
    }

    // Selection-free import requires the explicit control on a confirmed Library frame.
    fun openArchive() {
        val current = mutable.value
        if (current.selectedStory != null) openArchive(current)
    }

    fun openArchive(rendered: ShellState) {
        val before = mutable.value
        if (before !== rendered || disposed || workflowBlocksActions() || !before.canOpenArchive) return
        val controller = archiveController ?: return
        diagnosticController.dismiss()
        recordController.dismiss()
        invalidateForkContext()
        publish(before.copy(archiveActive = true))
        controller.open(before.selectedStory, before.stories)
    }
    private fun archiveClosed(imported: ArchiveImported?) {
        if (disposed) return
        val unselected = mutable.value.selectedStory == null
        publish(mutable.value.copy(archiveActive = false, catalogRefreshPending = unselected && imported == null))
        savedOperation(if (imported == null) "Saved-story library refreshed." else "Imported story opened from accepted history.") {
            val saved = if (unselected) gateway.unselectedCatalog() else checkNotNull(gateway.snapshot())
            if (imported == null) saved else {
                val selected = saved.stories.firstOrNull { it.story == imported.story && it.branch == imported.branch }
                    ?: error("Imported story unavailable")
                gateway.resumeSaved(selected)
            }
        }
    }
    internal fun beginArchiveImportPicker(rendered: ArchiveUiState): Boolean {
        if (disposed) return false
        val ticket = archiveController?.beginImportPicker(rendered) ?: return false
        archiveImportPicker = ticket
        return true
    }
    internal fun beginArchiveExportPicker(expected: ArchivePrepared, rendered: ArchiveUiState): Boolean {
        if (disposed) return false
        val ticket = archiveController?.beginExportPicker(expected, rendered) ?: return false
        archiveExportPicker = ticket
        return true
    }
    internal fun beginArchiveImportPicker(): Boolean {
        val ticket = archiveController?.beginImportPicker() ?: return false
        archiveImportPicker = ticket
        return true
    }
    internal fun completeArchiveImport(reader: (suspend () -> ByteArray)?) {
        val ticket = archiveImportPicker ?: return
        archiveImportPicker = null
        archiveController?.completeImport(ticket, reader)
    }
    internal fun archiveImportPickerFailed() {
        val ticket = archiveImportPicker ?: return
        archiveImportPicker = null
        archiveController?.pickerFailed(ticket)
    }
    internal fun beginArchiveExportPicker(expected: ArchivePrepared): Boolean {
        val ticket = archiveController?.beginExportPicker(expected) ?: return false
        archiveExportPicker = ticket
        return true
    }
    internal fun completeArchiveExport(writer: (suspend (ByteArray) -> Unit)?) {
        val ticket = archiveExportPicker ?: return
        archiveExportPicker = null
        archiveController?.completeExport(ticket, writer)
    }
    internal fun archiveExportPickerFailed() {
        val ticket = archiveExportPicker ?: return
        archiveExportPicker = null
        archiveController?.pickerFailed(ticket)
    }

    init {
        forkController?.let { controller ->
            try {
                val saved = checkNotNull(forkRecoveryStore).load()
                if (saved != null) {
                    check(saved.version == 1 && validForkInput(saved.input))
                    forkRecoveryIdentity = saved
                    mutableForkRecoveryPending.value = true
                    controller.restore(saved)
                    controller.dismiss() // Explicit opening/lookup only; never register on startup.
                }
            } catch (_: Exception) {
                mutableForkProblem.value = "The saved fork recovery hint is unavailable. Review and explicitly forget it before creating another timeline."
            }
            viewModelScope.launch(start = CoroutineStart.UNDISPATCHED) {
                controller.state.collect { current ->
                    if (!disposed) {
                        val active = mutableForkVisible.value || current.busy
                        if (mutable.value.forkActive != active) publish(mutable.value.copy(forkActive = active))
                    }
                }
            }
        }
        if (gateway.durable) {
            publish(ShellState(busy = true, persistent = true, notice = "Opening local saved stories…"))
            savedOperation("Local saved library opened.") { checkNotNull(gateway.initialize()) }
        }
    }

    private fun publishSaved(saved: SavedSnapshot, notice: String): ShellState {
        val next = mutable.value.copy(
            busy = false, preparingResponse = false, responseOwner = null, revision = saved.revision, potionOwner = saved.potionOwner,
            messages = saved.messages, persistent = true, storageLocation = saved.location,
            schemaVersion = saved.schemaVersion, stories = saved.stories, selectedStory = saved.selected,
            uncommittedDrafts = saved.uncommittedDrafts,
            rulesProfile = saved.rulesProfile,
            databaseSchemaVersion = saved.databaseSchemaVersion,
            timelines = saved.timelines,
            inventory = saved.inventory?.let { Collections.unmodifiableList(ArrayList(it)) },
            playerProfile = saved.playerProfile?.detachedCopy(),
            textProvider = saved.textProvider,
            recoveryRequired = false, checkingCancellation = false, localRestartRequired = false,
            deletionRefresh = null, catalogRefreshPending = false,
            notice = if (saved.selectionRestoreUnavailable)
                "Previously selected timeline is unavailable. Review the library before sending." else notice,
        )
        synchronizeForkContext(next)
        if (!saved.selectionRestoreUnavailable) {
            navigationUpdates?.trySend(saved.selected?.let { PlayDraftScope(it.story, it.branch) })
        }
        return next
    }

    private fun savedOperation(notice: String, checkingCancellation: Boolean = false, operation: suspend () -> SavedSnapshot?) {
        invalidateForkContext()
        recordController.dismiss()
        val ticket = ++generation
        publish(mutable.value.copy(busy = true, preparingResponse = false, responseOwner = null,
            checkingCancellation = checkingCancellation, notice = null))
        pending = viewModelScope.launch {
            try {
                val saved = operation()
                if (!disposed && ticket == generation && saved != null) publish(publishSaved(saved, notice))
            } catch (failure: Exception) {
                // A cancelled read on the current view is still an unconfirmed
                // outcome. A replaced owner or disposed view must not publish it.
                if (!disposed && ticket == generation) publish(mutable.value.savedRecoveryFailure(
                    failure, when {
                        failure !is CancellationException -> "Saved progress could not be confirmed. Retry recovery; existing saves are retained."
                        checkingCancellation -> "Cancellation could not be confirmed. Choose Recover saved progress and check the last reply before sending again."
                        else -> "Loading saved progress was interrupted. Choose Recover saved progress to try again."
                    },
                ))
                if (failure is CancellationException) throw failure
            } finally {
                if (!disposed && ticket == generation) publish(mutable.value.copy(busy = false, checkingCancellation = false, responseOwner = null))
            }
        }
    }

    /** A storage control may act only on its current displayed view and actual menu row. */
    fun recover(rendered: ShellState) {
        if (currentLibraryView(rendered) && rendered.recoveryRequired) recover()
    }

    fun resume(story: SavedStory, rendered: ShellState) {
        if (currentLibraryView(rendered) && !rendered.recoveryRequired &&
            rendered.stories.any { it === story }) resume(story)
    }

    fun resumeTimeline(timeline: SavedTimeline, rendered: ShellState) {
        if (currentLibraryView(rendered) && !rendered.recoveryRequired) resumeTimeline(timeline)
    }

    fun recover() {
        val before = mutable.value
        if (!disposed && !workflowBlocksActions() && !before.busy && !before.archiveActive &&
            !before.deletionActive && !before.localRestartRequired && gateway.durable) {
            savedOperation("Saved progress recovered.") {
                val saved = when {
                    before.deletionRefreshPending -> gateway.reconcileSaved()
                    before.catalogRefreshPending -> gateway.unselectedCatalog()
                    before.storageLocation == null -> gateway.initialize()
                    else -> gateway.recoverSaved()
                }
                checkNotNull(saved)
            }
        }
    }
    fun resume(story: SavedStory) {
        if (!disposed && !workflowBlocksActions() && !mutable.value.busy && !mutable.value.archiveActive && !mutable.value.deletionActive && !mutable.value.recoveryRequired && gateway.durable) savedOperation("Saved story resumed.") { gateway.resumeSaved(story) }
    }
    fun resumeTimeline(timeline: SavedTimeline) {
        val before = mutable.value
        if (disposed || workflowBlocksActions() || before.busy || before.archiveActive || before.deletionActive || before.recoveryRequired ||
            !before.persistent || !gateway.durable || before.selectedStory?.story != timeline.story ||
            before.timelines.none { it === timeline }) return
        val root = before.stories.firstOrNull { it.story == timeline.story } ?: return
        diagnosticController.dismiss()
        recordController.dismiss()
        savedOperation("Saved timeline resumed.") {
            gateway.resumeSaved(SavedStory(timeline.story, timeline.branch, root.title, timeline.revision))
        }
    }

    fun openDiagnostics() { if (!disposed && !workflowBlocksActions() && !mutable.value.busy && !mutable.value.archiveActive && !mutable.value.deletionActive) {
        invalidateForkContext(); recordController.dismiss(); diagnosticController.open()
    } }
    internal fun openStoryRecord(rendered: ShellState) {
        if (mutable.value === rendered) openStoryRecord()
    }

    fun openStoryRecord() {
        val current = mutable.value
        val story = current.selectedStory ?: return
        if (!disposed && !workflowBlocksActions() && gateway.storyRecords && current.persistent && !current.busy && !current.archiveActive && !current.deletionActive && !current.recoveryRequired) {
            invalidateForkContext()
            diagnosticController.dismiss()
            recordController.open(StoryRecordContext(story, current.revision))
        }
    }
    fun closeStoryRecord() { recordController.dismiss(); synchronizeForkContext() }
    fun recordSection(section: StoryRecordSection) = recordController.select(section)
    fun recordSearch(text: String) = recordController.search(text)
    fun recordPromiseFilter(filter: StoryRecordPromiseFilter) = recordController.promiseFilter(filter)
    fun recordKnowledgeFilter(filter: StoryRecordKnowledgeFilter) = recordController.knowledgeFilter(filter)
    fun focusRecordRelationship(entry: StoryRecordEntry) = recordController.focusRelationship(entry)
    fun allRecordRelationships() = recordController.allRelationships()
    fun nextRecordPage() = recordController.next()
    fun firstRecordPage() = recordController.first()
    fun retryStoryRecord() = recordController.retry()
    fun openRecordEvent(sequence: Long) = recordController.openEvent(sequence)
    fun openRecordEvent(sequence: Long, expectedContext: StoryRecordContext?) {
        if (expectedContext != null && expectedContext == storyRecord.value.context)
            recordController.openEvent(sequence)
    }
    fun openScopedRecordEvent(reference: StoryRecordScopedEvent, expectedContext: StoryRecordContext?) {
        if (expectedContext != null && expectedContext == storyRecord.value.context)
            recordController.openScopedEvent(reference)
    }
    fun backToStoryRecord() = recordController.back()
    fun retryRecordEvent() = recordController.retryEvent()

    internal fun backToStoryRecord(expected: StoryRecordEventDetail) = recordController.back(expected)
    internal fun retryRecordEvent(expected: StoryRecordEventDetail) = recordController.retryEvent(expected)

    private fun isCurrentRecordView(rendered: StoryRecordState) =
        !disposed && rendered.visible && storyRecord.value === rendered

    private fun isCurrentRecordPage(rendered: StoryRecordState) =
        rendered.eventDetail == null && isCurrentRecordView(rendered)

    fun closeStoryRecord(rendered: StoryRecordState) {
        if (isCurrentRecordView(rendered)) closeStoryRecord()
    }

    fun recordSection(section: StoryRecordSection, rendered: StoryRecordState) {
        if (isCurrentRecordPage(rendered)) recordSection(section)
    }

    fun recordSearch(text: String, rendered: StoryRecordState) {
        if (isCurrentRecordPage(rendered)) recordSearch(text)
    }

    fun recordPromiseFilter(filter: StoryRecordPromiseFilter, rendered: StoryRecordState) {
        if (isCurrentRecordPage(rendered)) recordPromiseFilter(filter)
    }
    fun recordKnowledgeFilter(filter: StoryRecordKnowledgeFilter, rendered: StoryRecordState) {
        if (isCurrentRecordPage(rendered)) recordKnowledgeFilter(filter)
    }
    fun focusRecordRelationship(entry: StoryRecordEntry, rendered: StoryRecordState) {
        if (isCurrentRecordPage(rendered)) focusRecordRelationship(entry)
    }
    fun allRecordRelationships(rendered: StoryRecordState) {
        if (isCurrentRecordPage(rendered)) allRecordRelationships()
    }

    fun nextRecordPage(rendered: StoryRecordState) {
        if (isCurrentRecordPage(rendered)) nextRecordPage()
    }

    internal fun previousRecordPage(rendered: StoryRecordState) {
        if (isCurrentRecordPage(rendered)) recordController.previous()
    }

    fun firstRecordPage(rendered: StoryRecordState) {
        if (isCurrentRecordPage(rendered)) firstRecordPage()
    }

    fun retryStoryRecord(rendered: StoryRecordState) {
        if (isCurrentRecordPage(rendered)) retryStoryRecord()
    }

    fun openRecordEvent(sequence: Long, rendered: StoryRecordState) {
        if (isCurrentRecordPage(rendered)) openRecordEvent(sequence, rendered.context)
    }

    fun openScopedRecordEvent(reference: StoryRecordScopedEvent, rendered: StoryRecordState) {
        if (isCurrentRecordPage(rendered)) openScopedRecordEvent(reference, rendered.context)
    }
    fun closeDiagnostics() { diagnosticController.dismiss(); synchronizeForkContext() }
    fun closeDiagnostics(review: DiagnosticsReview) {
        if (diagnosticController.dismiss(review)) synchronizeForkContext()
    }
    fun clearDiagnostics() = diagnosticController.clear()
    fun clearDiagnostics(review: DiagnosticsReview) { diagnosticController.clear(review) }
    fun beginDiagnosticExport() = diagnosticController.beginExport()
    fun beginDiagnosticExport(review: DiagnosticsReview) = diagnosticController.beginExport(review)
    fun diagnosticPickerFailed() = diagnosticController.pickerFailed()
    fun completeDiagnosticExport(writer: (suspend (ByteArray) -> Unit)?) = diagnosticController.completeExport(writer)

    fun setMode(mode: DemoMode) {
        if (!disposed && !workflowBlocksActions() && !mutable.value.busy && !mutable.value.archiveActive && !mutable.value.deletionActive && !mutable.value.recoveryRequired) publish(mutable.value.copy(mode = mode, notice = null))
    }

    fun submit(action: DemoAction) = submitResponse(action.description(), shortcut = action) { before ->
        gateway.respond(action, before.revision, before.mode)
    }

    /** Accept a quick action only from the frame that rendered it. */
    internal fun submit(action: DemoAction, rendered: ShellState) {
        if (mutable.value === rendered) submit(action)
    }

    /** Accept draft submission only from the frame that rendered it. */
    internal fun submitText(input: PlayInput, rendered: ShellState) {
        if (mutable.value === rendered) submitText(input)
    }

    /** A retained quick action cannot attach to a different rendered story or timeline. */
    fun submit(action: DemoAction, expectedStory: SavedStory?) {
        val selected = mutable.value.selectedStory
        if (expectedStory?.story != selected?.story || expectedStory?.branch != selected?.branch) return
        submit(action)
    }

    /** A retained UI callback cannot retarget its text after selecting another timeline. */
    fun submitText(input: PlayInput, expectedStory: SavedStory?) {
        val selected = mutable.value.selectedStory
        if (expectedStory?.story != selected?.story || expectedStory?.branch != selected?.branch) return
        submitText(input)
    }

    fun submitText(input: PlayInput) {
        if (disposed || workflowBlocksActions() || mutable.value.busy || mutable.value.archiveActive || mutable.value.deletionActive || mutable.value.recoveryRequired ||
            (gateway.durable && mutable.value.selectedStory == null)) return
        if (mutable.value.textProvider == TextProvider.UNAVAILABLE || !validPlayInput(input)) {
            publish(mutable.value.copy(notice = "Text input is unavailable or invalid. Nothing changed."))
            return
        }
        submitResponse(input.text) { before -> gateway.respondText(input, before.revision) }
    }

    private fun submitResponse(
        playerText: String,
        shortcut: DemoAction? = null,
        prepare: suspend (ShellState) -> DemoResult,
    ) {
        if (disposed || workflowBlocksActions() || mutable.value.busy || mutable.value.archiveActive || mutable.value.deletionActive || mutable.value.recoveryRequired ||
            (gateway.durable && mutable.value.selectedStory == null)) return
        invalidateForkContext()
        recordController.dismiss()
        val before = mutable.value
        val ticket = ++generation
        publish(before.copy(busy = true, preparingResponse = true, responseOwner = Any(), notice = null))
        pending = viewModelScope.launch {
            var committing = false
            var start = System.nanoTime()
            try {
                val prepared = prepare(before)
                // A cancelled/reset/obsolete session never attaches a late completion.
                if (ticket != generation || mutable.value.revision != before.revision) {
                    if (!disposed) diagnosticLog.record(DiagnosticPhase.PREPARE, DiagnosticOutcome.STALE, elapsedMillis(start))
                    return@launch
                }
                diagnosticLog.record(DiagnosticPhase.PREPARE,
                    if (prepared is DemoResult.Rejected) DiagnosticOutcome.REJECTED else DiagnosticOutcome.PREPARED,
                    elapsedMillis(start), if (prepared is DemoResult.Rejected) DiagnosticError.fromNative(prepared.category) else DiagnosticError.NONE)
                start = System.nanoTime()
                committing = prepared !is DemoResult.Rejected
                val result = if (committing) gateway.commitAsync(prepared) else prepared
                if (disposed || ticket != generation) return@launch
                val saved = if (gateway.durable) gateway.snapshot() else null
                if (disposed || ticket != generation) return@launch
                if (gateway.durable) checkNotNull(saved) { "Missing saved turn snapshot" }
                publish(when (result) {
                    is DemoResult.Accepted -> if (saved != null) publishSaved(saved, "Outcome accepted and saved by the local engine.") else before.copy(
                        revision = result.revision,
                        potionOwner = result.potionOwner,
                        messages = (before.messages + listOf(
                            SceneMessage(++messageId, playerText, true),
                            SceneMessage(++messageId, result.narration, false),
                        )).takeLast(40),
                        notice = "Outcome accepted by the local engine.",
                    )
                    is DemoResult.Rejected -> {
                        val notice = rejectionNotice(result.category, shortcut)
                        if (saved != null) publishSaved(saved, notice) else before.copy(notice = notice)
                    }
                    is DemoResult.Prepared -> error("Commit returned an unfinished operation")
                })
                if (committing) diagnosticLog.record(DiagnosticPhase.COMMIT,
                    if (result is DemoResult.Accepted) DiagnosticOutcome.ACCEPTED else DiagnosticOutcome.REJECTED,
                    elapsedMillis(start), if (result is DemoResult.Rejected) DiagnosticError.fromNative(result.category) else DiagnosticError.NONE)
            } catch (cancelled: CancellationException) {
                // Explicit Cancel retires this ticket and starts its own reconciliation.
                // Only an interrupted current owner needs to offer recovery here.
                if (!disposed && ticket == generation && gateway.durable) {
                    publish(before.savedRecoveryFailure(cancelled,
                        "The turn was interrupted. Choose Recover saved progress and check the last reply before sending again."))
                }
                if (!disposed) diagnosticLog.record(
                    if (committing) DiagnosticPhase.COMMIT else DiagnosticPhase.PREPARE,
                    if (committing) DiagnosticOutcome.UNKNOWN else DiagnosticOutcome.CANCELLED,
                    elapsedMillis(start))
                throw cancelled
            } catch (failure: Exception) {
                if (!disposed) diagnosticLog.record(if (committing) DiagnosticPhase.COMMIT else DiagnosticPhase.PREPARE,
                    if (committing) DiagnosticOutcome.UNKNOWN else DiagnosticOutcome.FAILED,
                    elapsedMillis(start), if (failure is WorkspaceFailure) DiagnosticError.fromNative(failure.category)
                        else DiagnosticError.TRANSPORT)
                if (ticket == generation) publish(when {
                    gateway.durable -> before.savedRecoveryFailure(failure,
                        "Unable to confirm the outcome. Retry recovery using the original response key; saves are retained.")
                    committing -> before.copy(recoveryRequired = true,
                        notice = "Unable to confirm the outcome. Reset this in-memory demo to continue.")
                    else -> before.copy(notice = "Response failed. Nothing changed; try again.")
                })
            } finally {
                if (ticket == generation) publish(mutable.value.copy(busy = false, preparingResponse = false, responseOwner = null))
            }
        }
    }

    /** Retained chat controls cannot cancel another response or a non-chat workflow. */
    fun cancel(rendered: ShellState) {
        val current = mutable.value
        if (disposed || current !== rendered || current.responseOwner == null ||
            !current.busy || !current.preparingResponse || workflowBlocksActions() ||
            current.archiveActive || current.deletionActive || current.recoveryRequired) return
        cancel()
    }

    fun cancel() {
        if (disposed || mutable.value.creationActive) return
        if (workflowBlocksActions()) { cancelFork(); return }
        recordController.dismiss()
        if (!mutable.value.busy) return
        // Opening storage has no cancellable turn. Closing the ViewModel still releases its handle.
        if (gateway.durable && !mutable.value.preparingResponse) return
        val start = System.nanoTime()
        generation++
        gateway.cancel()
        pending?.cancel()
        pending = null
        if (gateway.durable) {
            savedOperation("Cancellation checked. Showing the accepted saved history.", checkingCancellation = true) {
                try {
                    checkNotNull(gateway.cancelSaved()) { "Missing saved cancellation snapshot" }.also {
                        if (!disposed) diagnosticLog.record(DiagnosticPhase.CANCEL,
                            DiagnosticOutcome.COMPLETED, elapsedMillis(start))
                    }
                } catch (failure: Exception) {
                    if (!disposed) diagnosticLog.record(DiagnosticPhase.CANCEL,
                        DiagnosticOutcome.UNKNOWN, elapsedMillis(start),
                        if (failure is WorkspaceFailure) DiagnosticError.fromNative(failure.category)
                        else DiagnosticError.TRANSPORT)
                    throw failure
                }
            }
            return
        }
        publish(mutable.value.copy(busy = false, preparingResponse = false, responseOwner = null, notice = "Response cancelled. Nothing changed."))
        diagnosticLog.record(DiagnosticPhase.CANCEL, DiagnosticOutcome.COMPLETED, elapsedMillis(start))
    }

    /** The persistent UI always reviews the native starter before any write. */
    internal fun canEditPlayDraft(rendered: PlayDraftScope?): Boolean {
        val current = mutable.value
        if (disposed || workflowBlocksActions() || current.busy || current.archiveActive || current.deletionActive ||
            current.recoveryRequired || current.textProvider == TextProvider.UNAVAILABLE) return false
        if (!current.persistent) return rendered == null
        val selected = current.selectedStory ?: return false
        return rendered != null && rendered.story == selected.story && rendered.branch == selected.branch
    }

    fun startNewStory(rendered: ShellState) {
        if (mutable.value !== rendered || rendered.busy) return
        startNewStory()
    }

    fun startNewStory() {
        if (!gateway.durable) { reset(); return }
        val before = mutable.value
        if (disposed || workflowBlocksActions() || before.busy || before.archiveActive || before.deletionActive || before.recoveryRequired) return
        val controller = creationController
        if (controller == null) {
            publish(before.copy(notice = "Story setup review is unavailable. Existing stories are unchanged."))
            return
        }
        diagnosticController.dismiss(); recordController.dismiss(); invalidateForkContext()
        publish(mutable.value.copy(creationActive = true))
        controller.open()
    }
    private fun creationClosed(result: StoryCreationClose) {
        if (disposed || !mutable.value.creationActive) return
        publish(mutable.value.copy(creationActive = false))
        if (result.saved != null) {
            publish(publishSaved(result.saved, "Saved story opened. Previous stories remain in the library."))
        } else if (result.refreshRequired) {
            savedOperation("Creation may have completed. Review the refreshed library before creating another story.") { gateway.reconcileSaved() }
        } else { synchronizeForkContext() }
    }

    fun reset() {
        // A retained UI callback must not reopen a native session after onCleared.
        if (disposed || workflowBlocksActions() || mutable.value.archiveActive || mutable.value.deletionActive) return
        if (gateway.durable && (mutable.value.busy || mutable.value.recoveryRequired)) return
        val start = System.nanoTime()
        diagnosticController.dismiss()
        recordController.dismiss()
        generation++
        gateway.cancel()
        pending?.cancel()
        pending = null
        if (gateway.durable) savedOperation("New saved story created. Previous stories remain in the library.") { gateway.createSaved() }
        else { gateway.reset(); publish(ShellState()) }
        diagnosticLog.record(DiagnosticPhase.RESET, DiagnosticOutcome.COMPLETED, elapsedMillis(start))
    }

    override fun onCleared() {
        disposed = true
        creationController?.dispose()
        forkController?.dispose() // Cancel/retire before the single workspace transport closes.
        mutableForkVisible.value = false
        archiveController?.dispose()
        deletionController?.dispose()
        branchDeletionController?.dispose()
        archiveImportPicker = null
        archiveExportPicker = null
        diagnosticController.dispose()
        recordController.dispose()
        generation++
        gateway.close()
        pending?.cancel()
        pending = null
        publish(mutable.value.copy(busy = false, preparingResponse = false, responseOwner = null, forkActive = false, checkingCancellation = false, creationActive = false))
        super.onCleared()
    }
}

private fun ShellState.savedRecoveryFailure(failure: Exception, fallback: String): ShellState {
    val restart = failure is LocalInferenceUncertain
    val notice = when {
        deletionRefresh == DeletionRefresh.UNCONFIRMED -> when {
            restart -> "Deletion may already have completed. Restart LocalLore to check the library."
            failure is WorkspaceFailure && failure.category == "Full" ->
                "Deletion may already have completed. Free storage space, then choose Recover saved progress."
            else -> "Deletion may already have completed. Choose Recover saved progress to check the library."
        }
        deletionRefresh == DeletionRefresh.CONFIRMED -> when {
            restart -> "Deletion completed. Restart LocalLore to refresh the library."
            failure is WorkspaceFailure && failure.category == "Full" ->
                "Deletion completed. Free storage space, then choose Recover saved progress to refresh the library."
            else -> "Deletion completed. The library could not refresh. Choose Recover saved progress to try again."
        }
        restart -> "The outcome could not be confirmed. Restart LocalLore completely, then open the same story and timeline and check saved history before sending again."
        failure is WorkspaceFailure && failure.category == "Full" ->
            "Local storage is full. Free space, then retry recovery. Saved progress is retained."
        failure is WorkspaceFailure && failure.category == "Busy" ->
            "The local engine is busy. Wait briefly, then retry recovery. Saved progress is retained."
        else -> fallback
    }
    return copy(recoveryRequired = true, localRestartRequired = restart, notice = notice)
}

private fun DemoAction.description(): String = when (this) {
    DemoAction.GIVE_POTION -> "Give my potion to Mira."
    DemoAction.TRY_ABILITY -> "Try the unlearned blink ability."
}

private fun rejectionNotice(category: String, shortcut: DemoAction?): String = when (category) {
    "Inventory" -> if (shortcut == DemoAction.GIVE_POTION) "You no longer hold the potion. Nothing changed."
        else "The inventory rules blocked this action. Check your items and try again."
    "Ability" -> if (shortcut == DemoAction.TRY_ABILITY) "Blink is not learned. Nothing changed."
        else "The ability rules blocked this action. Check the abilities available to your character."
    "ClarificationRequired" -> "The engine needs a clearer request. Rephrase and try again."
    "Agency" -> "The proposal did not match your action. Nothing changed."
    "Malformed" -> "The response was malformed. Nothing changed; try again."
    "Provider" -> "The response failed. Nothing changed; try again."
    else -> "This response was rejected. Nothing changed; try again."
}
