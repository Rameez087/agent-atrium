# Room collection task list

- [x] Research agent dashboards, ambient apps, and accessibility.
- [x] Build the theme catalog and keyboard and pointer picker.
- [x] Draw and inspect ten distinct rooms and character families.
- [x] Generate and integrate ten original sound loops.
- [x] Check text bounds, crowding, view sizes, and audio controls.
- [x] Build and review the update.

The review rendered all ten rooms with 50 and 500 demo agents. It checked a room with zero agents, verified seat and picker geometry, and checked WAV structure and loop seams for all ten tracks. All 22 Rust tests passed. The Windows installer passed package integrity checks.

Chromium verified the narrow web layout from 320 to 1440 CSS pixels, plus keyboard playback, scene switching, volume and mute. The 640×400 Linux window also accepted room navigation from the keyboard and left the roster intact. The selected roster row was darkened to bring every status label above 4.5:1 contrast.
