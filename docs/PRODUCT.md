# Product and UI handrails

## What the operator sees

- **Start:** Open a recent presentation, create one by name, or duplicate the last service. Open the service order immediately after creating it.
- **Prepare:** Reorder the service on the left and give the selected item's cue grid the center of the window. Show readable cue text and distinguish repeated sections by occurrence. Keep Live, Preview, and Up Next in a dedicated column. Put **Add Song**, **Scripture**, and **Add Media** above the service order and group other items under **More**.
- **Present:** Clicking a cue updates Preview. **Go Live** publishes it to the configured destinations. **Previous Live** and **Next Live** move through the published service. Up Next follows the published service order. **Rehearse** changes preview only. Keep **Blank** and output status visible.
- **Manage outputs:** Save a named room setup. In **Outputs**, show a thumbnail and state for each destination, identify connected monitors, and surface a missing destination. Each output can follow live, mirror another destination, or hold an independent cue such as a lobby welcome.

## Fast song entry

Put **Paste Lyrics** directly in the Add Song flow. Show the cleaned preview immediately. **Add Song** saves the library entry and inserts it in the service order. Preserve verse, chorus, and bridge order, including intentional repeats. Treat section headings as navigation, recognized chords as stage data, and credits as song details. Remove identifiable paste clutter and extra spacing. Keep ambiguous lines and retain the original paste for restore or correction.

## Visual direction

Use charcoal as the working surface and blue for the primary action, selected cue, and focus. These are initial tokens to check in the native UI.

| Role | Color |
| --- | --- |
| App background | `#121417` |
| Panels | `#1B2027` |
| Dividers | `#303946` |
| Primary text | `#F4F7FB` |
| Secondary text | `#B5BFCD` |
| Primary action | `#285DC8` with `#F4F7FB` text |
| Focus and selection accent | `#7EAFFF` |

Use clear typographic hierarchy, spacing, and plain labels. Keep cue names and lyric previews legible on a smaller operator laptop. Aim for one main action per area. Use icon-only controls only where their purpose is clear or the text is supplied accessibly. Indicate **Preview**, **Live**, **Rehearsal**, and **Output disconnected** with words and visual treatment so color alone never carries the state. Keep the app chrome visually distinct from slide content.

## Output defaults

| Destination | Default behavior |
| --- | --- |
| Projector | Full-screen slide content, background, media, and applicable overlays |
| OBS | Transparent song and Scripture lower thirds and applicable broadcast overlays |
| Stage | Current and next cues, timer, and private notes |
| Lobby | Mirror the audience or hold a welcome slide or countdown |

The room profile owns destination setup. The presentation owns the content and optional cue-specific routing. Background, slide, and overlay layers can be controlled independently on each destination. NDI uses these layouts and rules when added.
