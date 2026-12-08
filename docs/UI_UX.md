# Operator workspaces

ShowSure has exactly three primary workspaces in a persistent navigation strip **Show**, **Edit** and **Setup**. Start in Show and restore the last editable playlist when available. Workspace selection is UI state. The live session, output adapters and media clocks continue running across transitions. Surface unsaved draft errors and preserve the draft when changing workspaces.

## Show

| Region | Contents |
| --- | --- |
| Top | Compact workspace navigation, current playlist, Preview/Live and Rehearsal status, Go Live and live navigation. Keep Blank accessible. |
| Left | Playlist and Library with visible active view, local search and built-in filters. Support inserting, reordering, duplicating and removing occurrences without editing library content. Put fast creation next to the matching filter, with quick access to Add Song and Scripture. |
| Center | Large slide grid for a multi-slide selection. Use a focused content surface for a single still, video or countdown. Keep enough cue text visible to navigate, distinguish repeated sections by occurrence, and mark the selected cue and published cue separately. |
| Right | Preview and Up Next, plus an individually named live preview and status for each configured output. Associate each whole-output Clear and Restore with its destination. Show layer controls contextually when available. |
| Bottom | Collapsible resource drawer for contextual resources such as recent media or Scripture lookup. Keep the slide grid primary when the drawer is closed. |

Opening the drawer, selecting a result, or jumping to a song section updates Preview. The keyboard path keeps the established F5 Go Live, F6 Quick Scripture, Up/Down Preview, and Page Up/Page Down live navigation unless an input owns the key. Rehearsal visibly blocks live shortcuts and controls. At laptop widths, use collapsible regions or scroll within a region. Keep state labels and live actions readable and reachable.

## Edit

Use a shared visual canvas with a context-sensitive inspector. Keep quick text editing within one action from the selected slide. Show lyrics and section order when editing a song, slide sequence and elements when editing a presentation, and composition bindings when editing a Template. Label playlist arrangement edits and shared library edits with their scope before saving.

Select an element on the canvas, drag it to move it, and drag visible handles to resize it. Map pointer movement through canvas zoom and DPI into canvas coordinates. Position and size fields in the inspector supplement direct manipulation. Template and content editing use the same selection and transform interaction. Edits update the draft canvas and Preview.

## Setup

Expose dedicated pages for **Outputs**, **Styles**, **Defaults**, **General**, **Keyboard Shortcuts**, and **Appearance** within Setup. Outputs lists named destinations and shows their status, transport settings and Style assignment when available. Provide monitor identification and the Browser Source URL. Show pending output changes as drafts. Use a deliberate apply action that states which destinations will be affected, consistent with [the output specification](OUTPUT_ARCHITECTURE.md).

## Flow acceptance

Prepare a playlist from a song paste, a reusable presentation and a Scripture result. Publish a verse, then edit its source and move through all three workspaces while the live output previews hold the published verse. Confirm live navigation follows the published copy, each destination can be cleared from its own controls, and rehearsal with the same shortcuts leaves both outputs untouched.
