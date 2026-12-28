/* Copyright 2026 LocalLore contributors. SPDX-License-Identifier: Apache-2.0 */
package org.locallore.app.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.selection.toggleable
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.key
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberUpdatedState
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.unit.dp
import androidx.compose.ui.window.Dialog
import androidx.compose.ui.window.DialogProperties
import org.locallore.app.*

/** Structured descriptive author forms. This editor never constructs a Seed or native IDs. */
@Composable
internal fun OriginalStoryDialog(state: OriginalStoryUiState, onDismiss: () -> Unit,
    onEdit: (OriginalStoryUiState,OriginalStoryEdit) -> Unit,
    onGenerate: (OriginalStoryUiState) -> Unit, onReview: (OriginalStoryUiState) -> Unit,
    onCreate: (OriginalStoryUiState,OriginalReview) -> Unit, exposeTestTags: Boolean) {
    val editable=!state.busy && !state.closing && !state.creating
    val input=state.input; val world=state.proposal
    val latest = rememberUpdatedState(state)
    val replacement = remember(OriginalConsent(state)) { mutableStateOf<OriginalDraftReplacement?>(null) }
    val inputIssue = OriginalStoryWire.generationIssue(input)
    val reviewIssue = when {
        world == null -> null
        inputIssue != null -> inputIssue
        !validStoryTitle(state.title) -> "Enter a save title of 1–80 characters without line breaks or outer spaces."
        state.job == null -> "Regenerate a draft before requesting another review."
        else -> OriginalStoryWire.worldIssue(world)
    }
    fun text(field: OriginalTextField,value: String,row: Int=0)=onEdit(state,OriginalStoryEdit.Text(field,value,row))
    fun select(field: OriginalSelection,value: Int,row: Int=0)=onEdit(state,OriginalStoryEdit.Select(field,value,row))
    Dialog(onDismissRequest=onDismiss,properties=DialogProperties(usePlatformDefaultWidth=false)) {
        replacement.value?.let { request ->
            DisposableEffect(request) { onDispose { request.keep() } }
            fun keepDraft() {
                request.keep()
                if (replacement.value === request) replacement.value = null
            }
            AlertDialog(
                onDismissRequest = ::keepDraft,
                title = { Text("Replace your starting world?") },
                text = {
                    Text("A new draft will replace your locations, routes, facts, beliefs and possessions. " +
                        "Your current cast will be used as hints. You will need to review the new draft before creating the story.")
                },
                dismissButton = {
                    TextButton(onClick = ::keepDraft, modifier = Modifier.testTag("original-keep-draft")) {
                        Text("Keep draft")
                    }
                },
                confirmButton = {
                    TextButton(onClick = {
                        if (replacement.value === request) {
                            replacement.value = null
                            request.accept(latest.value, onGenerate)
                        }
                    }, modifier = Modifier.testTag("original-replace-draft")) { Text("Replace draft") }
                },
            )
        }
        Surface(Modifier.fillMaxWidth(0.94f).widthIn(max=560.dp).fillMaxHeight(0.9f)
            .testTag("original-story-dialog").semantics { testTagsAsResourceId=exposeTestTags },shape=MaterialTheme.shapes.large) {
            Column(Modifier.padding(16.dp),verticalArrangement=Arrangement.spacedBy(12.dp)) {
                Column(Modifier.weight(1f).verticalScroll(rememberScrollState()),verticalArrangement=Arrangement.spacedBy(12.dp)) {
                    Text("Write an original story",style=MaterialTheme.typography.titleLarge,modifier=Modifier.semantics { heading() })
                    Text(if(state.provider=="local") "Generation uses the selected local model. Review and edit its proposal before creating."
                        else "This build uses a synthetic scripted provider. It demonstrates the flow; it is not model generation.")
                    Text("Nothing is saved before Create. Author review includes private beliefs and world truth; these are not automatically player knowledge.")
                    if(state.busy) CircularProgressIndicator()
                    state.notice?.let { Text(it,Modifier.testTag("original-story-notice").semantics { liveRegion=LiveRegionMode.Polite }) }
                    OriginalField("Premise",input.premise,"original-premise",editable) { text(OriginalTextField.PREMISE,it) }
                    OriginalField("Player name",input.playerName,"original-player-name",editable) { text(OriginalTextField.PLAYER_NAME,it) }
                    OriginalField("Player description (optional)",input.playerDescription,"original-player-description",editable) { text(OriginalTextField.PLAYER_DESCRIPTION,it) }
                    Text("Use a short premise and concise descriptions, with one paragraph per field and no line breaks or outer spaces.")
                    OriginalChoice("Rules",listOf("Fantasy","Narrative"),if(input.profile=="fantasy_v1")0 else 1,editable) {
                        select(OriginalSelection.PROFILE,it) }
                    OriginalChoice("Generated narration tone",listOf("Plain","Warm","Brisk"),listOf("plain","warm","brisk").indexOf(input.presentation.tone),editable) {
                        select(OriginalSelection.TONE,it) }
                    OriginalField("Phrases excluded from generated narration (one per line)",input.presentation.excludedPhrases.joinToString("\n"),"original-excluded-phrases",editable) {
                        text(OriginalTextField.EXCLUDED_PHRASES,it) }
                    Text("Matches literal phrases, ignoring letter case, with up to eight phrases. This does not filter broad topics or player messages.")
                    if(world==null) {
                        Text("Starting cast hints (optional, up to three)",modifier=Modifier.semantics { heading() })
                        input.cast.forEachIndexed { index,c ->
                            OriginalField("Character ${index+1} name",c.name,"original-cast-$index-name",editable) { text(OriginalTextField.CAST_NAME,it,index) }
                            OriginalField("Character ${index+1} description",c.description,"original-cast-$index-description",editable) { text(OriginalTextField.CAST_DESCRIPTION,it,index) }
                            OriginalAction("Remove character ${index+1}",editable) { onEdit(state,OriginalStoryEdit.Remove(OriginalRows.CAST,index)) }
                        }
                        if(input.cast.size<3) OriginalAction("Add cast hint",editable) { onEdit(state,OriginalStoryEdit.Add(OriginalRows.CAST)) }
                    }
                    if (world == null && inputIssue != null) OriginalGuidance(inputIssue)
                    OriginalAction(if(world==null)"Generate draft" else "Regenerate from these inputs",editable && inputIssue == null,"original-generate") {
                        if (world == null) onGenerate(state)
                        else if (replacement.value == null) replacement.value = OriginalDraftReplacement(state)
                    }
                    if(world!=null) {
                        Text("Edit the starting world",style=MaterialTheme.typography.titleMedium,modifier=Modifier.semantics { heading() })
                        val locations=world.locations.mapIndexed { i,l -> "${i+1}. ${l.name}" }
                        val actors=listOf(input.playerName)+world.characters.map { it.name }
                        world.locations.forEachIndexed { i,l ->
                            OriginalField("Location ${i+1} name",l.name,"original-location-$i-name",editable) { text(OriginalTextField.LOCATION_NAME,it,i) }
                            OriginalField("Location ${i+1} description",l.description,"original-location-$i-description",editable) { text(OriginalTextField.LOCATION_DESCRIPTION,it,i) }
                        }
                        OriginalChoice("Player starts at",locations,world.playerLocation,editable) { select(OriginalSelection.PLAYER_LOCATION,it) }
                        world.characters.forEachIndexed { i,c ->
                            OriginalField("Character ${i+1} name",c.name,"original-character-$i-name",editable) { text(OriginalTextField.CHARACTER_NAME,it,i) }
                            OriginalField("Character ${i+1} description",c.description,"original-character-$i-description",editable) { text(OriginalTextField.CHARACTER_DESCRIPTION,it,i) }
                            OriginalChoice("${c.name} starts at",locations,c.location,editable) { select(OriginalSelection.CHARACTER_LOCATION,it,i) }
                            OriginalKnownChoices("Who knows ${c.name}'s description?",actors,c.knownBy,editable) { onEdit(state,OriginalStoryEdit.ToggleKnown(OriginalKnown.CHARACTER,i,it)) }
                        }
                        Text("Travel routes (directed)",modifier=Modifier.semantics { heading() })
                        world.locations.indices.forEach { from -> world.locations.indices.filter { it!=from }.forEach { to ->
                            val route=OriginalRoute(from,to); val selected=route in world.routes
                            OriginalToggle(
                                "${world.locations[from].name} → ${world.locations[to].name}",
                                checked = selected,
                                enabled = editable && (selected || world.routes.size < 8),
                            ) { onEdit(state, OriginalStoryEdit.ToggleRoute(from, to)) }
                        } }
                        Text("World truth",modifier=Modifier.semantics { heading() })
                        world.facts.forEachIndexed { i,f ->
                            OriginalField("Fact ${i+1}",f.text,"original-fact-$i",editable) { text(OriginalTextField.FACT_TEXT,it,i) }
                            OriginalKnownChoices("Who knows fact ${i+1}?",actors,f.knownBy,editable) { onEdit(state,OriginalStoryEdit.ToggleKnown(OriginalKnown.FACT,i,it)) }
                            OriginalChoice("Discoverable at",listOf("Not location-discoverable")+locations,(f.discoverableAt?.plus(1) ?: 0),editable) {
                                select(OriginalSelection.FACT_DISCOVERABLE,it,i) }
                            OriginalAction("Remove fact ${i+1}",editable) { onEdit(state,OriginalStoryEdit.Remove(OriginalRows.FACT,i)) }
                        }
                        if(world.facts.size<8) OriginalAction("Add world fact",editable) { onEdit(state,OriginalStoryEdit.Add(OriginalRows.FACT)) }
                        Text("Private beliefs — may differ from truth",modifier=Modifier.semantics { heading() })
                        world.beliefs.forEachIndexed { i,b ->
                            OriginalChoice("Believer ${i+1}",actors,b.believer,editable) { select(OriginalSelection.BELIEF_BELIEVER,it,i) }
                            OriginalField("Belief ${i+1}",b.text,"original-belief-$i",editable) { text(OriginalTextField.BELIEF_TEXT,it,i) }
                            OriginalChoice("Confidence",listOf("Uncertain","Suspected","Believed"),listOf("uncertain","suspected","believed").indexOf(b.confidence),editable) {
                                select(OriginalSelection.BELIEF_CONFIDENCE,it,i) }
                            OriginalAction("Remove belief ${i+1}",editable) { onEdit(state,OriginalStoryEdit.Remove(OriginalRows.BELIEF,i)) }
                        }
                        if(world.beliefs.size<6) OriginalAction("Add private belief",editable) { onEdit(state,OriginalStoryEdit.Add(OriginalRows.BELIEF)) }
                        Text("Starting possessions (one each)",modifier=Modifier.semantics { heading() })
                        world.possessions.forEachIndexed { i,p ->
                            OriginalField("Possession ${i+1} name",p.name,"original-possession-$i-name",editable) { text(OriginalTextField.POSSESSION_NAME,it,i) }
                            OriginalField("Possession ${i+1} description",p.description,"original-possession-$i-description",editable) { text(OriginalTextField.POSSESSION_DESCRIPTION,it,i) }
                            OriginalChoice("Owner",actors,p.owner,editable) { select(OriginalSelection.POSSESSION_OWNER,it,i) }
                            OriginalChoice("Return obligation",listOf("None")+actors,p.returnTo?.plus(1) ?: 0,editable) { select(OriginalSelection.POSSESSION_RETURN,it,i) }
                            OriginalAction("Remove possession ${i+1}",editable) { onEdit(state,OriginalStoryEdit.Remove(OriginalRows.POSSESSION,i)) }
                        }
                        if(world.possessions.size<4) OriginalAction("Add possession",editable) { onEdit(state,OriginalStoryEdit.Add(OriginalRows.POSSESSION)) }
                    }
                    OriginalField("Save title",state.title,"original-title",editable) { text(OriginalTextField.TITLE,it) }
                    state.reviewProblem?.let { problem ->
                        Text(
                            when (problem) {
                                OriginalReviewProblem.ROUTE_REACHABILITY ->
                                    "Add travel routes so every location can be reached from the player's start. Follow the arrows in order."
                                OriginalReviewProblem.CHARACTER_SELF_KNOWLEDGE ->
                                    "Under each character's description, select that character in their own knowledge list."
                            },
                            modifier = Modifier.testTag("original-review-problem").semantics {
                                liveRegion = LiveRegionMode.Polite
                            },
                            color = MaterialTheme.colorScheme.error,
                        )
                    }
                    if (editable && reviewIssue != null) OriginalGuidance(reviewIssue)
                    if(world!=null) OriginalAction("Review changes",editable && reviewIssue == null,"original-review") { onReview(state) }
                    state.review?.let { review ->
                        Text("Reviewed starting world",modifier=Modifier.semantics { heading() })
                        review.details.forEach { Text(it) }
                        key(OriginalConsent(review)) { OriginalAction("Create",editable,"original-create") { onCreate(state,review) } }
                    }
                }
                key(OriginalConsent(state)) {
                    OriginalAction(if(state.closing)"Finishing…" else "Cancel",!state.closing,"original-cancel",onDismiss)
                }
            }
        }
    }
}
@Composable private fun OriginalGuidance(message: String) {
    Text(message, color = MaterialTheme.colorScheme.error,
        modifier = Modifier.testTag("original-form-guidance").semantics { liveRegion = LiveRegionMode.Polite })
}
@Composable private fun OriginalField(label: String,value: String,tag: String,enabled: Boolean,onValue: (String)->Unit) {
    OutlinedTextField(value=value,onValueChange=onValue,label={Text(label)},enabled=enabled,modifier=Modifier.fillMaxWidth().testTag(tag))
}
@Composable private fun OriginalAction(label: String,enabled: Boolean,tag: String="",action: ()->Unit) {
    OutlinedButton(onClick=action,enabled=enabled,modifier=Modifier.fillMaxWidth().heightIn(min=48.dp).then(if(tag.isEmpty())Modifier else Modifier.testTag(tag))) { Text(label) }
}
@Composable
private fun OriginalChoice(
    label: String,
    values: List<String>,
    selected: Int,
    enabled: Boolean,
    onValue: (Int) -> Unit,
) {
    Text(label)
    Column(Modifier.selectableGroup()) {
        values.forEachIndexed { index, value ->
            val isSelected = index == selected
            Row(
                Modifier.fillMaxWidth().heightIn(min = 48.dp)
                    .selectable(selected = isSelected, enabled = enabled, role = Role.RadioButton,
                        onClick = { onValue(index) })
                    .padding(horizontal = 12.dp, vertical = 4.dp),
                horizontalArrangement = Arrangement.spacedBy(12.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                RadioButton(selected = isSelected, enabled = enabled, onClick = null)
                Text(value)
            }
        }
    }
}

@Composable
private fun OriginalKnownChoices(
    label: String,
    actors: List<String>,
    selected: List<Int>,
    enabled: Boolean,
    onToggle: (Int) -> Unit,
) {
    Text(label)
    actors.forEachIndexed { index, name ->
        OriginalToggle(name, checked = index in selected, enabled = enabled) { onToggle(index) }
    }
}

@Composable
private fun OriginalToggle(label: String, checked: Boolean, enabled: Boolean, onToggle: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().heightIn(min = 48.dp)
            .toggleable(value = checked, enabled = enabled, role = Role.Checkbox,
                onValueChange = { onToggle() })
            .padding(horizontal = 12.dp, vertical = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(12.dp),
        verticalAlignment = Alignment.CenterVertically,
    ) {
        Checkbox(checked = checked, enabled = enabled, onCheckedChange = null)
        Text(label)
    }
}

private class OriginalConsent(private val value: Any) {
    override fun equals(other: Any?)=other is OriginalConsent && other.value===value
    override fun hashCode()=System.identityHashCode(value)
}
