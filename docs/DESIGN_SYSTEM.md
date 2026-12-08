# ShowSure v0.2 design system

This specification applies to the native operator UI. Authored slide and Template colors and typography belong to the content. Implement tokens and component states in the existing `src/operator/theme.rs` boundary.

| Token | Value |
| --- | --- |
| App background | `#121316` |
| Panels | `#1B1D21` |
| Elevated surfaces | `#26282E` |
| Borders | `#34373F` |
| Accent | `#528BFF` |
| Primary text | `#F4F4F5` |
| Secondary text | `#A1A1AA` |
| Component radius | 8 logical px |
| Dialog radius | 12 logical px |
| Spacing scale | 4, 8, 12, 16, 24 logical px |
| Typeface | Inter |
| Icons | Phosphor Regular at 16, 20 and 24 logical px |

Use Inter Regular for body and field values, Medium for controls and emphasis, and Semibold for headings. Use 16 px icons in compact rows, 20 px in controls and navigation, and 24 px for prominent standalone actions. Pair live controls with visible text. Give contextual icon-only controls an accessible name and tooltip. Allow egui's fallback glyphs where Inter has no coverage.

| State | Treatment |
| --- | --- |
| Rest and hover | Use a flat base surface and an elevated hover fill. Use borders where needed to distinguish controls. |
| Pressed and selected | Give each clear feedback. Use the accent to mark selection, with a label or other shape cue where state affects operation. |
| Keyboard focus | Show a distinct accent focus outline that remains visible on a selected control. |
| Disabled | Keep the label legible and explain unavailable operator actions in context. |
| Live, Preview, Rehearsal or output fault | Show the state in words. Use color as secondary reinforcement. |

Use dark text on filled accent actions for contrast. Check text, focus and controls at laptop size and Windows scaling. Use flatter panels, compact rows and contextual actions. Reserve cards, borders and larger controls for places that benefit from grouping or emphasis.

## Assets and licensing

Inter uses SIL Open Font License 1.1. Pin the upstream release and include its copyright and license when distributing the font files or embedded assets. Follow the upstream license for modified font names and redistribution. [Inter license](https://github.com/rsms/inter/blob/master/LICENSE.txt)

Phosphor Icons uses the MIT License. Pin the selected Regular assets and retain the copyright and permission notice in distributions. Record both asset origins and notices in [SOURCES.md](SOURCES.md) when added. [Phosphor core license](https://github.com/phosphor-icons/core/blob/main/LICENSE)
