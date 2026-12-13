# The game's screens move to egui, one at a time

The Map Editor is built with `bevy_egui` ([ADR 0011](0011-maps-are-data-files.md)). The game's own screens in `src/ui/` (the menus, Co-op's screens, the Cheat Panel and the HUD) are Bevy UI: entity trees rebuilt when what they show changes, with marker components to find each label again and observers to say what a press does. They move to egui as well, one screen per change, each keeping its behaviour as it was.

- The Editor keeps the primary egui context, on its own camera. The game's screens get a second context on the Player's camera (`ui::gui::GameUiCamera`), run in their own schedule, `GameUiPass`. There is one Player camera per machine, Co-op clients included, so every Player's screens draw on their own machine and Co-op keeps parity for free. Only one camera may hold `GameUiPass` at a time: egui runs one context per schedule.
- egui draws above Bevy UI, and a click on an egui window does not reach Bevy UI under it, so a screen can move while the rest stay in Bevy UI.
- `ui::gui` holds the game's look (the menus' button fills, white words, red when hovered or held, the HUD's text sizes) and its shared widgets. Screens use those rather than egui's own look.
- A screen's state stays in resources and components the rest of the game already reads (`PanelOpen`, `Pause`, `Choosing`); the egui system only draws it and writes the same messages the Bevy UI buttons wrote. Pointer and cursor handling stay where they are.
- The menus come first, the HUD last. The HUD draws every frame, so it moves only once the bench (`ZOMBIES_BENCH`) shows its egui frame fits inside the 16.6 ms p99 alongside a full Round.

Menus outside a Run (Main Menu, Records, Co-op's screens, Game Over) need a context on the menu camera; that comes with the first of them to move. Decided in [Move the game's UI to bevy_egui](https://github.com/jchevertonwynne/zombies/issues/578).
