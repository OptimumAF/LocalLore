/* Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0 */
package org.locallore.app.ui

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.consumeWindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.saveable.Saver
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.onClick
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.semantics.testTagsAsResourceId
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import org.locallore.app.DemoAction
import org.locallore.app.DemoMode
import org.locallore.app.PlayInput
import org.locallore.app.PlayInputKind
import org.locallore.app.PlayDraft
import org.locallore.app.PlayDraftScope
import org.locallore.app.restorePlayDraft
import org.locallore.app.savePlayDraft
import org.locallore.app.ShellState
import org.locallore.app.SavedStory
import org.locallore.app.SavedTimeline
import org.locallore.app.TextProvider
import org.locallore.app.validPlayInput
import org.locallore.app.TranscriptScope
import org.locallore.app.captureTranscript

private val PlayDraftSaver = Saver<PlayDraft, Any>(
    save = { savePlayDraft(it) },
    restore = { restorePlayDraft(it) },
)

private enum class PlayerInspector { INVENTORY, PROFILE }

/** A state-only sample surface. The coordinator owns every response and state change. */
@Composable
internal fun LocalLoreScreen(
    state: ShellState,
    onAction: (DemoAction) -> Unit,
    onMode: (DemoMode) -> Unit,
    onCancel: () -> Unit,
    onReset: () -> Unit,
    onDiagnostics: () -> Unit = {},
    onResume: (SavedStory) -> Unit = {},
    onRecover: () -> Unit = {},
    onStoryRecord: (() -> Unit)? = null,
    onText: ((PlayInput, SavedStory?) -> Unit)? = null,
    archiveAvailable: Boolean = false,
    onArchive: () -> Unit = {},
    deletionAvailable: Boolean = false,
    onDelete: () -> Unit = {},
    onTimeline: ((SavedTimeline) -> Unit)? = null,
    branchDeletionAvailable: Boolean = false,
    onDeleteTimeline: () -> Unit = {},
    forkAvailable: Boolean = false,
    forkRecoveryAvailable: Boolean = false,
    onFork: () -> Unit = {},
    exposeTestTags: Boolean = false,
    draftInteractionAllowed: (PlayDraftScope?) -> Boolean = { true },
    overlay: @Composable () -> Unit = {},
) {
    // Save only the scoped editor payload, never a pending submission or gameplay state.
    // Do not key rememberSaveable by the initially unresolved story: restoration does
    // not validate its inputs, and null -> selected would discard the pending payload.
    var playDraft by rememberSaveable(stateSaver = PlayDraftSaver) { mutableStateOf(PlayDraft()) }
    val renderedStory = state.selectedStory
    val actionBlocked = state.busy || state.archiveActive || state.deletionActive || state.forkActive ||
        state.creationActive || state.recoveryRequired || (state.persistent && renderedStory == null)
    // A value-equal refresh still replaces the owner of rendered controls.
    val renderedControlKey = ControlIdentity(state)
    val currentRenderedState by rememberUpdatedState(renderedControlKey)
    val renderedControls = remember { RenderedControlLifetime() }
    DisposableEffect(renderedControls) { onDispose { renderedControls.active = false } }
    val draftScope = if (state.persistent) renderedStory?.let { PlayDraftScope(it.story, it.branch) } else null
    val draftPending = state.awaitingDraftScope
    val observedDraft = playDraft
    val resolvedDraft = observedDraft.resolve(draftScope, draftPending)
    SideEffect {
        if (playDraft === observedDraft && playDraft != resolvedDraft) playDraft = resolvedDraft
    }
    val currentDraftScope by rememberUpdatedState(draftScope)
    val currentDraftPending by rememberUpdatedState(draftPending)
    val editorBlocked = state.busy || state.archiveActive || state.deletionActive || state.forkActive ||
        state.creationActive || state.recoveryRequired || state.textProvider == TextProvider.UNAVAILABLE ||
        (state.persistent && state.selectedStory == null)
    val currentEditorBlocked by rememberUpdatedState(editorBlocked)
    val currentDraftInteractionAllowed by rememberUpdatedState(draftInteractionAllowed)
    val playInput = if (draftPending) PlayInput(PlayInputKind.ACTION, "") else resolvedDraft.input
    val transcriptScope = when {
        !state.persistent -> TranscriptScope.Demo
        renderedStory != null -> TranscriptScope.Saved(renderedStory.story, renderedStory.branch)
        else -> null
    }
    // Capture every composition, including a caller replacing elements in the same list.
    val transcript = captureTranscript(transcriptScope, state.messages)
    // Notice, actions, diagnostics and demo controls follow the transcript, plus options.
    val transcriptNavigation = rememberTranscriptNavigation(
        transcript, 4 + (if (onText != null) 1 else 0) + (if (onStoryRecord != null) 1 else 0),
    )
    val sceneHeading = storyHeading(state)
    val inventoryScope = if (state.persistent) renderedStory?.let { PlayDraftScope(it.story, it.branch) } else null
    val inventoryEligible = inventoryScope != null && state.inventory != null && !state.recoveryRequired && !state.archiveActive &&
        !state.deletionActive && !state.forkActive && !state.creationActive
    val profileEligible = inventoryScope != null && state.playerProfile != null && !state.recoveryRequired && !state.archiveActive &&
        !state.deletionActive && !state.forkActive && !state.creationActive
    val currentInventoryScope by rememberUpdatedState(inventoryScope)
    val currentInventoryEligible by rememberUpdatedState(inventoryEligible)
    val currentProfileEligible by rememberUpdatedState(profileEligible)
    var inspector by remember(state.persistent, inventoryScope) { mutableStateOf<PlayerInspector?>(null) }
    SideEffect {
        if ((inspector == PlayerInspector.INVENTORY && !inventoryEligible) ||
            (inspector == PlayerInspector.PROFILE && !profileEligible)) inspector = null
    }
    LocalLoreTheme {
        overlay()
        if (inspector == PlayerInspector.INVENTORY && inventoryEligible) key(state.persistent, inventoryScope) {
            PlayerInventoryDialog(state.inventory) {
                if (currentInventoryScope == inventoryScope && inspector == PlayerInspector.INVENTORY) inspector = null
            }
        }
        if (inspector == PlayerInspector.PROFILE && profileEligible) key(state.persistent, inventoryScope) {
            state.playerProfile?.let { profile ->
                PlayerSelfProfileDialog(profile, state.rulesProfile, state.revision) {
                    if (currentInventoryScope == inventoryScope && inspector == PlayerInspector.PROFILE) inspector = null
                }
            }
        }
        Scaffold(containerColor = MaterialTheme.colorScheme.background) { safePadding ->
            Box(
                modifier = Modifier.fillMaxSize().padding(safePadding)
                    .consumeWindowInsets(safePadding).imePadding(),
                contentAlignment = Alignment.TopCenter,
            ) {
                Column(modifier = Modifier.widthIn(max = 760.dp).fillMaxSize()) {
                chatAnnouncement(state)?.let { announcement ->
                    Text(
                        announcement,
                        style = MaterialTheme.typography.bodyMedium,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                        maxLines = 2,
                        overflow = TextOverflow.Ellipsis,
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 24.dp, vertical = 8.dp)
                            .testTag("chat-announcement").semantics { liveRegion = LiveRegionMode.Polite },
                    )
                }
                // A single scroll surface keeps actions reachable in landscape and at large fonts.
                LazyColumn(
                    state = transcriptNavigation.listState,
                    modifier = Modifier.weight(1f).fillMaxWidth()
                        .testTag("story-list").semantics { testTagsAsResourceId = exposeTestTags },
                    contentPadding = PaddingValues(horizontal = 24.dp, vertical = 16.dp),
                    verticalArrangement = Arrangement.spacedBy(20.dp),
                ) {
                    item(key = "brand") {
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            Row(
                                modifier = Modifier.fillMaxWidth(),
                                verticalAlignment = Alignment.CenterVertically,
                            ) {
                                Text(
                                    text = "LocalLore",
                                    style = MaterialTheme.typography.headlineLarge,
                                    fontFamily = FontFamily.Serif,
                                    modifier = Modifier.weight(1f).semantics { heading() },
                                )
                                val canStart = !state.busy && !state.archiveActive && !state.deletionActive &&
                                    !state.forkActive && !state.creationActive && (!state.persistent || !state.recoveryRequired)
                                key(renderedControlKey) {
                                    TextButton(
                                        onClick = {
                                            if (canStart && renderedControls.active && currentRenderedState.value === state) onReset()
                                        },
                                        enabled = canStart,
                                        modifier = Modifier.heightIn(min = 48.dp)
                                            .testTag("reset-demo"),
                                    ) { Text(if (state.persistent) "New story" else "Reset demo") }
                                }
                            }
                            Text(
                                when (state.textProvider) {
                                    TextProvider.LOCAL -> "Local Rust engine · local inference configured"
                                    TextProvider.SCRIPTED -> "Local Rust engine · fake inference"
                                    TextProvider.UNAVAILABLE -> "Local Rust engine · text inference unavailable"
                                },
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.testTag("inference-provider"),
                            )
                            Text(
                                if (state.persistent) "Local saved progress · database schema ${state.databaseSchemaVersion ?: "opening"}"
                                    else "In-memory session · no saved progress",
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            state.storageLocation?.let { location ->
                                Text(location, style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = Modifier.testTag("storage-location"))
                            }
                            state.selectedStory?.let { story ->
                                Text("Rules · ${state.rulesProfile ?: "unknown"} · ${story.story} / ${story.branch} · head ${state.revision}",
                                    style = MaterialTheme.typography.labelSmall, color = MaterialTheme.colorScheme.onSurfaceVariant,
                                    modifier = Modifier.testTag("workspace-detail"))
                            }
                            if (state.uncommittedDrafts > 0) Text(
                                "${state.uncommittedDrafts} uncommitted response(s). They are retained outside accepted history.",
                                style = MaterialTheme.typography.bodySmall, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            if (state.persistent && state.stories.isNotEmpty()) {
                                var libraryExpanded by remember { mutableStateOf(false) }
                                var libraryOwner by remember { mutableStateOf<Any?>(null) }
                                val renderedLibraryOwner = libraryOwner
                                Box {
                                    key(ControlIdentity(state)) {
                                        TextButton(onClick = {
                                            if (renderedControls.active && currentRenderedState.value === state) {
                                                libraryOwner = Any(); libraryExpanded = true
                                            }
                                        }, enabled = !state.busy && !state.archiveActive && !state.deletionActive && !state.forkActive && !state.creationActive && !state.recoveryRequired,
                                            modifier = Modifier.testTag("saved-library")) {
                                            Text("Saved stories · ${state.stories.size} · ${state.selectedStory?.story.orEmpty()}")
                                        }
                                    }
                                    DropdownMenu(expanded = libraryExpanded && !state.busy && !state.archiveActive && !state.deletionActive && !state.forkActive && !state.creationActive && !state.recoveryRequired,
                                        onDismissRequest = {
                                            if (libraryOwner === renderedLibraryOwner) {
                                                libraryExpanded = false; libraryOwner = null
                                            }
                                        },
                                        modifier = Modifier.semantics { testTagsAsResourceId = exposeTestTags }) {
                                        state.stories.forEach { story ->
                                            key(ControlIdentity(state), ControlIdentity(story), renderedLibraryOwner) {
                                                DropdownMenuItem(text = { Text("${story.title} · ${story.story} · revision ${story.revision}") },
                                                    onClick = {
                                                        if (renderedControls.active && currentRenderedState.value === state && libraryExpanded &&
                                                            renderedLibraryOwner != null && libraryOwner === renderedLibraryOwner) {
                                                            libraryExpanded = false; libraryOwner = null
                                                            onResume(story)
                                                        }
                                                    },
                                                    modifier = Modifier.testTag("saved-story-${story.story}"))
                                            }
                                        }
                                    }
                                }
                            }
                            if (onTimeline != null && state.persistent && state.selectedStory != null && state.timelines.isNotEmpty()) {
                                var timelinesExpanded by remember(state.selectedStory.story) { mutableStateOf(false) }
                                var timelineOwner by remember(state.selectedStory.story) { mutableStateOf<Any?>(null) }
                                val renderedTimelineOwner = timelineOwner
                                val canSelect = !state.busy && !state.archiveActive && !state.deletionActive && !state.forkActive && !state.creationActive && !state.recoveryRequired
                                val selected = state.timelines.firstOrNull { it.branch == state.selectedStory.branch }
                                selected?.let { timeline ->
                                    Text("Timeline · ${timeline.branch} · " +
                                        (timeline.parentBranch?.let { "from $it at ${timeline.forkRevision}" } ?: "original") +
                                        " · revision ${timeline.revision} · ${timeline.uncommittedDrafts} uncommitted",
                                        style = MaterialTheme.typography.bodySmall)
                                }
                                Box {
                                    key(ControlIdentity(state)) {
                                        TextButton(onClick = {
                                            if (renderedControls.active && currentRenderedState.value === state) {
                                                timelineOwner = Any(); timelinesExpanded = true
                                            }
                                        }, enabled = canSelect,
                                            modifier = Modifier.heightIn(min = 48.dp).testTag("timeline-library")) {
                                            Text("Choose timeline · ${state.timelines.size}")
                                        }
                                    }
                                    DropdownMenu(expanded = timelinesExpanded && canSelect,
                                        onDismissRequest = {
                                            if (timelineOwner === renderedTimelineOwner) {
                                                timelinesExpanded = false; timelineOwner = null
                                            }
                                        },
                                        modifier = Modifier.semantics { testTagsAsResourceId = exposeTestTags }) {
                                        state.timelines.forEach { timeline ->
                                            key(ControlIdentity(state), ControlIdentity(timeline), renderedTimelineOwner) {
                                                DropdownMenuItem(text = { Text("${timeline.branch} · " +
                                                    (timeline.parentBranch?.let { "from $it at ${timeline.forkRevision}" } ?: "original") +
                                                    " · revision ${timeline.revision} · ${timeline.uncommittedDrafts} uncommitted") },
                                                    onClick = {
                                                        if (renderedControls.active && currentRenderedState.value === state && timelinesExpanded &&
                                                            renderedTimelineOwner != null && timelineOwner === renderedTimelineOwner) {
                                                            timelinesExpanded = false; timelineOwner = null
                                                            onTimeline(timeline)
                                                        }
                                                    },
                                                    modifier = Modifier.heightIn(min = 48.dp).testTag("timeline-${timeline.branch}"))
                                            }
                                        }
                                    }
                                }
                            }
                            if (forkAvailable && state.persistent && (state.selectedStory != null || forkRecoveryAvailable)) {
                                key(ControlIdentity(state)) {
                                    OutlinedButton(onClick = { if (renderedControls.active && currentRenderedState.value === state) onFork() },
                                        enabled = !state.busy && !state.archiveActive && !state.deletionActive && !state.forkActive && !state.creationActive && !state.recoveryRequired,
                                        modifier = Modifier.heightIn(min = 48.dp).testTag("fork-timeline")) {
                                        Text(if (forkRecoveryAvailable) "Recover timeline request…" else "New timeline…")
                                    }
                                }
                            }
                            if (state.forkActive) Text("Timeline review is open or finishing. Other actions are paused.",
                                style = MaterialTheme.typography.bodySmall, modifier = Modifier.testTag("fork-active"))
                            if (archiveAvailable && state.persistent) {
                                key(renderedControlKey) {
                                    OutlinedButton(onClick = {
                                        if (state.canOpenArchive && renderedControls.active && currentRenderedState.value === state) onArchive()
                                    }, enabled = state.canOpenArchive,
                                        modifier = Modifier.heightIn(min = 48.dp).testTag("story-archive")) {
                                        Text(if (state.selectedStory == null) "Import story archive" else "Story archive")
                                    }
                                }
                            }
                            if (deletionAvailable && state.persistent && state.selectedStory != null) {
                                key(renderedControlKey) {
                                    OutlinedButton(onClick = {
                                        if (renderedControls.active && currentRenderedState.value === state) onDelete()
                                    }, enabled = !actionBlocked,
                                        modifier = Modifier.heightIn(min = 48.dp).testTag("delete-story")) { Text("Delete story...") }
                                }
                            }
                            if (branchDeletionAvailable && state.persistent && state.selectedStory != null) {
                                val root = state.stories.firstOrNull { it.story == state.selectedStory.story }
                                key(renderedControlKey) {
                                    OutlinedButton(onClick = {
                                        if (renderedControls.active && currentRenderedState.value === state) onDeleteTimeline()
                                    }, enabled = !actionBlocked && root != null && state.selectedStory.branch != root.branch,
                                        modifier = Modifier.heightIn(min = 48.dp).testTag("delete-timeline")) { Text("Delete timeline...") }
                                }
                            }
                        }
                    }
                    savedLibraryStatus(state)?.let { status ->
                        item(key = "empty-library") {
                            Text(status.message, modifier = Modifier.testTag(status.tag).semantics {
                                liveRegion = LiveRegionMode.Polite
                            })
                        }
                    }
                    if (sceneHeading != null) item(key = "scene") {
                        Column(modifier = Modifier.testTag("story-heading"), verticalArrangement = Arrangement.spacedBy(12.dp)) {
                            HorizontalDivider(color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.3f))
                            Text(
                                if (state.persistent) "Saved story" else "Demo scene",
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.testTag("story-heading-kind"),
                            )
                            Text(
                                sceneHeading.title,
                                style = MaterialTheme.typography.headlineMedium,
                                fontFamily = FontFamily.Serif,
                                modifier = Modifier.testTag("story-heading-title").semantics { heading() },
                            )
                            Text(
                                sceneHeading.introduction,
                                style = MaterialTheme.typography.bodyLarge,
                                fontFamily = FontFamily.Serif,
                                modifier = Modifier.testTag("story-heading-introduction"),
                            )
                        }
                    }
                    if (!state.persistent || state.selectedStory != null) item(key = "state") {
                        Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                            if (state.persistent) key(state.persistent, inventoryScope) {
                                PlayerInventorySummary(state.inventory, inventoryEligible) {
                                    if (inventoryEligible && currentInventoryEligible && currentInventoryScope == inventoryScope)
                                        inspector = PlayerInspector.INVENTORY
                                }
                                PlayerSelfProfileSummary(state.playerProfile, profileEligible) {
                                    if (profileEligible && currentProfileEligible && currentInventoryScope == inventoryScope)
                                        inspector = PlayerInspector.PROFILE
                                }
                            } else Text(
                                "Healing potion · ${state.potionOwner}",
                                style = MaterialTheme.typography.labelLarge,
                                modifier = Modifier.testTag("potion-owner"),
                            )
                            Text(
                                "Accepted revision · ${state.revision}",
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                                modifier = Modifier.testTag("revision"),
                            )
                        }
                    }
                    items(state.messages, key = { "message-${it.id}" }) { message ->
                        Column(
                            modifier = Modifier.testTag("message-row-${message.id}"),
                            verticalArrangement = Arrangement.spacedBy(6.dp),
                        ) {
                            Text(
                                if (message.isPlayer) "You" else "Narrator",
                                modifier = Modifier.semantics { heading() }.then(
                                    if (exposeTestTags) Modifier.testTag("message-role-${message.id}") else Modifier,
                                ),
                                style = MaterialTheme.typography.labelMedium,
                                color = MaterialTheme.colorScheme.onSurfaceVariant,
                            )
                            message.address?.let { address ->
                                Text(
                                    "Addressed to · ${address.audience}" +
                                        (address.requestedSpeaker?.let { "\nAsked to answer · $it" } ?: ""),
                                    style = MaterialTheme.typography.bodySmall,
                                )
                            }
                            Text(
                                message.text,
                                modifier = Modifier.testTag("message-body-${message.id}"),
                                style = MaterialTheme.typography.bodyLarge,
                                fontFamily = if (message.isPlayer) {
                                    FontFamily.SansSerif
                                } else {
                                    FontFamily.Serif
                                },
                            )
                            message.witnessedRecall?.let {
                                Text("Recalled from this conversation · $it", style = MaterialTheme.typography.bodyMedium)
                            }
                        }
                    }
                    item(key = "notice") {
                        AnimatedVisibility(visible = state.notice != null) {
                            Text(
                                state.notice.orEmpty(),
                                style = MaterialTheme.typography.bodyMedium,
                                modifier = Modifier.testTag("notice"),
                            )
                        }
                    }
                    if (onText != null) item(key = "play-composer") {
                        // A returning scope mounts a new editor. Retained IME/semantics
                        // callbacks from the previous editor must lose their draft access.
                        key(draftScope) {
                            val composerControls = remember { RenderedControlLifetime() }
                            DisposableEffect(composerControls) {
                                onDispose { composerControls.active = false }
                            }
                            fun canEditDraft() = composerControls.active && !currentEditorBlocked &&
                                !currentDraftPending && currentDraftScope == draftScope &&
                                currentDraftInteractionAllowed(draftScope)

                            PlayInputComposer(
                                input = playInput,
                                provider = state.textProvider,
                                busy = state.busy || state.archiveActive || state.deletionActive || state.forkActive || state.creationActive ||
                                    (state.persistent && state.selectedStory == null),
                                recoveryRequired = state.recoveryRequired,
                                onKindChange = { kind ->
                                    if (canEditDraft()) {
                                        val latest = playDraft.resolve(currentDraftScope, pending = false)
                                        playDraft = latest.edit(draftScope, currentDraftScope, latest.input.copy(kind = kind))
                                    }
                                },
                                onTextChange = { text ->
                                    if (canEditDraft()) {
                                        val latest = playDraft.resolve(currentDraftScope, pending = false)
                                        playDraft = latest.edit(draftScope, currentDraftScope, latest.input.copy(text = text))
                                    }
                                },
                                onInput = { input ->
                                    if (canEditDraft()) {
                                        playDraft = playDraft.resolve(currentDraftScope, pending = false)
                                            .edit(draftScope, currentDraftScope, input)
                                    }
                                },
                                sendControlKey = renderedControlKey,
                                onSend = { _ ->
                                    if (renderedControls.active && currentRenderedState.value === state && canEditDraft()) {
                                        val latest = playDraft.resolve(currentDraftScope, pending = false).input
                                        if (validPlayInput(latest)) onText(latest, renderedStory)
                                    }
                                },
                                draftNotRestored = !draftPending && resolvedDraft.textNotRestored,
                            )
                        }
                    }
                    item(key = "actions") {
                        Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                            if (state.persistent && state.recoveryRequired && !state.localRestartRequired) key(ControlIdentity(state)) {
                                OutlinedButton(
                                    onClick = { if (renderedControls.active && currentRenderedState.value === state) onRecover() },
                                    enabled = !state.busy && !state.archiveActive && !state.deletionActive && !state.forkActive && !state.creationActive,
                                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag("recover-save"),
                                ) { Text("Recover saved progress") }
                            }
                            AnimatedVisibility(visible = state.busy) {
                                Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
                                    Row(
                                        horizontalArrangement = Arrangement.spacedBy(12.dp),
                                        verticalAlignment = Alignment.CenterVertically,
                                    ) {
                                        CircularProgressIndicator(
                                            modifier = Modifier.widthIn(max = 24.dp)
                                                .heightIn(max = 24.dp),
                                            strokeWidth = 2.dp,
                                        )
                                        Text(
                                            chatBusyStatus(state),
                                            style = MaterialTheme.typography.bodyMedium,
                                            modifier = Modifier.testTag("busy-status"),
                                        )
                                    }
                                    if (state.preparingResponse) key(ResponseCancelIdentity(state.responseOwner ?: state)) {
                                        OutlinedButton(
                                            onClick = onCancel,
                                            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                                                .testTag("cancel-turn"),
                                        ) { Text("Cancel response") }
                                    }
                                }
                            }
                            // A retained semantics action belongs to this rendered frame.
                            key(renderedControlKey) {
                                Button(
                                    onClick = {
                                        if (!actionBlocked && renderedControls.active && currentRenderedState.value === state) onAction(DemoAction.GIVE_POTION)
                                    },
                                    enabled = !actionBlocked,
                                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                                        .testTag("give-potion"),
                                ) { Text("Give potion to Mira") }
                                OutlinedButton(
                                    onClick = {
                                        if (!actionBlocked && renderedControls.active && currentRenderedState.value === state) onAction(DemoAction.TRY_ABILITY)
                                    },
                                    enabled = !actionBlocked,
                                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                                        .testTag("try-ability"),
                                ) { Text("Try unlearned ability") }
                            }
                        }
                    }
                    if (onStoryRecord != null) item(key = "story-record") {
                        val recordEnabled = state.persistent && !actionBlocked
                        key(renderedControlKey) {
                            OutlinedButton(
                                onClick = {
                                    if (recordEnabled && renderedControls.active && currentRenderedState.value === state)
                                        onStoryRecord()
                                },
                                enabled = recordEnabled,
                                modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                                    .testTag("story-record-open"),
                            ) { Text("Story record") }
                        }
                    }
                    item(key = "diagnostics") {
                        TextButton(onClick = onDiagnostics, enabled = !state.busy && !state.archiveActive && !state.deletionActive && !state.forkActive && !state.creationActive,
                            modifier = Modifier.heightIn(min = 48.dp).testTag("open-diagnostics")) {
                            Text("Local diagnostics")
                        }
                    }
                    item(key = "demo-controls") {
                        DemoResponses(state.mode, state.busy || state.archiveActive || state.deletionActive || state.forkActive || state.creationActive || state.recoveryRequired || (state.persistent && state.selectedStory == null), onMode)
                    }
                }
                if (transcriptNavigation.showLatest) {
                    Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                        transcriptNavigation.replyStart?.let { goToStart ->
                            TextButton(
                                onClick = goToStart,
                                modifier = Modifier.weight(1.4f).heightIn(min = 48.dp)
                                    .testTag("transcript-reply-start")
                                    .semantics { onClick(label = "Read the latest reply from the start", action = null) },
                            ) { Text("Reply start") }
                        }
                        TextButton(
                            onClick = transcriptNavigation.latest,
                            modifier = Modifier.weight(1f).heightIn(min = 48.dp)
                                .testTag("transcript-latest")
                                .semantics { onClick(label = "Jump to the end of the latest message", action = null) },
                        ) { Text("Latest") }
                    }
                }
                }
            }
        }
    }
}

