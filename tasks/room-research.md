# Agent Atrium room design

## What the evidence suggests

- People already use Pixel Agents to put sessions in recognizable areas and distinguish characters through clothing, pets, and furniture. Atrium uses stable status zones and keeps names, reasons, and skins in the roster. [Pixel Agents](https://github.com/pixel-agents-hq/pixel-agents)
- Spirit City pairs room decoration, collectible companions, and optional soundscapes. Its reception is evidence of interest in the combination, though it does not say which rooms Agent Atrium users will prefer. [Spirit City on Steam](https://store.steampowered.com/app/2113850/Spirit_City_Lofi_Sessions/)
- A review of natural sound research supports trying water and bird soundscapes. The findings concern natural recordings and study conditions, so they do not establish the same effects for these synthesized loops. [Buxton et al., PNAS](https://pubmed.ncbi.nlm.nih.gov/33753555/)
- Attraction and utility both matter. Keyboard focus, a stable status layout, quiet startup, explicit playback controls, motion pause, and text alongside color keep the rooms usable during work. [WCAG 2.2](https://www.w3.org/TR/WCAG22/) · [Microsoft Windows sound guidance](https://learn.microsoft.com/en-us/windows/apps/design/style/sound)

## Ten settings to evaluate

| Room | Mood | Background and landmarks | Cast | Sound |
| --- | --- | --- | --- | --- |
| Sakura Dojo | Serene | Shoji screens, paper lanterns, and blossom trees | Straw hats and warm woven coats | Breeze and sparse chimes |
| Corner Office | Familiar | City windows, dual desk banks, and a coffee counter | Color-coded office outfits | Soft fan and keyboard ticks |
| Woodland | Restful | Pine clearing, pond, and log workstations | Forest creatures | Leaves and birds |
| Axolotl Lagoon | Playful | Coral beds, shoals, and shelves below the waterline | Axolotls and neighbors | Water and bubbles |
| Canopy Aviary | Airy | Mountain silhouettes and high perches | Birds | Wind and bird calls |
| Hearth Library | Cozy | A stone hearth, timber shelves, and open books | Woodland readers | Fire crackle |
| Rain Café | Reflective | Rain-streaked windows, low lights, and mugs | Café regulars in outdoor hats | Rain on glass |
| Orbital Lab | Quietly energized | A planet beyond wide windows and glowing consoles | Little astronauts | Ventilation and cabin hum |
| Desert Forge | Energetic | Sunset mesas, twin furnaces, and work anvils | Metalworkers | Bellows and ringing iron |
| Snow Station | Crisp | Alpine windows, field desks, and cold-blue cabins | Parka-clad explorers | Wind and snow |

The artwork is drawn from original pixel geometry in the app. The scenes, characters, and mono sound generators are part of the source. No third-party scene, sprite, sample, or music file is bundled. These settings are a curated proposal informed by adjacent products, without user preference data specific to Atrium.

## Review criteria

- Verify every room with the same status fixtures and agent roster.
- Check space around every sprite and status label by geometry. During a crossing, a moving sprite yields visual space to text and settled sprites.
- Keep the room picker in its own panel, with the roster beside it. Verify mouse targets and arrow, Enter, and Escape navigation.
- Start muted and expose independent volume controls. Check that sound follows room changes, verify WAV structure, peaks, loop seams, and playback controls.
