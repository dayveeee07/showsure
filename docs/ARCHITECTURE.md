# Content, persistence and live-state architecture

This document defines the v0.2 contracts. [The baseline audit](../PLANS.md#r1-audit-verification) describes the existing Rust types. The current application continues through its existing entry point while adapters are introduced.

## Domain contracts

| Contract | Ownership and behavior |
| --- | --- |
| **Playlist** | A titled, ordered collection of occurrences, each with its own ID and a library item ID. The same item can occur more than once or be used in multiple playlists. A playlist owns its ordering and any occurrence-specific arrangement. Duplicating a playlist gives it and its occurrences new IDs, carries local arrangements forward and preserves shared library references. |
| **Library item** | A reusable record with an opaque stable ID, title, explicit content type and typed payload. Renaming, reordering or editing preserves identity. Creation and explicit duplication allocate new IDs. A playlist action can remove an occurrence without removing its content from the library. If library deletion is offered, restrict it while an item is referenced. |
| **Content type** | `Song`, `Presentation`, `Scripture`, `Media` and `Timer`. All is a filter across types. A song carries parsed cue text, section labels, raw paste, credits and chords. Scripture carries passage text, reference and edition. Media retains its file path and kind. Timer carries its duration. General presentations cover sermons and announcements. A legacy blank or overlay cue retains its behavior within a presentation. |
| **Presentation** | The ordered authored slides of a reusable library item. The library item provides its identity and title. An authored presentation can contain text, images, shapes and cues such as Blank and Overlay. In the current operator UI, the older term “presentation” still refers to the service playlist. |
| **Slide** | An addressable unit of authored content with a stable slide ID, title or section label, and ordered elements. Song, Scripture, media and timer payloads resolve to addressable slides. Playback intent distinguishes a normal slide from a countdown, media, blank or overlay cue. This intent travels with the slide when preparing and publishing the service. |
| **Element** | Stable ID within its owner, type-specific data, canvas bounds, draw order and opacity. The initial kinds are static or bound text, image and basic shape. Text includes font, size, color and alignment. Use the same canvas geometry for slides and Templates. |
| **Template** | A separately saved reusable composition with an ID, design canvas, element stack and typed bindings. Initial bindings include slide or lyric body, Scripture reference, timer value, and overlay title and subtitle. A missing optional binding leaves its element empty. Templates have editable full-frame and lower-third defaults. |
| **Style** | A separately saved rendering policy with a stable ID, a default Template, optional Template overrides by content type, and visibility defaults for Background, Media, Slides and Overlays. It reads source content without rewriting it. All destinations follow the same published logical slide. |
| **Output configuration** | Room-owned stable ID, display name, enabled flag, Style reference and transport settings. Physical Display, Browser Output and optional NDI are explicit transport types. [Output resolution and lifecycle](OUTPUT_ARCHITECTURE.md#destination-lifecycle) are specified separately. |
| **Published live state** | In-memory, immutable resolved publication with the planned service sequence and cursor, current slide and layer values, publication and layer revisions, and cue timing. This captures editable values and asset references at publication. It does not serialize display handles or output runtime state. A missing external file is an output fault. |

Stable IDs are persisted strings. Use typed references and validate uniqueness in their owner or record collection. Titles, list indices, paths and text equality are unsuitable as live identity.

Editing a shared library entry is explicit. An occurrence normally follows the library item at next Preview or publication. When customized, an arrangement owns a detached ordered cue copy initialized from the library. It preserves repeated occurrences and can be reset to follow the library through an explicit action. Editing its order or text writes only that playlist. The library remains reusable even when the locally arranged copy diverges.

## Live commands and ownership

- Keep editable documents and Preview, live session state, destination runtime state and persisted room settings in separate owners. The operator dispatches commands to the session and output controller. Renderers project their inputs and never mutate editable or live state.
- Selecting, editing, changing workspace, reopening content in the editor or resolving a quick cue changes Preview or draft state only. **Go Live** publishes the resolved Preview and freezes the service sequence used by **Previous Live**, **Next Live**, and **Up Next**. A quick cue can go live while preserving the planned sequence and its cursor. A published overlay can update without replacing the base slide.
- The session command boundary rejects publishing, stepping, blanking, layer and output clear/restore, and runtime configuration changes in rehearsal. Entering or leaving rehearsal does not publish. Tests should exercise the command boundary as well as UI affordances.
- Live navigation advances through the frozen snapshot even when the source has since been edited or another playlist is open. It changes the intended logical cue once per command. Output failures cannot move the cursor or alter the other destinations.
- Session state, current cue, timers, clears, and physical-window arming are process-local. Startup loads editable content and room configuration and begins with outputs idle.

## v0.2 JSON storage

ShowSure v0.1 was never deployed to production. Start v0.2 with an empty content library and the built-in Templates, Styles and room defaults. Stay with local JSON and the existing `--data-dir` override. The application uses `v2/state.json` under that root. Sample media is written under `v2/sample-media/`. The v0.1 `presentations/`, `room.json` and other files in the same root remain untouched.

One aggregate with `schema_version: 2` commits playlist/library references, Templates, Styles and room settings together. Content and room configuration are independent sections. Each save reloads the latest valid aggregate under an exclusive OS file lock, updates its section, validates IDs and references, and writes a flushed temporary file before atomically replacing the primary. A changed save backs up the last valid primary to `state.json.bak` first.

Prefer a valid primary. If it is missing or invalid, use a valid v2 backup. When returning from a backup, retain that copy during the next save. If neither file exists, use the empty defaults, including after an interrupted first write. If either file exists and neither validates, report both paths and protect the data for recovery. A primary with a recognized newer schema version requires a newer application even if its backup is readable. A busy writer surfaces a retryable error to the operator.

### Current operator adapter

- `src/core/adapter.rs` resolves v2 records into the current operator and output data. Keep the published order, cue selection and live state in the existing session. Opening or saving a playlist is an editor action.
- Create distinct IDs when adding new content. Duplicating a playlist creates fresh occurrence IDs and retains its library references and detached arrangements. A service-only cue edit detaches its arrangement. A metadata edit on a shared item creates a separate library record for that occurrence. During a lyric reparse, retain slide IDs for matching section occurrences. Direct arrangement and canvas editing come later.
- Full-frame and lower-third Templates have stable IDs. The projector and Browser use independent output IDs. The Browser Lower Third has its own Style to retain the existing media suppression while the projector Lower Third can still show media. The native and Browser renderers still draw their existing layouts while the shared composition adapter is prepared.

## Module boundaries

Keep `src/core.rs` as the façade. The models, operator adapter and JSON storage live under `src/core/` and are tested without egui. Keep the existing parser and `src/scripture.rs` lookup. Expose library/playlist resolution and session commands to `src/operator.rs`. R7 connects `src/outputs.rs` to the [composition contract](OUTPUT_ARCHITECTURE.md#composition-contract).
