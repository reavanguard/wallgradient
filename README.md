wallgradient picks the dominant color of your wallpaper and recolors your bar, fetch tools, shell prompt and window border. it is a single binary, not a daemon: run it at startup and after changing the wallpaper. templates let you recolor anything else (WIP).

<img width="1920" height="1080" alt="изображение" src="https://github.com/user-attachments/assets/986df9f0-4787-451c-8c24-ab934c081680" />
![Wallpaper B](docs/preview-2.png)
*Wallpaper: «Garden strawberry (Fragaria × ananassa) single2» by <автор>, [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), via [Wikimedia Commons](https://commons.wikimedia.org/wiki/Commons:Featured_pictures/Food_and_drink#/media/File:Garden_strawberry_(Fragaria_%C3%97_ananassa)_single2.jpg).*




## SUPPORTED

- **Compositors:** niri, sway (focused window border). Hyprland: implemented, not tested.
- **Bar:** waybar (text and font icons; image icons such as tray icons are not recolored).
- **Fetch:** fastfetch, pfetch (fastfetch's config is only edited if it contains `// wc` markers (or doesn't exist yet)).
- **Shell:** fish 
- **Wallpaper detection:** sway config, niri `config.kdl` (`swaybg`), or a running `swaybg`. Otherwise pass the path: `wallgradient /path/to/image.png`.

## TEMPLATES

templates allow you to recolor any application to match your wallpaper without modifying its source code. place a template file in `~/.config/wallgradient/templates/`; each time `wallgradient` runs, it will substitute the colors and write the result to your specified location

- `wc-target:` the destination for the output (required). Internal control lines are not included in the final output
- `wc-reload:` a command to execute after an update (optional; runs only if the file has changed)
- Placeholders: `{{accent}}`, `{{accent_dim}}`, `{{accent_light}}`.
- Formats: `{{accent.hex}}` (`#7d9abe`, the default), `.nohash`, `.rgb`, `.ansi`.

the file specified in `wc-target` is completely overwritten, so reference it from the application's main configuration file (using `include`, `@import`, etc.) rather than pointing `wc-target` directly at the main file itself.

commands defined in `wc-reload` are executed with your user privileges - only use templates you trust.

## INSTALLATION

requires the Rust toolchain

```sh
git clone https://github.com/reavanguard/wallgradient
cd wallgradient
cargo build --release
install -Dm755 target/release/wallgradient ~/.local/bin/wallgradient
```

run it at startup and after changing the wallpaper. use the full path, because a compositor may not have `~/.local/bin` in its `PATH`:

- sway: `exec_always ~/.local/bin/wallgradient`
- niri (`config.kdl`): `spawn-at-startup "/home/<user>/.local/bin/wallgradient"`

for waybar, wallgradient writes `~/.config/waybar/colors.css` and edits your `style.css`: it adds an `@import` line and a block between `/* wc-start */` and `/* wc-end */`, which recolors all text and font icons in the bar. remove those two things to undo it.

if you change the wallpaper from a script, call wallgradient at the end and pass the new path: `wallgradient "$img"`.
