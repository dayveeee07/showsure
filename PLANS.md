# Phased build plan

## Current handoff

- **Build** — Windows x64 release executable at `target/release/showsure.exe`. Build with `cargo build --release --locked` and the MSVC toolchain. This PC uses Rust and Cargo 1.100.1, Visual Studio C++ Build Tools, and the Windows SDK. The executable embeds its Windows manifest, offline Bible and sample media. [Operator setup](README.md)
- **Phases 1–3** — The Friday service path is implemented. Presentation and room setup save separately. The operator can paste and jump through songs, reuse a saved song, look up planned and Quick Scripture, run local stills and MP4s, show a countdown and overlays, rehearse, and work with the independently configured projector and OBS Browser Source.
- **Operator layout** — The blue and charcoal workspace uses rounded cards and content icons. The service order and output panels adapt to window width. Songs and Scripture use a slide grid with Standard and Compact densities. Single items get a larger canvas, with countdown duration and presets or media file controls below it. The right rail keeps the published item and cue, Projector and OBS status, Preview, Go Live, and Up Next together. Previous Live, Next Live, and Up Next follow the published service snapshot.
- **Layout evidence** — The December 8 release reopened an isolated rehearsal presentation. The maximized view showed all 12 song cues and numbered the four chorus occurrences. Selecting a chorus and editing the countdown left Verse 1 in the Live monitor and the local OBS `/state` response. After restarting, the countdown reopened at 30 seconds and Live opened idle. The smaller window showed the image and countdown canvases and both Scripture grid densities. The rehearsal PC has local screenshots `ShowSure-song-workspace.jpg` and `ShowSure-countdown-workspace.jpg` under `target/acceptance/`.
- **Desktop evidence** — On December 8, 2026, a fresh presentation was autosaved with a four-cue pasted song, reopened after restart and duplicated. The saved display and both layouts reopened with outputs idle. The native fullscreen window and OBS 33.0.3 held the live verse after Preview moved to another cue. An editor switch also preserved the live cue. Independent OBS clear exposed the colored test backdrop while the projector held its verse. The Browser Source recovered across a ShowSure restart. If OBS initially opens the source before ShowSure is running, refresh it once after startup.
- **Sample service evidence** — The native projector window rendered the welcome PNG, advancing H.264 video frames, and an announcement graphic. A per-process WASAPI meter recorded 86 nonzero samples with a 0.050175 peak while the AAC test tone played. OBS rendered the countdown, Psalm 100:1 and speaker name over its test scene and played the PNG and H.264 sample in fullscreen mode. F6 looked up John 3:16 from the bundled Bible. F5 left the original cue live during rehearsal and published the verse after rehearsal ended.
- **Automated checks** — Windows x64 release build, workspace formatting, all nine workspace tests, Clippy with warnings denied, and OBS JavaScript syntax passed.
- **Friday tradeoffs** — Songs can be reused from saved presentations. Images and MP4s are standalone cues. The OBS default lower third shows text, timer and overlays over the scene. Fullscreen OBS media is muted, and native video audio uses the Windows default playback device. Live content and projector visibility reset on restart while the saved room settings carry forward. Stage, lobby, NDI, a dedicated song catalog, and background media composition remain future work.
- **Saturday, December 12** — Run the complete service on the venue's physical projector and production OBS. Verify projector placement and unplug/reconnect behavior, production media compatibility, room and stream audio routing, and long lyrics in the actual room. The development PC had one 2560 × 1440 display. A system performance overlay appeared over native text and stills in early passes and was absent on the final launch. Use the rehearsal outcome to decide whether to run the Sunday, December 13 service on ShowSure.

## Phase 1 — Presentation and live controls

Create the native app, recent presentations, service order, local persistence, and recoverable autosave. Add Preview, Live, section cue buttons, keyboard navigation, Rehearse, and Blank. Store the selected cue separately from the live cue. Start with sample text and stills so the workflow runs immediately.

**Exit check:** Create, reorder, duplicate, close, and reopen a presentation. During the same session, selecting a different cue or presentation leaves the live cue unchanged until an explicit live command. Rehearsal sends no live changes.

## Phase 2 — A complete service

Add a song library with instant paste cleanup and arrangement controls, offline Scripture lookup and Quick Scripture, local images, MP4 playback with audio, blank items, a countdown, and simple announcements and speaker-name overlays. Support media as a cue or a background. Preserve original lyrics and repeated sections. Keep automatic output layout presets simple.

**Exit check:** Build a service with a welcome slide, song, verse, video, countdown, and overlay. Add a song from a messy paste without manual cleanup. Jump sections, cue an unplanned verse, and display or clear an overlay while the underlying item continues.

## Phase 3 — Room setup and simultaneous outputs

Ship the audience window on a selected fullscreen display and a transparent OBS Browser Source as independent destinations. Save a reusable room setup, provide clear monitor identification, and show what each destination is receiving. Give operators independent clear and layer controls. Keep extra destination types compatible with the same output model.

**Exit check:** Reopen the app, restore room settings, and run a full service on the real projector and OBS system. Check independent clears, video with sound, and OBS source reconnect. Disconnect the projector and confirm the audience window stays off the operator monitor. Check projector and OBS layouts with long lyrics.

## Phase 4 — Extra screens and migration

Add stage current and next cues with private notes and a countdown. Add a lobby mirror and an independent welcome or countdown layout. Support relevant FreeShow imports using real format fixtures. Evaluate DeckCraft's PowerPoint importer and renderer against representative church decks before committing to integration.

**Exit check:** Run simultaneous projector, OBS, stage, and lobby layouts. Verify stage notes stay on stage. Duplicate a service with room settings, reopen it, and verify any import against its original presentation or template.

## Phase 5 — NDI

Add NDI destinations for the existing audience and transparent broadcast layouts. Verify the current SDK terms and runtime packaging. Add optional audience audio and extend support to stage and lobby when needed. Configure each feed independently in Outputs.

**Exit check:** Rehearse in OBS on a separate receiver, verify feed selection, transparency, audio sync, and reconnect, and confirm NDI can run alongside local outputs. Record the tested resolution, frame rate, and hardware.
