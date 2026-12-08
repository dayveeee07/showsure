# ShowSure v0.2 product specification

ShowSure is a lightweight, native live presentation application for general-purpose events, with fast song preparation and offline Scripture for worship. A volunteer should be able to prepare a service quickly, see which destinations are live, and make deliberate changes during the service. The Windows app uses Rust, egui and eframe. Content and settings are local, and preparing or presenting a service requires no network account or internet connection.

## Operator workflow

1. **Prepare.** Create, reopen or duplicate a playlist and put library content in service order. Search locally as you type and filter by **All**, **Songs**, **Presentations**, **Scripture**, **Media**, or **Timers**. Show a creation action suited to the filter and keep frequent actions within reach. Sermons and announcements use ordinary presentations.
2. **Create.** Paste lyrics into Add Song and review the cleaned slides before saving. Use numbered slide labels for untitled lyrics and retain recognizable section names such as Verse and Chorus. Credits become metadata, and recognized chords are retained separately. Preserve uncertain lines and intentional repeats. Keep the original paste recoverable. Add Song can save the reusable entry and insert it in the current playlist. An arrangement can be edited for one playlist occurrence without changing the library item or its other uses.
3. **Prepare and cue Scripture.** Use the bundled Scripture engine for planned passages and urgent Quick Scripture. Preview the complete result, in order, before sending it live. Text that cannot fit an enabled destination must be surfaced for correction. Preserve the full lyrics and Scripture in storage.
4. **Present.** Keep Preview and Live distinct. **Go Live** publishes explicitly. **Previous Live**, **Next Live**, and **Up Next** use the published order. **Rehearse** keeps actions local. Workspace and editor changes leave the current live service running.
5. **Monitor.** See each configured destination and its live status in Show. Configure destinations in Setup. Clear an output independently, and keep the established Physical Display and OBS Browser Source workflows available.

[Operator workspaces](UI_UX.md) specifies the screen layout. [Content, storage and live-state contracts](ARCHITECTURE.md) govern ownership and publication. [Output behavior](OUTPUT_ARCHITECTURE.md) governs rendering, destination isolation and failure handling.

## Friday beta scope

Target a usable Windows beta on **Friday, December 11, 2026**. The v0.1 application already handles prepared services, live control and projector/OBS output. The R2 revision specifies v0.2. See [the baseline and roadmap](../PLANS.md) for implemented behavior, planned work and release evidence.

| Priority | Release scope |
| --- | --- |
| **P0 · mandatory** | Show, Edit and Setup navigation, consistent design system, minimal Show workspace, playlist management, searchable library and built-in filters, fast song creation, general presentation creation, offline Scripture, existing stills/MP4 and countdown support, dedicated output configuration, individual output previews, Physical Display, Browser Output, persistence and live-state safety. Whole-output clear and restore remain safety controls. |
| **P1 · validation required** | Basic visual editor with direct dragging and resizing, reusable Templates, independent Styles, image backgrounds, independent layer clearing, improved song arrangements and optional NDI with transparency. Include a P1 feature when its acceptance checks pass on the release candidate. |

Direct presentation is a possible later operating mode. Preview followed by explicit publication is the v0.2 default. Independent output pagination needs a synchronization design before adoption.

## Deferred

Advanced animations, confidence and stage displays, additional Bible translations, custom categories and tags, PowerPoint and PDF import, cloud sync, MIDI and OSC, DeckLink, LED mapping, remote control and AI features fall outside the Friday scope. Separate lobby operation and FreeShow imports also remain outside this revision.
