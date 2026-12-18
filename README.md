wallgradient - the "out-of-the-box" program that modifies bar and fetch gradients and have templates support (WIP)

## WORKING WITH:
Window Manager: niri, sway

have support for: hyprland (not tested)

Fetch:fastfetch, pfetch

Bar: only waybar (not fully)

## TEMPLATES

templates allow you to recolor any application to match your wallpaper without modifying its source code
place a template file in `~/.config/wallgradient/templates/`; each time `wallgradient` runs, it will substitute the colors and write the result to your specified location

- `wc-target:` the destination for the output (required). Internal control lines are not included in the final output
- `wc-reload:` a command to execute after an update (optional; runs only if the file has changed)
- Placeholders: `{{accent}}`, `{{accent_dim}}`, `{{accent_light}}`.
- Formats: `{{accent.hex}}` (`#7d9abe`, the default), `.nohash`, `.rgb`, `.ansi`.

the file specified in `wc-target` is completely overwritten; therefore, you should reference it
from the application's main configuration file (using `include`, `@import`, etc.) rather than
pointing `wc-target` directly to the main configuration file itself
commands defined in `wc-reload` are executed with your user privileges—only use templates you trust
