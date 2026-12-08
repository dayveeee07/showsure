# Agent development workflow

Start Codex in this project folder so it can read `AGENTS.md` and find the project-scoped agent profiles in `.codex/agents/`. The profiles use the parent session's permissions and model defaults. Use the available roles when the task explicitly calls for delegation. The lead agent can implement a small end-to-end change directly.

## Roles

| Profile | Work to assign |
| --- | --- |
| `operator_ui` | Original blue and charcoal native UI, presentation setup, Preview and Live controls, focus, and keyboard operation |
| `presentation_core` | Presentation and service order, local persistence, cue semantics, lyric cleanup, and Scripture lookup |
| `output_engineer` | Multi-window playback, media and audio, output layout rules, OBS Browser Source, and later NDI |
| `rehearsal_reviewer` | Read-only review of a slice, rehearsal checks, and evidence for live-output safety |

## How a slice ships

1. **Define the operator task.** Read the active phase in `PLANS.md`. Write the expected behavior and one observable pass condition.
2. **Assign ownership.** Give each worker a clear file boundary. Agree on shared Rust types and commands before UI and output work run in parallel. One owner integrates the resulting changes.
3. **Run the normal flow.** Build, launch, and exercise the feature as a volunteer would. Use targeted automated checks for critical behaviors such as preview isolation, lyric preservation, or output routing. Verify the production outputs before calling a phase rehearsal-ready.
4. **Review and hand off.** Record changed files, checks and results, remaining risk, and the next concrete slice. State which checks used real hardware. Update `PLANS.md` when the handoff changes.

## Example assignment

> Implement the Phase 1 New Presentation flow in the native app. Create by name, show it immediately in the editor, autosave, and reopen after restart. Keep preview and live state independent. Report the files changed and the create, reopen, and preview checks you ran.

For a delegated task, add the role, files the agent owns, the interface it can rely on, and any known test limitations.

[Codex custom agent configuration](https://learn.chatgpt.com/docs/agent-configuration/subagents#custom-agents)
