# ShowSure

A Windows-first worship presenter written in native Rust with egui and eframe. This build runs the projector and a transparent OBS Browser Source from the same service order.

## Run ShowSure

Open `target\release\showsure.exe`. Use **Show** to select and publish slides, **Edit** to update playlist content, and **Setup** to configure the outputs. In **Playlists…**, create, reopen or duplicate a presentation. ShowSure autosaves presentations under `%LOCALAPPDATA%\ShowSure` and opens the last playlist when available. Media stays at the path you selected.

To install the editable sample playlist, run this from the project folder.

```powershell
.\target\release\showsure.exe --sample
```

The sample contains a welcome image, countdown, original song, offline Scripture, an eight-second MP4 with a test tone, and speaker and announcement overlays. `--data-dir <folder>` gives a rehearsal its own saved presentations and room setup. The v0.2 foundation saves to `v2/state.json` under the data folder and keeps any v0.1 files in place. With no v2 state, ShowSure opens with an empty presentation list and the built-in room defaults.

Choose **Song** in the playlist to **Paste lyrics** or **Search songs**. Use **Saved songs** offline or **Online hymns** to search the Open Hymnal Project catalog. **Add** inserts the chosen song into your playlist and saves it for offline reuse. Open **Library** in the top bar to browse all saved content. In Show, use **Grid**, **List**, and **Preview size** to adjust the slide area.

## Set up the room

1. Go to **Setup → Outputs**. Under **Physical Display**, select the Windows display and layout, apply the changes, then choose **Open Display**. Use **Identify in Windows** to match the monitor number to the screen.
2. In OBS, add a **Browser** source and paste the URL from **Setup → Outputs → Browser Output**. Use the OBS canvas width and height, such as 1920 × 1080. The default is `http://127.0.0.1:17358/`. If OBS opens the source before ShowSure is running, refresh the Browser Source after starting ShowSure.
3. Select a cue in the center grid to see it in **Preview**. Click **Go Live** or press **F5** to send it to the outputs. **Up Next** shows what follows in the published order. Use **Up/Down** to move Preview and **Page Up/Page Down** to step the published service. **F6** opens Quick Scripture. Escape closes the fullscreen projector when that window has focus.
4. Use **Clear** on the Browser Output preview in **Show** to take ShowSure off the stream. **Restore** returns the current live content. **Rehearsal** keeps cue actions in Preview. In **Setup**, choose **Lower third** for lyrics, Scripture and overlays over an OBS scene. After applying a port change, choose **Start Browser** and copy the new URL.

For live video, the projector plays sound through the Windows default playback device. To send that sound to the stream, route it through your room audio or OBS capture once. Fullscreen OBS video is muted to avoid duplicate playback.

## Start here

- [AGENTS.md](AGENTS.md) gives coding agents the project rules and live-output safeguards.
- [PLANS.md](PLANS.md) tracks the build phases, acceptance criteria, and next task.
- [Product and UI handrails](docs/PRODUCT.md) describe the operator workflow, layout, and blue and charcoal palette.
- [Agent development workflow](docs/AGENT-WORKFLOW.md) explains how to assign, review, and hand off work.

## Build

With the Windows MSVC Rust toolchain, Visual Studio C++ build tools, and a Windows SDK installed, run `cargo build --release --locked` from the project folder. `scripts/cargo.ps1` also supports the workspace-local toolchain used for the rehearsal build. See [the current handoff](PLANS.md#current-handoff) for verification and rehearsal gates.