@Composable
private fun DemoResponses(mode: DemoMode, busy: Boolean, onMode: (DemoMode) -> Unit) {
    var expanded by remember { mutableStateOf(false) }
    Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
        HorizontalDivider(color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = 0.3f))
        Box {
            TextButton(
                onClick = { expanded = true },
                enabled = !busy,
                modifier = Modifier.heightIn(min = 48.dp).testTag("mode-menu"),
            ) { Text("Demo responses · ${mode.label()}") }
            DropdownMenu(expanded = expanded && !busy, onDismissRequest = { expanded = false }) {
                DemoMode.entries.forEach { option ->
                    DropdownMenuItem(
                        text = { Text(option.label()) },
                        onClick = {
                            expanded = false
                            onMode(option)
                        },
                        modifier = Modifier.heightIn(min = 48.dp).testTag("mode-${option.name}"),
                    )
                }
            }
        }
    }
}

private fun DemoMode.label(): String = when (this) {
    DemoMode.ACCEPTED -> "Normal"
    DemoMode.MALFORMED -> "Malformed"
    DemoMode.REJECTED -> "Rejected"
    DemoMode.DELAYED -> "Delayed"
    DemoMode.FAILED -> "Failure"
}

/** Retire only the response Cancel node; keep the composer and transcript intact. */
private class ResponseCancelIdentity(private val value: Any) {
    override fun equals(other: Any?) = other is ResponseCancelIdentity && other.value === value
    override fun hashCode() = System.identityHashCode(value)
}

private class ControlIdentity(val value: Any) {
    override fun equals(other: Any?) = other is ControlIdentity && other.value === value
    override fun hashCode() = System.identityHashCode(value)
}

/** Event callbacks from a disposed Screen must not borrow a surviving ViewModel. */
private class RenderedControlLifetime { var active = true }
