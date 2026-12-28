/* Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0 */
package org.locallore.app.ui

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.TextButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.LiveRegionMode
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.liveRegion
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.unit.dp
import org.locallore.app.MAX_PLAY_INPUT_BYTES
import org.locallore.app.PlayInput
import org.locallore.app.PlayInputKind
import org.locallore.app.TextProvider
import org.locallore.app.draftRestoreWarning
import org.locallore.app.validPlayInput

/** Edits original intent only. Submission and all gameplay changes belong to the coordinator. */
@Composable
internal fun PlayInputComposer(
    input: PlayInput,
    provider: TextProvider,
    busy: Boolean,
    recoveryRequired: Boolean,
    onKindChange: (PlayInputKind) -> Unit,
    onTextChange: (String) -> Unit,
    onExample: () -> Unit,
    sendControlKey: Any,
    onSend: (PlayInput) -> Unit,
    draftNotRestored: Boolean = false,
) {
    val enabled = !busy && !recoveryRequired && provider != TextProvider.UNAVAILABLE
    var confirmExample by remember(input, enabled) { mutableStateOf(false) }
    if (confirmExample) {
        AlertDialog(
            onDismissRequest = { confirmExample = false },
            title = { Text("Replace your draft?") },
            text = { Text("Potion example will replace your words with an Action. You can edit it before sending.") },
            confirmButton = {
                TextButton(
                    onClick = {
                        if (confirmExample) {
                            confirmExample = false
                            onExample()
                        }
                    },
                    modifier = Modifier.testTag("play-example-replace"),
                ) { Text("Replace draft") }
            },
            dismissButton = {
                TextButton(
                    onClick = { confirmExample = false },
                    modifier = Modifier.testTag("play-example-keep"),
                ) { Text("Keep draft") }
            },
        )
    }
    val valid = validPlayInput(input)
    val byteCount = input.text.toByteArray(Charsets.UTF_8).size
    val problem = if (input.text.isEmpty() || valid) null else draftRestoreWarning(input.text) ?: when {
        byteCount > MAX_PLAY_INPUT_BYTES -> "Keep text within $MAX_PLAY_INPUT_BYTES UTF-8 bytes."
        input.text.any { it.isISOControl() && it != '\n' && it != '\t' } ->
            "Text may contain new lines and tabs, but no other control characters."
        else -> "Enter an action or dialogue before sending."
    }
    Column(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        Text(
            "Write a turn",
            style = MaterialTheme.typography.titleMedium,
            modifier = Modifier.semantics { heading() },
        )
        Text(provider.label, style = MaterialTheme.typography.labelLarge,
            modifier = Modifier.testTag("play-provider"))
        Text(
            when (provider) {
                TextProvider.UNAVAILABLE -> "Text play is unavailable in this session."
                TextProvider.SCRIPTED -> "Scripted fixture accepts the potion example and literal dialogue. " +
                    "Other actions may be rejected."
                TextProvider.LOCAL -> "A local provider is configured. This does not confirm that a model is loaded."
            },
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            PlayInputKind.entries.forEach { kind ->
                FilterChip(
                    selected = input.kind == kind,
                    onClick = { onKindChange(kind) },
                    enabled = enabled,
                    label = { Text(kind.label) },
                    modifier = Modifier.weight(1f).heightIn(min = 48.dp)
                        .testTag("play-kind-${kind.wire}"),
                )
            }
        }
        Text(
            if (input.kind == PlayInputKind.DIALOGUE) {
                "Dialogue records your words as a statement, not world truth."
            } else {
                "Actions are attempts until the local engine accepts them."
            },
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        OutlinedTextField(
            value = input.text,
            onValueChange = onTextChange,
            enabled = enabled,
            label = { Text(if (input.kind == PlayInputKind.ACTION) "Your action" else "Your dialogue") },
            minLines = 3,
            maxLines = 6,
            isError = problem != null,
            modifier = Modifier.fillMaxWidth().testTag("play-input"),
        )
        Text(
            "$byteCount / $MAX_PLAY_INPUT_BYTES UTF-8 bytes · new lines and tabs allowed",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
        )
        if (draftNotRestored) Text(
            "This draft could not be restored. Enter it again before sending.",
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.onSurfaceVariant,
            modifier = Modifier.testTag("play-draft-not-restored")
                .semantics { liveRegion = LiveRegionMode.Polite },
        )
        if (problem != null) Text(
            problem,
            style = MaterialTheme.typography.bodySmall,
            color = MaterialTheme.colorScheme.error,
            modifier = Modifier.testTag("play-input-problem")
                .semantics { liveRegion = LiveRegionMode.Polite },
        )
        OutlinedButton(
            onClick = {
                if (enabled) {
                    if (input.text.isEmpty()) onExample() else confirmExample = true
                }
            },
            enabled = enabled,
            modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag("play-example"),
        ) { Text("Potion example") }
        key(sendControlKey) {
            Button(
                onClick = { if (enabled && valid) onSend(input) },
                enabled = enabled && valid,
                modifier = Modifier.fillMaxWidth().heightIn(min = 48.dp).testTag("play-send"),
            ) { Text("Send") }
        }
    }
}
