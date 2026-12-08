# Content, persistence and live-state architecture

This document defines the v0.2 contracts. [The baseline audit](../PLANS.md#r1-audit-verification) describes the existing Rust types. The current application continues through its existing entry point while adapters are introduced.

## Domain contracts

| Contract | Ownership and behavior |
| --- | --- |
| **Playlist** | A titled, ordered collection of occurrences, each with its own ID and a library item ID. The same item can occur more than once or be used in multiple playlists. A playlist owns its ordering and any occurrence-specific arrangement. Duplicating a playlist gives it and its occurrences new IDs, carries local arrangements forward and preserves shared library references. |
| **Library item** | A reusable record with an opaque stable ID, title, explicit content type and typed payload. Renaming, reordering or editing preserves identity. Creation and explicit duplication allocate new IDs. A playlist action can remove an occurrence without removing its content from the library. If library deletion is offered, restrict it while an item is referenced. |
| **Content type** | `Song`, `Presentation`, `Scripture`, `Media` and `Timer`. All is a filter across types. A song carries parsed cue text, section labels, raw paste, credits and chords. Scripture carries passage text, reference and edition. Media retains its file path and kind. Timer carries its duration. General presentations cover sermons and announcements. A legacy blank or overlay cue retains its behavior within a presentation. |
| **Presentation** | The ordered authored slides of a reusable library item. The library item provides its identity and title. An authored presentation can contain text, images, shapes and the cue behavior required to carry the legacy content described below. Saved presentations from v0.1 used the same name for an entire service and migrate to playlists. |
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

## Backward-compatible JSON migration

### Storage and cutover

Stay with local JSON and the existing `--data-dir` override. For the initial beta, use a separate `v2/state.json` beneath the existing data root. One versioned aggregate commits playlist/library references, Templates, Styles and room settings together. Content and room configuration remain separate sections; duplicating a playlist never duplicates the room. Reserve an explicit integer `schema_version` for the v2 envelope. Legacy files have an implicit v1 shape. Reject unsupported future versions before write and report the version to the operator.

1. When a complete v2 state is absent, read legacy `presentations/<id>.json` and `room.json`. Enumerate IDs from primary and backup files, including backup-only presentations. Prefer a valid primary and fall back to the corresponding `.json.bak` for missing, malformed or invalid content. Validate legacy filename/record identity before choosing a copy, and report each recovered file. If both room files are absent, use the existing room defaults. A present record with no valid copy is a migration error and must be reported by path.
2. Convert the entire recoverable legacy graph in memory, validate IDs, references, typed values and record counts, and create a migration summary. Preserve all original legacy files. If conversion fails, surface the error, leave v2 inactive and retain the existing path for recovery. Unknown legacy values that cannot be faithfully represented stop activation and identify the affected record.
3. Serialize once to a temporary file in the v2 directory, flush it, and atomically publish the validated file. A process lock serializes v2 writers, including first-run migration. Use the existing last-known-good backup approach for subsequent saves. Test replacement and fault recovery on the Windows filesystem used for the release. A restart after an interrupted initial write retries from the legacy source. A valid v2 primary or backup is authoritative on later launches so an old import cannot overwrite new edits. If v2 files exist but neither validates, report the failure and protect them for recovery. If the primary has a recognized envelope with a newer schema version, stop rather than opening an older backup for editing.
4. The baseline remains usable against the untouched legacy data and continues writing its original file set. v0.2 edits remain in v2 storage. Rollback to v0.1 opens the saved legacy state. Keep the v2 directory available for reopening v0.2. Files created or changed by v0.1 after the v2 cutover require an explicit reconciliation design before they are merged.

### Legacy mapping

| Legacy value | v0.2 mapping |
| --- | --- |
| `Presentation { id, title, items }` | Playlist keeps the legacy service ID and title. Preserve the item and cue sequence, including empty items, repeated labels and repeated song occurrences. |
| Embedded `Item` | Create one reusable record and one playlist occurrence for each legacy occurrence. Derive namespaced IDs from the legacy playlist ID and import ordinal, and derive slide IDs from item and cue ordinals. Persist allocated identities after conversion. Re-importing identical legacy input before activation yields identical IDs. Do not merge by title or content because separate copies can be deliberate. |
| Song/item metadata | An `original` value identifies a legacy song. Preserve original text, parsed cues, chords and credits. Existing edited cue text is authoritative for those cues. Preserve cue data even for mixed or unusual legacy items. |
| Non-song cues | Use Scripture for items consisting of referenced text, Media for a standalone image or video, and Timer for a standalone countdown. Otherwise use Presentation. Preserve the complete per-cue text and reference, original path, duration, labels, blank cue and overlay semantics. Use the bundled edition for legacy Scripture authored by the bundled lookup. Retain references in mixed presentations. |
| `Room` and two `Layout` variants | Keep room name, projector device ID and Browser port. Seed distinct stable destination IDs and compatible built-in Template/Style references for the two layouts. Preserve the Browser Source URL and projector target. If the display is missing or unconfigured, hold that destination idle and surface its status. Keep startup outputs idle and preserve the existing explicit projector-open behavior. |

Use fixtures from the audited JSON schema covering a complete mixed service, repeated song sections, lyrics metadata, multiple presentations, both layouts, missing media and valid backups. Assert that conversion preserves cue order and payloads, a reopening preserves IDs and links, and failure leaves original files intact. Cover backup-only and corrupt records, an interrupted write, an unknown schema version, and a retry that avoids duplicates.

## Module boundaries

Keep `src/core.rs` as the façade during R3. Add separate model and persistence boundaries so legacy DTOs, the conversion and v2 serialization can be tested without egui. Keep the existing parser and `src/scripture.rs` lookup. Expose library/playlist resolution and session commands to `src/operator.rs`. Have `src/outputs.rs` consume published state through [the composition contract](OUTPUT_ARCHITECTURE.md#composition-contract). Freeze these record and command boundaries with the owning implementers before parallel work.
