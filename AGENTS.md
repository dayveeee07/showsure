# Agent instructions

ShowSure is a Windows-first, local-first worship presenter with a native Rust desktop UI. Optimize for a volunteer who needs to prepare the service quickly and understand what is live at a glance.

## Before changing the project

1. Read [PLANS.md](PLANS.md) for the current phase and [docs/PRODUCT.md](docs/PRODUCT.md) for the operator and design handrails.
2. Inspect the working tree and preserve changes made by other people or agents.
3. Build one useful slice through its normal entry point. For a delegated task, use the assigned files and agree on shared interfaces before parallel edits. See [the development workflow](docs/AGENT-WORKFLOW.md).

## Product handrails

- Use Rust with `egui` and `eframe` for the native operator and screen windows. OBS can consume a browser source from the local Rust process. Keep service state, cue handling, and output rendering logic usable without the operator UI.
- Keep `Presentation` and room-level output settings separate. Reopening or duplicating a presentation preserves its editable content and starts with outputs idle if the app was restarted. Switching the editor to another presentation during a live service leaves the live cue in place until the operator changes it.
- Selection and editing update Preview only. An explicit live action updates the outputs. Rehearsal controls never publish to live destinations. A device disconnect must not move audience content onto the operator screen.
- Projector, stream, stage, and lobby may share the same cue while using independent layouts, layers, and clear controls. Private stage notes stay off audience and stream outputs. Add NDI as another output destination in its own phase.
- Keep the interface minimal. Use the agreed blue and charcoal palette, visible names for live controls, and readable text. Use familiar presentation concepts with an original visual design.
- Lyric cleanup runs on paste. Preserve the original text, uncertain lines, and intentional repetition. Section headings become operator navigation and credits become metadata. Keep the raw text recoverable.
- Start with original code and verified dependencies. Record the origin and license obligations for imported code, bundled assets, and Scripture data in the change that adds them. Use G-Presenter as a workflow reference and FreeShow as a behavior and file-format reference. Evaluate DeckCraft components separately when a phase needs them.

## Verify and hand off

- Once the Rust workspace exists, run `cargo fmt --all -- --check` and the tests relevant to the change. Run `cargo test --workspace` for integrated changes and Clippy when applicable.
- Verify the affected operator flow. A projection or media claim needs actual output evidence. Record simulated, automated, and hardware checks accurately.
- Report what changed, checks run, and what remains unverified. Update the [current handoff](PLANS.md#current-handoff) when phase status, a dependency, or the next task changes.
