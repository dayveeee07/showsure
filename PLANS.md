# ShowSure v0.2 foundation and implementation roadmap

## Current handoff

- **R2** specifies the v0.2 Windows beta. The release target is **Friday, December 11, 2026**. R2 changes documentation only and ends at the review boundary. The [product specification](docs/PRODUCT.md#friday-beta-scope) owns P0, validated P1 and deferred scope.
- **Working baseline** is `32f04e9a7f5b3f302eca195f626fd8e287404511` on `main` in `dayveeee07/showsure`. The local tree was clean and the local and remote `main` tips matched the audit when R2 started. The revision branch is `revision/v0.2-foundation`.
- **Baseline checks** passed for the Windows release build, all nine existing tests, workspace formatting, Clippy with warnings denied and OBS JavaScript syntax. The [verification record](#baseline-verification) gives the commands. The [December 8 v0.1 evidence](#historical-v01-acceptance) carries forward the earlier desktop rehearsal.
- **First R3 task** is the fixture-driven, read-only legacy import slice described under [R3 starting task](#r3-starting-task). It is pending review of these contracts. Follow it early with the [isolated offscreen experiment](docs/OUTPUT_ARCHITECTURE.md#early-ndi-feasibility).

## Specification ownership

| Document | Owns |
| --- | --- |
| [AGENTS.md](AGENTS.md) | Working rules, live safety references and verification responsibilities |
| [PRODUCT.md](docs/PRODUCT.md) | Product intent, operator workflows, Friday priorities and deferrals |
| [BENCHMARK.md](docs/BENCHMARK.md) | R0 reference conclusions and source links |
| [ARCHITECTURE.md](docs/ARCHITECTURE.md) | Content identity and ownership, live commands and persistence migration |
| [UI_UX.md](docs/UI_UX.md) | Workspaces, layout, interaction and flow acceptance |
| [DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md) | Visual tokens, component states and asset licensing |
| [OUTPUT_ARCHITECTURE.md](docs/OUTPUT_ARCHITECTURE.md) | Composition, output lifecycle, adapter transition and NDI feasibility |
| [PLANS.md](PLANS.md) | Audit and baseline evidence, sequence, implementation checks and handoff |

[README.md](README.md) remains the operating guide for the working v0.1 application through R2. [SOURCES.md](docs/SOURCES.md) records the technologies and assets actually shipped.

## Baseline verification

Ran on December 8, 2026 with the workspace-local Windows MSVC Rust/Cargo toolchain (Cargo 1.100.1), using the locked, cached dependencies. The working tree and audited commit had no file differences. The release build produced `target/release/showsure.exe`.

| Check | Command | Result |
| --- | --- | --- |
| Release build | `cargo build --release --locked --offline` | Passed |
| Integrated tests | `cargo test --workspace --locked --offline` | 9 passed |
| Formatting | `cargo fmt --all -- --check` | Passed |
| Clippy | `cargo clippy --workspace --all-targets --locked --offline -- -Dwarnings` | Passed |
| OBS browser script | `node --check src/outputs/obs.js` | Passed |

The tests cover lyric preservation and repetition, Scripture lookup and dataset completeness, Preview/rehearsal isolation, planned navigation around quick cues and overlays, persistence and backup recovery, projector text layout, independent OBS clearing and MP4 byte ranges. The R2 rerun used build and automated checks. Physical venue hardware and NDI remain open.

## R1 audit verification

The branch started at the exact audited commit. There were no post-audit changes to reconcile. A targeted check confirmed the existing boundaries and hazards relevant to the new contracts.

| Boundary | Existing implementation and reuse |
| --- | --- |
| Content and storage | [core.rs](src/core.rs) owns the service-level `Presentation`, embedded `Item` and cues, lyric parser, session and JSON store. Items have no independent library ID or explicit type. Primary and backup reads exist. Preserve the parser, typed cue payloads and recovery rules. [scripture.rs](src/scripture.rs) retains offline lookup and passage handling. |
| Publication | `Session` stores selection, Preview, Live and a published service-order copy. Base content and overlays have separate revisions. Reuse the snapshot behavior and rehearsal checks. The current output-local clear is OBS-specific. |
| Operator | [operator.rs](src/operator.rs) and [workspace.rs](src/operator/workspace.rs) build a single operator workspace. Output configuration lives in [dialogs.rs](src/operator/dialogs.rs). [theme.rs](src/operator/theme.rs) owns tokens and custom icons, with Segoe UI loading on Windows. Inter and Phosphor are planned. |
| Destination model | `Room` stores one projector monitor, both layouts and the OBS port. `Layout` is `Fullscreen` or `LowerThird`. Keep both existing behaviors through compatibility defaults. |
| Rendering | Native projector painting, browser/CSS and operator thumbnails are separate implementations. [windows.rs](src/outputs/windows.rs) owns monitor detection and Media Foundation child-window playback. The media path restarts on a change of base live revision and supplies no offscreen frame. Preserve the verified native and Browser paths while introducing composition. |

## Implementation sequence

Use the following order for integration. Each slice keeps the app runnable. Agree on entity IDs, serialized ownership, session commands and the composition boundary before assigning parallel edits. New module paths below are proposed ownership boundaries. Phases with P1 scope can land foundations internally while validation gates exposure in the Friday build.

| Phase and status | Depends on | Deliverable and affected modules | Acceptance | Main regression risk |
| --- | --- | --- | --- | --- |
| **R0 · completed** | Named competitor references | Research conclusions in [BENCHMARK.md](docs/BENCHMARK.md) | Each reference maps to a ShowSure product decision and states the research method. | Copying a competitor surface or treating feature research as performance data |
| **R1 · completed** | Audited Windows baseline | Source audit of `core.rs`, `operator.rs`, theme, outputs and persistence, consolidated above | Confirm audit input and compare local and remote baseline tips before revision. | Missing subsequent work or mistaking a working fallback for a future feature |
| **R2 · delivered for review** | R0 and R1 | Authoritative product, UI, architecture, output and roadmap specifications | Docs agree on Friday scope, migration and live safety. Build/tests are recorded and the revision is published for review. | Conflicting definitions or changes to app behavior during the foundation revision |
| **R3 · planned** | R2 review and shared model agreement | Models, legacy reader/converter, v2 JSON activation and live compatibility adapter. `src/core.rs`, new `src/core/model.rs` and `src/core/migration.rs`, `src/scripture.rs` and `src/sample.rs` adapters as needed | Open the legacy service normally with matching content and stable IDs after reopen. Exercise backup recovery, interrupted write and untouched legacy rollback. Verify the live step and rehearsal tests. | Lost legacy data, repeated sections collapsed, inconsistent references or an unsafe restart |
| **R4 · planned** | R3 application adapter and design assets | Inter, Phosphor, three workspace shells, minimal Show, Setup Outputs and the existing named destination monitors. `src/operator.rs`, `src/operator/{theme,workspace,dialogs}.rs`, assets and licenses | Keyboard and pointer can reach Show, Edit and Setup. The live cue and playback continue when switching. Normal projector and Browser setup are reachable in Setup. Verify laptop and scaled layouts. | Focus conflicts, unreadable controls or rebuilding live/session owners at navigation time |
| **R5 · planned** | R3 models and R4 workflow | Playlist lifecycle, searchable type-filtered library, context creation, song paste, general presentations, offline Scripture, media and countdown. Improved arrangements are a P1 slice. `src/core.rs`, `src/scripture.rs`, `src/operator/` | Create and reopen a realistic mixed service through Show and Edit. Reuse one song across playlists and prove occurrence edits stay local. Go Live and Previous/Next still follow the published order. | Losing raw lyrics, obscuring creation, or mutating a shared song through a local arrangement |
| **R6 · planned** | R3 model, R4 Edit area, R5 content workflow, early offscreen result for renderer decisions | Shared canvas, drag/resize, inspector, editable seed Templates and Template persistence. `src/operator/`, `src/core/model.rs`, shared composition geometry | Move and resize text, shape and image elements directly at different zooms, reopen and confirm geometry. Edit a duplicate lower third without changing live output. Gate the editor and Template authoring on these checks. | DPI/zoom coordinate errors or draft Template edits leaking live |
| **R7 · planned** | R3 output IDs, R4 monitor/Setup UI, R6 composition interface | Shared composition, compatibility Templates and Styles, Physical Display and Browser adapters, real per-output preview/status and whole-output clear. P1 adds reusable Style editing, image backgrounds and per-layer clears. `src/outputs.rs`, `src/outputs/`, new composition module and operator adapters | The same logical cue feeds both destinations with their own layouts. Clear or fail one and the other stays live. Reconnect safely. Verify text, images, countdown, native MP4/audio and muted OBS media. For P1, prove background persistence and visibility/clear isolation. | Browser URL or video regression, invisible overflow, failed display placement, dropped native audio or false preview claims |
| **R8 · planned, optional for Friday** | Early feasibility result, R7 composition, pinned SDK terms/runtime and receiver | Optional Windows NDI sender and runtime diagnostics behind the output adapter. `src/outputs/ndi.rs` and Windows packaging | With the runtime installed, receive the alpha test scene in OBS on a separate machine and record pacing, overhead, simultaneous local output and reconnect. Without it, launch and present on both P0 transports. | Frame stalls, alpha artifacts, receiver compatibility or runtime distribution blockers |
| **R9 · planned** | R3–R7 mandatory paths and candidate P1 features, with R8 evidence if included | Release candidate and regression rehearsal across the app, packaging and output hardware | Pass all P0 scope and rehearsal gates below. Include only validated P1 paths and record the delivered feature set and evidence. | Releasing without migration or venue evidence, or assuming a simulator verifies real outputs |

### Friday release gates

1. Integrate the R3 compatibility path first. Start the NDI offscreen experiment after the initial migration slice, while later UI and renderer decisions are still open. Direct the remaining time toward one complete P0 service through R4–R7.
2. Before Friday's release build, verify the migrated service path through Windows startup, Show, Edit and Setup switching, playlist management, library, content creation, and restart. Prove editing and workspace changes preserve the published cue, rehearsal sends no output updates, and long lyric and Scripture content remains complete.
3. Use a physical secondary display and production-style OBS. Check placement, unplug/reconnect without operator-screen fallback, per-output preview and clearing, transparent Browser Source reconnect, audio/video behavior, timer and simultaneous operation. Run formatting, tests, lint and the release build. Record the hardware, artifact, and scope of the checks.
4. If a P1 feature misses validation, omit it from the candidate while retaining its requirements. If a P0 gate misses, record the specific blocker and keep the v0.1 build available. Venue acceptance is a separate decision for Sunday's service. The December 12 rehearsal remains the venue check if production hardware is unavailable before Friday.

### Open risks and dependencies

| Risk or dependency | Resolution |
| --- | --- |
| Real-world v0.1 saves and interrupted Windows writes | Verify representative copies, back up before handoff, and exercise atomic replace, validation, backup and retry in R3. |
| Monitor identity can change with Windows display topology | Preserve the existing hidden-window verification and test disconnect, reordering and reopen on a real secondary monitor in R7/R9. |
| Renderer differences and legacy Media Foundation child window | Share layout and layer decisions first. Require output-specific text and media parity before renderer replacement. Offscreen frames need an independent path. |
| Inter/Phosphor version and notices | Pin the assets and record redistribution notices in R4. |
| NDI runtime, frame budget and alpha receiver | Run the early feasibility test and verify pinned SDK terms, Windows runtime and an OBS receiver in R8. Keep the Browser fallback available. |
| December 11 schedule | Prioritize the integrated P0 service, validate P1 selectively, and retain the recoverable baseline while open checks are resolved. |

## R3 starting task

**Implement the read-only legacy service and room conversion test.** Use a synthetic fixture in `tests/fixtures/v1/` matching the audited `presentations/<id>.json` and `room.json` shapes. Include a repeated song with raw lyrics and metadata, referenced Scripture, a still, an MP4, a timer, an overlay and a blank, plus nondefault room values. Add the v2 IDs and records in `src/core/model.rs` and the pure conversion in `src/core/migration.rs`, exposed internally from `src/core.rs`. The first end-to-end test reads the fixture and checks cue order and payloads, repeat preservation, deterministic identities and the projector/Browser settings mapped through the compatibility defaults. Cover a valid backup when the primary is unusable. Run the existing tests alongside it. Keep the application on its legacy write path for this slice. The next slice adds the v2 store and fixture-backed startup activation.

## Historical v0.1 acceptance

The following is the December 8 baseline handoff and earlier rehearsal evidence. [Original handoff at the audited commit](https://github.com/dayveeee07/showsure/blob/32f04e9a7f5b3f302eca195f626fd8e287404511/PLANS.md)

- **Working service and layout.** The native workspace supports service creation, autosave and duplicate, song paste and reuse from saved services, offline and Quick Scripture, stills, MP4, countdown, overlays and rehearsal. The center uses song and Scripture grids with Standard and Compact densities, then uses a larger canvas and focused controls for a single item. The rail includes Preview, Go Live, Up Next and projector/OBS status.
- **Layout rehearsal.** An isolated service showed 12 song cues and numbered four chorus occurrences. Selecting a chorus and editing its service's countdown left Verse 1 in Live and the OBS `/state` response. Restart reopened the 30-second countdown with Live idle. Smaller-window checks showed the image and countdown canvases and both Scripture densities. Local screenshots on the rehearsal PC are `target/acceptance/ShowSure-song-workspace.jpg` and `target/acceptance/ShowSure-countdown-workspace.jpg`.
- **Desktop rehearsal.** A new four-cue pasted song service autosaved, reopened and duplicated. The saved display and both layout settings reopened with outputs idle. The native fullscreen window and OBS 33.0.3 held the live verse after Preview moved and another service opened in the editor. Clearing OBS exposed the colored backdrop while the native window held its verse. An established Browser Source recovered after ShowSure restarted. OBS may need a refresh after starting ShowSure if the initially loaded source had no app server.
- **Sample media and live controls.** The native window showed the welcome PNG, advancing H.264 frames and an announcement. The per-process WASAPI meter recorded 86 nonzero samples with a 0.050175 peak from the AAC tone. OBS showed the countdown, Psalm 100:1 and speaker name over a test scene and played the PNG and H.264 sample fullscreen. F6 looked up John 3:16. F5 left the cue live during rehearsal and published the verse after rehearsal ended. OBS video was muted and native used the Windows default audio device.
- **Venue checks open.** The development PC had one 2560 × 1440 display. A system performance overlay showed over native stills and text in early passes and was absent on the final launch. On Saturday, December 12, verify the actual projector, unplug/reconnect, production media, room/stream audio and long lyrics. Use that evidence for the Sunday, December 13 service decision.
