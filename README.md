# ShowSure

A Windows-first worship presenter written in native Rust with egui and eframe. This build runs the projector and a transparent OBS Browser Source from the same service order.

## Run ShowSure

Open `target\release\showsure.exe`. Choose **New Presentation**, open a saved service under **Open Recent**, or use **Duplicate Presentation**. ShowSure autosaves presentations and keeps the room setup in a separate file under `%LOCALAPPDATA%\ShowSure`. Media stays at the path you selected.

To add the editable sample service to Open Recent, run this from the project folder.

```powershell
.\target\release\showsure.exe --sample
```

The sample contains a welcome image, countdown, original song, offline Scripture, an eight-second MP4 with a test tone, and speaker and announcement overlays. `--data-dir <folder>` gives a rehearsal its own saved presentations and room setup. The v0.2 foundation saves to `v2/state.json` under the data folder and keeps any v0.1 files in place. With no v2 state, ShowSure opens with an empty presentation list and the built-in room defaults.

## Set up the room

1. In ShowSure, open **Outputs**, choose the physical projector under **Display**, then open the projector and save the room settings.
2. Open OBS and add a **Browser** source. Paste the URL shown in ShowSure. Use the OBS canvas width and height, such as 1920 × 1080. The default is `http://127.0.0.1:17358/`. If OBS opens the source before ShowSure is running, refresh the Browser Source after starting ShowSure.
3. Select a cue in the center grid to see it in **Preview**. Click **Go Live** or press **F5** to send it to the outputs. **Up Next** shows what follows in the published order. Use **Up/Down** to move Preview and **Page Up/Page Down** to step the published service. **F6** opens Quick Scripture. Escape closes the fullscreen projector when that window has focus.
4. Use **Clear OBS** to take ShowSure off the stream while the projector continues. **Restore OBS** brings back the current live content. **Rehearse** keeps cue actions in Preview. Set the OBS layout to **Lower third** for lyrics, Scripture, and overlays over your existing OBS scene.

For live video, the projector plays sound through the Windows default playback device. To send that sound to the stream, route it through your room audio or OBS capture once. Fullscreen OBS video is muted to avoid duplicate playback.

## Start here

- [AGENTS.md](AGENTS.md) gives coding agents the project rules and live-output safeguards.
- [PLANS.md](PLANS.md) tracks the build phases, acceptance criteria, and next task.
- [Product and UI handrails](docs/PRODUCT.md) describe the operator workflow, layout, and blue and charcoal palette.
- [Agent development workflow](docs/AGENT-WORKFLOW.md) explains how to assign, review, and hand off work.

## Build

With the Windows MSVC Rust toolchain, Visual Studio C++ build tools, and a Windows SDK installed, run `cargo build --release --locked` from the project folder. `scripts/cargo.ps1` also supports the workspace-local toolchain used for the rehearsal build. See [the current handoff](PLANS.md#current-handoff) for verification and rehearsal gates.
