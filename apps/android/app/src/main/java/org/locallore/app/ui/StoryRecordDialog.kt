/* Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0 */
package org.locallore.app.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.BoxWithConstraints
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.FlowRowScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.FilterChip
import androidx.compose.material3.HorizontalDivider
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalSoftwareKeyboardController
import androidx.compose.ui.platform.LocalWindowInfo
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import org.locallore.app.StoryRecordEntry
import org.locallore.app.StoryRecordPromiseFilter
import org.locallore.app.StoryRecordKnowledgeFilter
import org.locallore.app.StoryRecordSection
import org.locallore.app.StoryRecordState
import org.locallore.app.StoryRecordScopedEvent

/** Renders only the coordinator's player-eligible records; it cannot change story state. */
@Composable
fun StoryRecordDialog(
    state: StoryRecordState,
    onDismiss: () -> Unit,
    onSection: (StoryRecordSection) -> Unit,
    onSearch: (String) -> Unit,
    onNext: () -> Unit,
    onFirst: () -> Unit,
    onRetry: () -> Unit,
    onEvent: (Long) -> Unit = {},
    onEventBack: () -> Unit = {},
    onEventRetry: (() -> Unit)? = null,
    onScopedEvent: (StoryRecordScopedEvent) -> Unit = {},
    onPromiseFilter: (StoryRecordPromiseFilter) -> Unit = {},
    onFocusRelationship: (StoryRecordEntry) -> Unit = {},
    onAllRelationships: () -> Unit = {},
    onKnowledgeFilter: (StoryRecordKnowledgeFilter) -> Unit = {},
    onPrevious: (() -> Unit)? = null,
) {
    if (!state.visible) return
    val actionKey = RecordActionKey(state)
    val lifetime = remember { RecordDialogLifetime() }
    val currentActionKey by rememberUpdatedState(actionKey)
    val currentDetailToken by rememberUpdatedState(state.eventDetail?.viewToken)
    DisposableEffect(lifetime) { onDispose { lifetime.active = false } }
    fun act(block: () -> Unit) {
        if (lifetime.active && currentActionKey == actionKey) block()
    }
    // Retry changes the result frame without retiring this open detail's Back action.
    fun backToRecords() {
        val detail = state.eventDetail ?: return
        if (lifetime.active && currentDetailToken === detail.viewToken) onEventBack()
    }
    // A new story/head or applied query must never inherit another context's edited search.
    var searchDraft by remember(state.context, state.search, state.promiseFilter, state.relationshipTarget, state.knowledgeFilter) {
        mutableStateOf(state.search)
    }
    // Detail uses the same query. Keep the list's position while an event is open.
    val recordScrollState = key(state.context, state.section, state.search, state.cursor,
        state.promiseFilter, state.relationshipTarget, state.knowledgeFilter) {
        rememberScrollState()
    }
    val windowSize = LocalWindowInfo.current.containerSize
    val density = LocalDensity.current
    val windowWidth = with(density) { windowSize.width.toDp() }
    val windowHeight = with(density) { windowSize.height.toDp() }
    val canQuery = state.context != null && !state.loading

    val recordContent: @Composable () -> Unit = {
        Surface(
            modifier = Modifier.widthIn(max = minOf(560.dp, windowWidth * 0.94f))
                .fillMaxWidth().heightIn(max = windowHeight * 0.9f).fillMaxHeight()
                .testTag("story-record-dialog"),
            shape = MaterialTheme.shapes.large,
            color = MaterialTheme.colorScheme.surface,
            tonalElevation = 6.dp,
        ) {
            Column(
                modifier = Modifier.padding(16.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                val eventDetail = state.eventDetail
                if (eventDetail != null) {
                    StoryEventDetail(
                        detail = eventDetail,
                        context = state.context,
                        onRetry = onEventRetry?.let { retry -> { act { retry() } } },
                        actionKey = actionKey,
                        modifier = Modifier.weight(1f).fillMaxWidth(),
                    )
                    key(actionKey) {
                        OutlinedButton(
                            onClick = ::backToRecords,
                            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                                .testTag("story-event-back"),
                        ) { Text("Back to records") }
                    }
                } else Column(
                    modifier = Modifier.weight(1f).fillMaxWidth()
                        .verticalScroll(recordScrollState).testTag("story-record-content"),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    Text(
                        "Story record",
                        style = MaterialTheme.typography.titleLarge,
                        fontFamily = FontFamily.Serif,
                        modifier = Modifier.semantics { heading() },
                    )
                    state.context?.let { context ->
                        Text(context.story.title, style = MaterialTheme.typography.titleMedium)
                        Text(
                            "Accepted revision · ${context.revision}",
                            style = MaterialTheme.typography.labelLarge,
                        )
                    }
                    Text(
                        "Player-visible lens · read only",
                        style = MaterialTheme.typography.bodyMedium,
                    )
                    state.lastTurnMemory?.let {
                        Text(it, style = MaterialTheme.typography.bodySmall,
                            modifier = Modifier.testTag("story-record-memory"))
                    }
                    Text(
                        "Statements and beliefs keep their own labels. " +
                            "They do not establish world facts.",
                        style = MaterialTheme.typography.bodySmall,
                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                    )
                    key(actionKey) {
                        RecordActionRows {
                            StoryRecordSection.entries.forEach { section ->
                                FilterChip(
                                    selected = state.section == section,
                                    onClick = { act { onSection(section) } },
                                    enabled = state.context != null,
                                    label = { Text(section.label) },
                                    modifier = Modifier.weight(1f).heightIn(min = 48.dp)
                                        .testTag("story-record-section-${section.wire}"),
                                )
                            }
                        }
                    }
                    if (state.section == StoryRecordSection.KNOWLEDGE) {
                        Text("Knowledge record type", style = MaterialTheme.typography.titleSmall,
                            modifier = Modifier.semantics { heading() })
                        key(actionKey) {
                            RecordActionRows {
                                StoryRecordKnowledgeFilter.entries.forEach { filter ->
                                    FilterChip(selected = state.knowledgeFilter == filter,
                                        onClick = { act { onKnowledgeFilter(filter) } }, enabled = canQuery,
                                        label = { Text(filter.label) },
                                        modifier = Modifier.weight(1f).heightIn(min = 48.dp)
                                            .testTag("story-record-knowledge-${filter.name.lowercase()}"))
                                }
                            }
                        }
                        Text("Choose a type or search all knowledge. An observation records what was learned then; " +
                            "it may differ from current world truth.", style = MaterialTheme.typography.bodySmall)
                    }
                    if (state.section == StoryRecordSection.PROMISES) {
                        Text("Promise status", style = MaterialTheme.typography.titleSmall,
                            modifier = Modifier.semantics { heading() })
                        key(actionKey) {
                            RecordActionRows {
                                StoryRecordPromiseFilter.entries.forEach { filter ->
                                    FilterChip(
                                        selected = state.promiseFilter == filter,
                                        onClick = { act { onPromiseFilter(filter) } },
                                        enabled = canQuery,
                                        label = { Text(filter.label) },
                                        modifier = Modifier.weight(1f).heightIn(min = 48.dp)
                                            .testTag("story-record-promise-status-${filter.name.lowercase()}"),
                                    )
                                }
                            }
                        }
                        Text("Choose a status or search all promises.",
                            style = MaterialTheme.typography.bodySmall)
                    }
                    if (state.section == StoryRecordSection.RELATIONSHIPS) {
                        val target = state.relationshipTarget
                        if (target != null) {
                            Text("Focused relationship", style = MaterialTheme.typography.titleSmall,
                                modifier = Modifier.semantics { heading() })
                            Text("Target · ${target.id}", style = MaterialTheme.typography.bodyMedium,
                                modifier = Modifier.testTag("story-record-relationship-target"))
                            key(actionKey) {
                                OutlinedButton(
                                    onClick = { act { onAllRelationships() } },
                                    enabled = canQuery,
                                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                                        .testTag("story-record-all-relationships"),
                                ) { Text("All relationships") }
                            }
                        }
                        Text("How your character relates to others. Their private thoughts are not shown.",
                            style = MaterialTheme.typography.bodySmall)
                        Text("Choose a visible target to focus, or search all relationships.",
                            style = MaterialTheme.typography.bodySmall)
                    }
                    val keyboard = LocalSoftwareKeyboardController.current
                    val submitSearch: () -> Unit = {
                        if (canQuery) act {
                            keyboard?.hide()
                            onSearch(searchDraft)
                        }
                    }
                    OutlinedTextField(
                        value = searchDraft,
                        onValueChange = { text -> act { searchDraft = text } },
                        enabled = canQuery,
                        label = { Text(when (state.section) {
                            StoryRecordSection.PROMISES -> "Search all promises"
                            StoryRecordSection.RELATIONSHIPS -> "Search all relationships"
                            else -> "Search visible records"
                        }) },
                        singleLine = true,
                        keyboardOptions = KeyboardOptions(imeAction = ImeAction.Search),
                        keyboardActions = KeyboardActions(onSearch = { submitSearch() }),
                        modifier = Modifier.fillMaxWidth().testTag("story-record-search"),
                    )
                    key(actionKey) {
                        Button(
                            onClick = submitSearch,
                            enabled = canQuery,
                            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                                .testTag("story-record-search-submit"),
                        ) { Text("Search") }
                    }
                    HorizontalDivider()
                    when {
                        state.loading -> {
                            Row(
                                horizontalArrangement = Arrangement.spacedBy(12.dp),
                                verticalAlignment = Alignment.CenterVertically,
                                modifier = Modifier.testTag("story-record-loading")
                                    .semantics { liveRegion = LiveRegionMode.Polite },
                            ) {
                                CircularProgressIndicator(
                                    modifier = Modifier.size(24.dp),
                                    strokeWidth = 2.dp,
                                )
                                Text("Loading player-visible records…")
                            }
                        }
                        state.problem != null -> {
                            Text(
                                state.problem.message,
                                style = MaterialTheme.typography.bodyMedium,
                                modifier = Modifier.testTag("story-record-problem")
                                    .semantics { liveRegion = LiveRegionMode.Polite },
                            )
                            key(actionKey) {
                                OutlinedButton(
                                    onClick = { act { onRetry() } },
                                    enabled = canQuery,
                                    modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                                        .testTag("story-record-retry"),
                                ) { Text("Try again") }
                            }
                        }
                        state.context != null -> {
                            if (state.entries.isNotEmpty()) {
                                val count = if (state.total == 1) "1 visible record"
                                    else "Showing ${state.entries.size} of ${state.total} visible records"
                                Text(
                                    "Page ${state.pageNumber} · $count",
                                    style = MaterialTheme.typography.labelLarge,
                                    modifier = Modifier.testTag("story-record-page")
                                        .semantics {
                                            heading()
                                            liveRegion = LiveRegionMode.Polite
                                        },
                                )
                            }
                            state.storyTime?.let { time ->
                                Text("Story time · $time", style = MaterialTheme.typography.bodySmall)
                            }
                            if (state.entries.isEmpty()) {
                                Text(
                                    "No player-visible records match this view.",
                                    style = MaterialTheme.typography.bodyMedium,
                                    modifier = Modifier.testTag("story-record-empty")
                                        .semantics { liveRegion = LiveRegionMode.Polite },
                                )
                            }
                            state.entries.forEachIndexed { index, entry ->
                                key(actionKey, entry.key) {
                                    StoryRecordRow(entry, index,
                                        { sequence -> act { onEvent(sequence) } },
                                        { reference -> act { onScopedEvent(reference) } },
                                        if (state.relationshipTarget == null && canQuery)
                                            { entry -> act { onFocusRelationship(entry) } } else null)
                                }
                            }
                        }
                        else -> Text("No saved story is selected.")
                    }
                    if (!state.loading && state.problem == null && state.limitations.isNotEmpty()) {
                        Text(
                            "Limits of this view",
                            style = MaterialTheme.typography.titleSmall,
                            modifier = Modifier.semantics { heading() },
                        )
                        state.limitations.forEach { limitation ->
                            Text(limitation, style = MaterialTheme.typography.bodySmall)
                        }
                    }
                    key(actionKey) {
                        RecordActionRows {
                            OutlinedButton(
                                onClick = { act { onFirst() } },
                                enabled = canQuery && state.cursor != null,
                                modifier = Modifier.weight(1f).heightIn(min = 48.dp)
                                    .testTag("story-record-first"),
                            ) { Text("First page") }
                            if (onPrevious != null && state.cursor != null) {
                                OutlinedButton(
                                    onClick = { act { onPrevious() } },
                                    enabled = canQuery,
                                    modifier = Modifier.weight(1f).heightIn(min = 48.dp)
                                        .testTag("story-record-previous"),
                                ) { Text("Previous page") }
                            }
                            OutlinedButton(
                                onClick = { act { onNext() } },
                                enabled = canQuery && state.problem == null && state.nextCursor != null,
                                modifier = Modifier.weight(1f).heightIn(min = 48.dp)
                                    .testTag("story-record-next"),
                            ) { Text("Next page") }
                        }
                    }
                }
                // Dismissal remains reachable even when enlarged text fills a small window.
                key(actionKey) {
                    TextButton(
                        onClick = { act { onDismiss() } },
                        modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                            .testTag("story-record-close"),
                    ) { Text("Close") }
                }
            }
        }
    }
    Dialog(
        onDismissRequest = { if (state.eventDetail != null) backToRecords() else act(onDismiss) },
        properties = DialogProperties(usePlatformDefaultWidth = false),
    ) {
        // The dialog has its own Compose owner. Keep the screen's text scale for this record.
        CompositionLocalProvider(LocalDensity provides density, content = recordContent)
    }
}

@OptIn(ExperimentalLayoutApi::class)
@Composable
private fun RecordActionRows(content: @Composable FlowRowScope.() -> Unit) {
    BoxWithConstraints(Modifier.fillMaxWidth()) {
        val gap = 8.dp
        // Leave room for readable labels and button padding as the user's text grows.
        val minActionWidth = 128.dp * LocalDensity.current.fontScale.coerceAtLeast(1f)
        FlowRow(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(gap),
            verticalArrangement = Arrangement.spacedBy(12.dp),
            maxItemsInEachRow = if (maxWidth >= minActionWidth * 2 + gap) 2 else 1,
            content = content,
        )
    }
}

/** Retire clickable nodes when their exact record view changes, including equal-valued views. */
private class RecordActionKey(private val state: StoryRecordState) {
    override fun equals(other: Any?) = other is RecordActionKey && state === other.state
    override fun hashCode() = System.identityHashCode(state)
}

/** A removed dialog cannot regain authority if the same record instance is mounted again. */
private class RecordDialogLifetime { var active = true }

@Composable
private fun StoryRecordRow(entry: StoryRecordEntry, index: Int, onEvent: (Long) -> Unit,
    onScopedEvent: (StoryRecordScopedEvent) -> Unit,
    onFocusRelationship: ((StoryRecordEntry) -> Unit)?) {
    Column(
        modifier = Modifier.fillMaxWidth().testTag("story-record-entry-$index"),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        HorizontalDivider()
        Text(
            entry.title,
            style = MaterialTheme.typography.titleSmall,
            modifier = Modifier.semantics { heading() },
        )
        Text(entry.origin.label, style = MaterialTheme.typography.labelLarge)
        Text(entry.text, style = MaterialTheme.typography.bodyMedium)
        Text(
            if (entry.sources.isEmpty()) "Source · none recorded"
            else "Sources · ${entry.sources.joinToString(" · ")}",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        entry.relationshipTarget?.let { target ->
            if (onFocusRelationship != null) OutlinedButton(
                onClick = { onFocusRelationship(entry) },
                modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                    .testTag("story-record-focus-relationship-$index"),
            ) { Text("Focus on ${target.id}") }
        }
        // Only typed, eligible event references supplied by the coordinator become navigation.
        entry.eventSources.forEachIndexed { sourceIndex, reference ->
            OutlinedButton(
                onClick = { onEvent(reference) },
                modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                    .testTag("story-record-source-$index-$sourceIndex"),
            ) { Text("Open event #$reference") }
        }
        entry.scopedEventSources.forEachIndexed { sourceIndex, reference ->
            OutlinedButton(
                onClick = { onScopedEvent(reference) },
                modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp)
                    .testTag("story-record-scoped-source-$index-$sourceIndex"),
            ) {
                Text("Open event #${reference.sequence} · ${reference.originalScope.story} / ${reference.originalScope.branch}")
            }
        }
    }
}
