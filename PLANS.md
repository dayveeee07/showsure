# ShowSure v0.2 foundation and implementation roadmap

## Current handoff

- **R2** was approved and specifies the v0.2 Windows beta. The release target is **Friday, December 11, 2026**. The [product specification](docs/PRODUCT.md#friday-beta-scope) owns P0, validated P1 and deferred scope.
- **Working baseline** is `32f04e9a7f5b3f302eca195f626fd8e287404511` on `main` in `dayveeee07/showsure`. The local tree was clean and the local and remote `main` tips matched the audit when R2 started. The revision branch is `revision/v0.2-foundation`.
- **Baseline checks** passed for the Windows release build, all nine existing tests, workspace formatting, Clippy with warnings denied and OBS JavaScript syntax. The [verification record](#baseline-verification) gives the commands. The [December 8 v0.1 evidence](#historical-v01-acceptance) carries forward the earlier desktop rehearsal.
- **R3 foundation** uses [fresh v0.2 JSON storage](docs/ARCHITECTURE.md#v02-json-storage). Version 0.1 was never deployed to production, so the planned legacy migration was dropped. Existing v0.1 files stay in place. The app now runs the existing operator flow against versioned v2 records.
- **R4** implements Show, Edit and Setup on the revision branch. The operator uses pinned Inter and Phosphor, sees the selected and published slides separately, and can monitor both destinations in Show. Setup applies output drafts explicitly and disarms changed devices or endpoints. See [R4 verification](#r4-windows-rehearsal) for the workstation checks and remaining hardware gates.
- **R4 refinement** gives Library a dedicated view, adds Grid, List and size controls for numbered slide previews, and separates song paste from saved-song and optional online hymn search. The native rehearsal applied the slide controls, pasted a song, added a catalog result, reopened the playlist and checked the published Browser state. The live catalog check found 330 eligible entries from the November 2026 edition. [Catalog source and copying terms](docs/SOURCES.md#online-hymn-search)
- **Offscreen feasibility** met the 30 fps CPU target at both sizes without sustained misses. The [experiment report](docs/OFFSCREEN_FEASIBILITY.md) records the results and remaining SDK package and receiver work for R6–R8.
- **Next** is R5's playlist and library lifecycle plus a realistic mixed-service rehearsal. Carry the open physical display, production OBS and Windows system scaling checks into the Friday release gates.

## Specification ownership

| Document | Owns |
| --- | --- |
| [AGENTS.md](AGENTS.md) | Working rules, live safety references and verification responsibilities |
| [PRODUCT.md](docs/PRODUCT.md) | Product intent, operator workflows, Friday priorities and deferrals |
| [BENCHMARK.md](docs/BENCHMARK.md) | R0 reference conclusions and source links |
| [ARCHITECTURE.md](docs/ARCHITECTURE.md) | Content identity and ownership, live commands and versioned persistence |
| [UI_UX.md](docs/UI_UX.md) | Workspaces, layout, interaction and flow acceptance |
| [DESIGN_SYSTEM.md](docs/DESIGN_SYSTEM.md) | Visual tokens, component states and asset licensing |
| [OUTPUT_ARCHITECTURE.md](docs/OUTPUT_ARCHITECTURE.md) | Composition, output lifecycle, adapter transition and NDI feasibility |
| [PLANS.md](PLANS.md) | Audit and baseline evidence, sequence, implementation checks and handoff |

[README.md](README.md) remains the operating guide. [SOURCES.md](docs/SOURCES.md) records the technologies and assets actually shipped.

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
| **R2 · approved** | R0 and R1 | Authoritative product, UI, architecture, output and roadmap specifications | Docs agree on Friday scope, content ownership and live safety. | Conflicting definitions or changes to app behavior during the foundation revision |
| **R3 · completed** | R2 and shared model agreement | Stable v2 IDs and records, fresh versioned JSON, recovery and adapters for the existing operator and output paths. See `src/core/`. | Create and reopen a mixed service with stable IDs. Verify backup recovery, interrupted write handling, unchanged v0.1 files, and the existing live and rehearsal tests. | Invalid references, repeated cues lost, failed recovery, or unexpected publication after restart |
| **R4 · implemented** | R3 application adapter and design assets | Inter, Phosphor, three workspace shells, minimal Show, Setup Outputs and the existing named destination monitors. `src/operator.rs`, `src/operator/{theme,workspace,dialogs}.rs`, assets and licenses | Keyboard and pointer can reach Show, Edit and Setup. The live cue and playback continue when switching. Normal projector and Browser setup are reachable in Setup. Verify laptop and scaled layouts. | Focus conflicts, unreadable controls or rebuilding live/session owners at navigation time |
| **R5 · planned** | R3 models and R4 workflow | Playlist lifecycle, searchable type-filtered library, context creation, song paste, general presentations, offline Scripture, media and countdown. Improved arrangements are a P1 slice. `src/core.rs`, `src/scripture.rs`, `src/operator/` | Create and reopen a realistic mixed service through Show and Edit. Reuse one song across playlists and prove occurrence edits stay local. Go Live and Previous/Next still follow the published order. | Losing raw lyrics, obscuring creation, or mutating a shared song through a local arrangement |
| **R6 · planned** | R3 model, R4 Edit area, R5 content workflow, early offscreen result for renderer decisions | Shared canvas, drag/resize, inspector, editable seed Templates and Template persistence. `src/operator/`, `src/core/model.rs`, shared composition geometry | Move and resize text, shape and image elements directly at different zooms, reopen and confirm geometry. Edit a duplicate lower third without changing live output. Gate the editor and Template authoring on these checks. | DPI/zoom coordinate errors or draft Template edits leaking live |
| **R7 · planned** | R3 output IDs, R4 monitor/Setup UI, R6 composition interface | Shared composition, compatibility Templates and Styles, Physical Display and Browser adapters, real per-output preview/status and whole-output clear. P1 adds reusable Style editing, image backgrounds and per-layer clears. `src/outputs.rs`, `src/outputs/`, new composition module and operator adapters | The same logical cue feeds both destinations with their own layouts. Clear or fail one and the other stays live. Reconnect safely. Verify text, images, countdown, native MP4/audio and muted OBS media. For P1, prove background persistence and visibility/clear isolation. | Browser URL or video regression, invisible overflow, failed display placement, dropped native audio or false preview claims |
| **R8 · planned, optional for Friday** | Early feasibility result, R7 composition, pinned SDK terms/runtime and receiver | Optional Windows NDI sender and runtime diagnostics behind the output adapter. `src/outputs/ndi.rs` and Windows packaging | With the runtime installed, receive the alpha test scene in OBS on a separate machine and record pacing, overhead, simultaneous local output and reconnect. Without it, launch and present on both P0 transports. | Frame stalls, alpha artifacts, receiver compatibility or runtime distribution blockers |
| **R9 · planned** | R3–R7 mandatory paths and candidate P1 features, with R8 evidence if included | Release candidate and regression rehearsal across the app, packaging and output hardware | Pass all P0 scope and rehearsal gates below. Include only validated P1 paths and record the delivered feature set and evidence. | Releasing without persistence or venue evidence, or assuming a simulator verifies real outputs |

### Friday release gates

1. Use the R3 v2 storage path for one complete P0 service through R4–R7. Carry the measured offscreen results into the R6 and R7 renderer decisions.
2. Before Friday's release build, verify a service prepared in v0.2 through Windows startup, Show, Edit and Setup switching, playlist management, library, content creation, and restart. Prove editing and workspace changes preserve the published cue, rehearsal sends no output updates, and long lyric and Scripture content remains complete.
3. Use a physical secondary display and production-style OBS. Check placement, unplug/reconnect without operator-screen fallback, per-output preview and clearing, transparent Browser Source reconnect, audio/video behavior, timer and simultaneous operation. Run formatting, tests, lint and the release build. Record the hardware, artifact, and scope of the checks.
4. If a P1 feature misses validation, omit it from the candidate while retaining its requirements. If a P0 gate misses, record the specific blocker and keep the v0.1 build available. Venue acceptance is a separate decision for Sunday's service. The December 12 rehearsal remains the venue check if production hardware is unavailable before Friday.

### Open risks and dependencies

| Risk or dependency | Resolution |
| --- | --- |
| Interrupted Windows writes and invalid v2 state | Preserve the last valid state and verify atomic replace, backup recovery and protected failures in R3. |
| Monitor identity can change with Windows display topology | Preserve the existing hidden-window verification and test disconnect, reordering and reopen on a real secondary monitor in R7/R9. |
| Renderer differences and legacy Media Foundation child window | Share layout and layer decisions first. Require output-specific text and media parity before renderer replacement. Offscreen frames need an independent path. |
| Inter/Phosphor redistribution | Bundled Inter 4.1 and Phosphor Regular 2.1.2 with source notices and an in-app notices page. |
| NDI runtime, frame budget and alpha receiver | CPU raster and transfer fit the isolated frame budget. Verify the selected SDK terms, Windows runtime, concurrent performance and an OBS receiver in R8. |
| December 11 schedule | Prioritize the integrated P0 service, validate P1 selectively, and retain the recoverable baseline while open checks are resolved. |

## R3 foundation verification

The Windows test suite exercises the active store through the same save, reopen and room methods used by the operator. It covers mixed content, repeated songs and cues, stable IDs through reorder and edits, shared references and detached arrangements, untouched v0.1 files, a busy writer, interrupted first save, corrupt or absent primary recovery, and preservation of unreadable or newer files. Existing live, media, lyric and Scripture tests remain in the suite. The output adapters still render through the established native and Browser paths. Physical display and the OBS program mix remain venue checks.

Windows verification passed for all 15 tests, formatting, Clippy with warnings denied, the locked offline release build and OBS JavaScript syntax. The release executable opened a seven-item rehearsal sample twice using an isolated data root. The v2 state was unchanged on the second startup and the v0.1 sentinel file retained its checksum.

## R4 Windows rehearsal

- **Build and checks.** The locked offline Windows release build, workspace formatting, Clippy with warnings denied, OBS JavaScript syntax, all 16 workspace tests and the separately run desktop rehearsal passed. The release executable reopened the seven-item sample twice and served an idle Browser endpoint each time.
- **Native operator.** The desktop test starts ShowSure with a separate sample data folder and an ephemeral loopback port. It sends F5 and clicks the three workspace buttons through egui. Every capture checks that Browser Output still has Verse 1 while the Chorus remains selected. A draft display layout remains pending through workspace switches. The native framebuffer captures are in target/acceptance/r4, with Show, Edit and Setup at 1280 × 720 and at a maximized 2560 × 1369 client area.
- **Scale and layout.** The host used Windows 100% display scale. The rehearsal also captured all three workspaces at effective 125% and 150% using egui zoom in the same 1280 × 720 client area. Setup kept Apply accessible, and long lists and slide grids scroll within their panes. A Windows system-scale change and moving between monitors with different DPI remain unverified.
- **Live paths.** The Windows test verifies the actual Browser HTTP state and MP4 range endpoint. It checks stable media start time and URL across workspace switches, image delivery, countdown deadline across draft edits, Quick Scripture, published-order navigation, clear and restore, blocked rehearsal commands, port conflict preservation and explicit activation after moving the endpoint. The single-screen monitor guard rejects the operator display before arming. A physical secondary display, Media Foundation playback and audio, and the OBS program mix still need venue evidence.
- **Reproduce.** Run the commands below from the workspace in PowerShell. The second command needs an interactive Windows graphics session.

```powershell
& scripts/cargo.ps1 test --workspace --locked --offline
& scripts/cargo.ps1 test --locked --offline windows_workspace_rehearsal '--' --ignored --nocapture
```

The desktop rehearsal uses saved-song search by default. Set `SHOWSURE_REHEARSE_ONLINE=1` for the online catalog path, or run `fetches_the_open_hymnal_from_its_publisher` as an ignored test to check the catalog independently.

## Historical v0.1 acceptance

The following is the December 8 baseline handoff and earlier rehearsal evidence. [Original handoff at the audited commit](https://github.com/dayveeee07/showsure/blob/32f04e9a7f5b3f302eca195f626fd8e287404511/PLANS.md)

- **Working service and layout.** The native workspace supports service creation, autosave and duplicate, song paste and reuse from saved services, offline and Quick Scripture, stills, MP4, countdown, overlays and rehearsal. The center uses song and Scripture grids with Standard and Compact densities, then uses a larger canvas and focused controls for a single item. The rail includes Preview, Go Live, Up Next and projector/OBS status.
- **Layout rehearsal.** An isolated service showed 12 song cues and numbered four chorus occurrences. Selecting a chorus and editing its service's countdown left Verse 1 in Live and the OBS `/state` response. Restart reopened the 30-second countdown with Live idle. Smaller-window checks showed the image and countdown canvases and both Scripture densities. Local screenshots on the rehearsal PC are `target/acceptance/ShowSure-song-workspace.jpg` and `target/acceptance/ShowSure-countdown-workspace.jpg`.
- **Desktop rehearsal.** A new four-cue pasted song service autosaved, reopened and duplicated. The saved display and both layout settings reopened with outputs idle. The native fullscreen window and OBS 33.0.3 held the live verse after Preview moved and another service opened in the editor. Clearing OBS exposed the colored backdrop while the native window held its verse. An established Browser Source recovered after ShowSure restarted. OBS may need a refresh after starting ShowSure if the initially loaded source had no app server.
- **Sample media and live controls.** The native window showed the welcome PNG, advancing H.264 frames and an announcement. The per-process WASAPI meter recorded 86 nonzero samples with a 0.050175 peak from the AAC tone. OBS showed the countdown, Psalm 100:1 and speaker name over a test scene and played the PNG and H.264 sample fullscreen. F6 looked up John 3:16. F5 left the cue live during rehearsal and published the verse after rehearsal ended. OBS video was muted and native used the Windows default audio device.
- **Venue checks open.** The development PC had one 2560 × 1440 display. A system performance overlay showed over native stills and text in early passes and was absent on the final launch. On Saturday, December 12, verify the actual projector, unplug/reconnect, production media, room/stream audio and long lyrics. Use that evidence for the Sunday, December 13 service decision.
