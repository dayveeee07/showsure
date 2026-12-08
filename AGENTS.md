# Agent instructions

ShowSure is a Windows-first, offline-first live presenter for general presentations and worship. Build the native Windows interface and display windows with Rust, egui and eframe. Keep content, live commands and composition usable independently of the operator UI.

## Before making changes

1. Read [the current handoff](PLANS.md#current-handoff) and [the product specification](docs/PRODUCT.md). Follow the linked specification that owns your change.
2. Inspect the working tree and preserve other people's changes. Keep the audited v0.1 baseline recoverable on `main`. Follow the branch and phase boundaries in the current handoff.
3. Deliver one useful slice through its normal entry point. Agree on shared models, commands and module ownership before making parallel edits. See [the development workflow](docs/AGENT-WORKFLOW.md).

## Implementation rules

- Preserve the publication, rehearsal, restart and output isolation invariants in [the architecture](docs/ARCHITECTURE.md) and [the output specification](docs/OUTPUT_ARCHITECTURE.md). Preserve existing saved data and exercise recovery before changing the default storage path.
- Reuse the lyric parser, Scripture engine, media path and monitor safeguards where practical. Follow the content behavior in [the product specification](docs/PRODUCT.md) and keep original lyrics recoverable.
- Follow the three-workspace [operator design](docs/UI_UX.md) and [design system](docs/DESIGN_SYSTEM.md) when changing the UI. Use original code and visual design. Record upstream versions, licenses and redistribution obligations for imported work in [SOURCES.md](docs/SOURCES.md) in the change that adds it.

## Verification and handoff

- Run `cargo fmt --all -- --check`, the relevant tests, and Clippy when applicable. Run `cargo test --workspace` for integrated changes. Use the workspace Cargo wrapper if the toolchain is installed locally.
- Exercise the affected workflow through its normal entry point. Report automated, simulated and hardware evidence accurately. A projector, media or NDI acceptance claim requires evidence from the corresponding output.
- Report changed files, checks, and what remains unverified. Update [the current handoff](PLANS.md#current-handoff) when phase status, a dependency or the next task changes.
