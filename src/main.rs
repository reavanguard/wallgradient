use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::{env, fs};

type Rgb = (u8, u8, u8);

fn home() -> PathBuf {
    PathBuf::from(env::var("HOME").expect("HOME не задан"))
}

fn cfg() -> PathBuf {
    env::var_os("XDG_CONFIG_HOME")
    .map(PathBuf::from)
    .unwrap_or_else(|| home().join(".config"))
}

/// path finder
fn wallpaper_from_sway() -> Option<PathBuf> {
    let text = fs::read_to_string(cfg().join("sway/config")).ok()?;
    let mut found = None;
    for line in text.lines() {
        let l = line.trim();
        if l.starts_with('#') || !l.starts_with("output") {
            continue;
        }
        let Some(i) = l.find(" bg ") else { continue };
        let mut rest = l[i + 4..].trim();
        for mode in ["fill", "fit", "stretch", "center", "tile"] {
            if let Some(r) = rest.strip_suffix(mode) {
                rest = r.trim();
                break;
            }
        }
        let rest = rest.trim_matches(|c| c == '"' || c == '\'');
        let p = if let Some(r) = rest.strip_prefix("~/") {
            home().join(r)
        } else {
            PathBuf::from(rest.replace("$HOME", home().to_str()?))
        };
        found = Some(p);
    }
    found
}

/// main color
fn dominant_color(path: &PathBuf) -> Option<Rgb> {
    let reader = match image::ImageReader::open(path) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("открытие файла: {e}");
            return None;
        }
    };
    let reader = match reader.with_guessed_format() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("определение формата: {e}");
            return None;
        }
    };
    let img = match reader.decode() {
        Ok(i) => i.thumbnail(100, 100).to_rgb8(),
        Err(e) => {
            eprintln!("декодирование: {e}");
            return None;
        }
    };

    // key rgb
    let mut buckets: HashMap<(u8, u8, u8), (f64, f64, f64, f64)> = HashMap::new();
    let (mut ar, mut ag, mut ab, mut n) = (0f64, 0f64, 0f64, 0f64);

    for p in img.pixels() {
        let [r, g, b] = p.0;
        ar += r as f64;
        ag += g as f64;
        ab += b as f64;
        n += 1.0;

        let max = r.max(g).max(b) as f64 / 255.0;
        let min = r.min(g).min(b) as f64 / 255.0;
        let sat = if max == 0.0 { 0.0 } else { (max - min) / max };

        if max < 0.15 || max > 0.97 || sat < 0.18 {
            continue;
        }
        let weight = sat * max + 0.01;
        let key = (r >> 5, g >> 5, b >> 5);
        let e = buckets.entry(key).or_insert((0.0, 0.0, 0.0, 0.0));
        e.0 += weight;
        e.1 += r as f64 * weight;
        e.2 += g as f64 * weight;
        e.3 += b as f64 * weight;
    }

    if let Some((w, r, g, b)) = buckets
        .values()
        .max_by(|a, b| a.0.partial_cmp(&b.0).unwrap())
    {
        return Some(((r / w) as u8, (g / w) as u8, (b / w) as u8));
    }
    // alternative
    if n > 0.0 {
        return Some(((ar / n) as u8, (ag / n) as u8, (ab / n) as u8));
    }
    None
}

/// bright colors
fn brighten(c: Rgb) -> Rgb {
    let max = c.0.max(c.1).max(c.2) as f64;
    if max >= 190.0 || max == 0.0 {
        return c;
    }
    let k = 190.0 / max;
    let f = |v: u8| ((v as f64 * k).min(255.0)) as u8;
    (f(c.0), f(c.1), f(c.2))
}

fn dim(c: Rgb) -> Rgb {
    let f = |v: u8| (v as f64 * 0.6) as u8;
    (f(c.0), f(c.1), f(c.2))
}

fn hex(c: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

fn ansi(c: Rgb) -> String {
    format!("38;2;{};{};{}", c.0, c.1, c.2)
}

/// waybar
const WC_IMPORT: &str = "@import \"colors.css\"; /* wc-import */\n";
const WC_RULES: &str = "
/* wc-start */
window#waybar * {
color: @accent;
}
/* wc-end */
";

fn strip_block(text: &str, start: &str, end: &str) -> String {
    if let (Some(a), Some(b)) = (text.find(start), text.find(end)) {
        if b > a {
            return format!("{}{}", &text[..a], &text[b + end.len()..]);
        }
    }
    text.to_string()
}

fn update_waybar(accent: Rgb) -> std::io::Result<()> {
    let dir = cfg().join("waybar");
    if !dir.exists() {
        return Ok(());
    }
    fs::write(
        dir.join("colors.css"),
        format!(
            "@define-color accent {};\n@define-color accent_dim {};\n",
            hex(accent),
            hex(dim(accent))
        ),
    )?;

    let style_path = dir.join("style.css");
    if !style_path.exists() {
        return Ok(());
    }
    let old = fs::read_to_string(&style_path).unwrap_or_default();
    let without_import: String = old
        .lines()
        .filter(|l| !l.contains("/* wc-import */"))
        .collect::<Vec<_>>()
        .join("\n");
    let body = strip_block(&without_import, "/* wc-start */", "/* wc-end */");
    fs::write(
        &style_path,
        format!("{}{}{}", WC_IMPORT, body.trim_end(), WC_RULES),
    )?;

    // SIGUSR2
    let _ = Command::new("pkill").args(["-SIGUSR2", "waybar"]).status();
    Ok(())
}

/// fastfetch
const FF_TEMPLATE: &str = r#"{
  "logo": {
    "color": {
      "1": "38;2;255;255;255", // wc
      "2": "38;2;255;255;255"  // wc
    }
  },
  "display": {
    "separator": "  ",
    "color": {
      "keys": "38;2;255;255;255",  // wc
      "title": "38;2;255;255;255"  // wc
    }
  },
  "modules": ["title", "os", "host", "kernel", "uptime", "packages", "memory"]
}
"#;

/// fastfetch if there is no // wc in config
fn update_fastfetch(accent: Rgb) -> std::io::Result<()> {
    if !in_path("fastfetch") {
        return Ok(());
    }
    let dir = cfg().join("fastfetch");
    fs::create_dir_all(&dir)?;
    let path = dir.join("config.jsonc");
    let color = ansi(accent);

    let mut text = fs::read_to_string(&path).unwrap_or_default();
    if !text.contains("// wc") {
        if path.exists() {
            eprintln!(
                "fastfetch: в {} нет маркеров `// wc`, конфигурация не тронута",
                path.display()
            );
            return Ok(());
        }
        text = FF_TEMPLATE.to_string();
    }

    let out: Vec<String> = text
    .lines()
    .map(|line| {
        if !line.contains("// wc") {
            return line.to_string();
        }
        let Some(colon) = line.find(':') else {
            return line.to_string();
        };
        let (head, tail) = line.split_at(colon + 1);
        let Some(q1) = tail.find('"') else {
            return line.to_string();
        };
        let Some(q2) = tail[q1 + 1..].find('"') else {
            return line.to_string();
        };
        let end = q1 + 1 + q2 + 1;
        format!("{}{}\"{}\"{}", head, &tail[..q1], color, &tail[end..])
    })
    .collect();

    fs::write(path, out.join("\n") + "\n")
}

fn lighten(c: Rgb) -> Rgb {
    let f = |v: u8| (v as f64 + (255.0 - v as f64) * 0.45) as u8;
    (f(c.0), f(c.1), f(c.2))
}

fn hex_nohash(c: Rgb) -> String {
    format!("{:02x}{:02x}{:02x}", c.0, c.1, c.2)
}

fn pf(c: Rgb) -> String {
    format!("8;2;{};{};{}", c.0, c.1, c.2)
}

    fn in_path(name: &str) -> bool {
        env::var_os("PATH")
        .map(|p| env::split_paths(&p).any(|d| d.join(name).is_file()))
        .unwrap_or(false)
    }

    /// fish
    fn update_fish(accent: Rgb) {
        let dir = cfg().join("fish");
        if !dir.exists() {
            return;
        }
        let light = lighten(accent);

        let _ = fs::remove_file(dir.join("conf.d/wallgradient.fish"));

        let vars_path = dir.join("fish_variables");
        if let Ok(mut vars) = fs::read_to_string(&vars_path) {
            for (name, value) in [
                ("fish_color_user", hex_nohash(accent)),
                ("fish_color_host", hex_nohash(accent)),
                ("fish_color_cwd", hex_nohash(light)),
            ] {
                let prefix = format!("SETUVAR {name}:");
                let line = format!("{prefix}{value}");
                let mut found = false;
                let mut lines: Vec<String> = vars
                .lines()
                .map(|l| {
                    if l.starts_with(&prefix) {
                        found = true;
                        line.clone()
                    } else {
                        l.to_string()
                    }
                })
                .collect();
                if !found {
                    lines.push(line);
                }
                vars = lines.join("\n") + "\n";
            }
            let tmp = dir.join("fish_variables.wc-tmp");
            if fs::write(&tmp, &vars).is_ok() {
                let _ = fs::rename(&tmp, &vars_path);
            }
        }

        if in_path("pfetch") {
            let funcs = dir.join("functions");
            let _ = fs::create_dir_all(&funcs);
            let wrapper = format!(
                "# generated by wallgradient\n\
function pfetch --wraps pfetch\n\
\x20   set -lx PF_COL1 '{}'\n\
\x20   set -lx PF_COL2 '{}'\n\
\x20   set -lx PF_COL3 '{}'\n\
\x20   command pfetch $argv | string replace -a (printf '\\e[32m') (printf '\\e[38;2;{};{};{}m')\n\
end\n",
pf(accent),
                                  pf(light),
                                  pf(light),
                                  accent.0,
                                  accent.1,
                                  accent.2,
            );
            if let Err(e) = fs::write(funcs.join("pfetch.fish"), wrapper) {
                eprintln!("pfetch: {e}");
            }
        }
    }
    /// niri
    fn update_niri(accent: Rgb) -> std::io::Result<()> {
        let path = cfg().join("niri/config.kdl");
        let Ok(text) = fs::read_to_string(&path) else {
            return Ok(()); // niri не используется
        };
        let color = hex(accent);
        let mut depth = 0i32;
        let mut block: Option<i32> = None;
        let mut out: Vec<String> = Vec::new();

        for line in text.lines() {
            let code = line.trim().split("//").next().unwrap_or("").trim();
            let mut new_line = line.to_string();

            if block.is_some() && code.starts_with("active-color") {
                if let Some(q1) = line.find('"') {
                    if let Some(q2) = line[q1 + 1..].find('"') {
                        let end = q1 + 1 + q2 + 1;
                        new_line = format!("{}\"{}\"{}", &line[..q1], color, &line[end..]);
                    }
                }
            }
            if block.is_none()
                && (code.starts_with("focus-ring") || code.starts_with("border"))
                && code.ends_with('{')
                {
                    block = Some(depth);
                }
                depth += code.matches('{').count() as i32 - code.matches('}').count() as i32;
            if let Some(d) = block {
                if depth <= d {
                    block = None;
                }
            }
            out.push(new_line);
        }

        let new_text = out.join("\n") + "\n";
        if new_text != text {
            fs::write(path, new_text)?;
        }
        Ok(())
    }
    fn wallpaper_from_niri() -> Option<PathBuf> {
        let text = fs::read_to_string(cfg().join("niri/config.kdl")).ok()?;
        for line in text.lines() {
            let l = line.trim();
            if l.starts_with("//") || !l.contains("swaybg") {
                continue;
            }
            let args: Vec<&str> = l.split('"').skip(1).step_by(2).collect();
            if let Some(i) = args.iter().position(|a| *a == "-i" || *a == "--image") {
                if let Some(p) = args.get(i + 1) {
                    return Some(PathBuf::from(p.replace("$HOME", home().to_str()?)));
                }
            }
        }
        None
    }
   /// sway
   fn wallpaper_from_swaybg() -> Option<PathBuf> {
        let out = Command::new("pgrep").args(["-a", "swaybg"]).output().ok()?;
        let s = String::from_utf8_lossy(&out.stdout).to_string();
        let words: Vec<&str> = s.split_whitespace().collect();
        let i = words.iter().position(|w| *w == "-i" || *w == "--image")?;
        words
        .get(i + 1)
        .map(|p| PathBuf::from(p.trim_matches(|c| c == '"' || c == '\'')))
    }

    /// sway
    fn update_sway(accent: Rgb) {
        let c = hex(accent);
        let d = hex(dim(accent));
        // border, background, text, indicator, child_border
        let _ = Command::new("swaymsg")
        .args(["client.focused", &c, &d, "#ffffff", &c, &c])
        .status();
    }

    /// hyprland
    fn update_hypr(accent: Rgb) {
        let _ = Command::new("hyprctl")
        .args([
            "keyword",
            "general:col.active_border",
            &format!("rgb({})", hex_nohash(accent)),
        ])
        .status();
    }

    fn update_wm(accent: Rgb) {
        if env::var_os("NIRI_SOCKET").is_some() {
            println!("Оконный менеджер: niri");
            if !cfg().join("niri/config.kdl").exists() {
                eprintln!("Не найдена конфигурация niri {}", cfg().join("niri/config.kdl").display());
            }
            if let Err(e) = update_niri(accent) {
                eprintln!("niri: {e}");
            }
        } else if env::var_os("SWAYSOCK").is_some() {
            println!("Оконный менеджер определен как sway");
            update_sway(accent);
        } else if env::var_os("HYPRLAND_INSTANCE_SIGNATURE").is_some() {
            println!("Оконный менеджер определен как Hyprland");
            update_hypr(accent);
        } else {
            println!("Оконный менеджер не определён: рамка окна не изменена");
        }
    }
    fn render(text: &str, colors: &[(&str, Rgb)]) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(a) = rest.find("{{") {
            out.push_str(&rest[..a]);
            let after = &rest[a + 2..];
            let Some(b) = after.find("}}") else {
                out.push_str(&rest[a..]);
                return out;
            };
            let key = after[..b].trim();
            let (name, fmt) = key.split_once('.').unwrap_or((key, "hex"));
            let repl = colors.iter().find(|(n, _)| *n == name).and_then(|(_, c)| match fmt {
                "hex" => Some(hex(*c)),
                                                                        "nohash" => Some(hex_nohash(*c)),
                                                                        "rgb" => Some(format!("{}, {}, {}", c.0, c.1, c.2)),
                                                                        "ansi" => Some(ansi(*c)),
                                                                        _ => None,
            });
            match repl {
                Some(r) => out.push_str(&r),
                None => out.push_str(&rest[a..a + 2 + b + 2]), // оставляем как было
            }
            rest = &after[b + 2..];
        }
        out.push_str(rest);
        out
    }

    fn expand_path(p: &str) -> PathBuf {
        let p = p.trim();
        if let Some(r) = p.strip_prefix("~/") {
            home().join(r)
        } else {
            PathBuf::from(p.replace("$HOME", home().to_str().unwrap_or("")))
        }
    }

    fn directive_value(s: &str) -> String {
        s.trim()
        .trim_end_matches("*/")
        .trim_end_matches("-->")
        .trim()
        .to_string()
    }

    fn update_templates(accent: Rgb) {
        let dir = cfg().join("wallgradient/templates");
        let Ok(entries) = fs::read_dir(&dir) else {
            return;
        };
        let colors = [
            ("accent", accent),
            ("accent_dim", dim(accent)),
            ("accent_light", lighten(accent)),
        ];

        for entry in entries.flatten() {
            let tpl = entry.path();
            if !tpl.is_file() {
                continue;
            }
            let Ok(text) = fs::read_to_string(&tpl) else {
                continue;
            };

            let mut target: Option<String> = None;
            let mut reload: Option<String> = None;
            let mut body: Vec<&str> = Vec::new();
            for line in text.lines() {
                if let Some(i) = line.find("wc-target:") {
                    target = Some(directive_value(&line[i + 10..]));
                } else if let Some(i) = line.find("wc-reload:") {
                    reload = Some(directive_value(&line[i + 10..]));
                } else {
                    body.push(line);
                }
            }
            let Some(target) = target else {
                eprintln!("шаблон {}: нет строки wc-target:", tpl.display());
                continue;
            };

            let out_path = expand_path(&target);
            if let Some(parent) = out_path.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let rendered = render(&(body.join("\n") + "\n"), &colors);

            if fs::read_to_string(&out_path).ok().as_deref() == Some(rendered.as_str()) {
                continue;
            }
            if let Err(e) = fs::write(&out_path, &rendered) {
                eprintln!("шаблон {}: {e}", tpl.display());
                continue;
            }
            if let Some(cmd) = reload {
                let _ = Command::new("sh").args(["-c", &cmd]).status();
            }
        }
    }

    fn debug_sources() {
        eprintln!("[debug] папка конфигов: {}", cfg().display());
        for k in ["NIRI_SOCKET", "SWAYSOCK", "HYPRLAND_INSTANCE_SIGNATURE"] {
            eprintln!("[debug] {k} задана: {}", env::var_os(k).is_some());
        }
        eprintln!("[debug] sway config: {:?}", wallpaper_from_sway());
        eprintln!("[debug] niri config: {:?}", wallpaper_from_niri());
        eprintln!("[debug] swaybg:      {:?}", wallpaper_from_swaybg());
    }

    fn auto_wallpaper() -> Option<PathBuf> {
        let ok = |p: Option<PathBuf>| p.filter(|p| p.is_file());
        if env::var_os("SWAYSOCK").is_some() {
            ok(wallpaper_from_sway()).or_else(|| ok(wallpaper_from_swaybg()))
        } else if env::var_os("NIRI_SOCKET").is_some() {
            ok(wallpaper_from_swaybg()).or_else(|| ok(wallpaper_from_niri()))
        } else {
            ok(wallpaper_from_swaybg())
            .or_else(|| ok(wallpaper_from_niri()))
            .or_else(|| ok(wallpaper_from_sway()))
        }
    }

    fn main() {
        if env::var_os("WALLGRADIENT_DEBUG").is_some() {
            debug_sources();
        }

        let path = env::args()
        .nth(1)
        .map(PathBuf::from)
        .or_else(auto_wallpaper)
        .unwrap_or_else(|| {
            eprintln!("Укажите путь к обоям: wallgradient /path/to/img.png");
            std::process::exit(1);
        });

        let path = PathBuf::from(
            path.to_string_lossy()
            .trim_matches(|c| c == '"' || c == '\'')
            .to_string(),
        );

        let Some(base) = dominant_color(&path) else {
            eprintln!(
                "Ошибка при чтении изображения: {:?} (существует: {})",
                      path,
                      path.exists()
            );
            std::process::exit(1);
        };
        let accent = brighten(base);
        println!(
            "Основной цвет обнаружен как : {} -> акцент {}",
            hex(base),
                 hex(accent)
        );

        if let Err(e) = update_waybar(accent) {
            eprintln!("waybar: {e}");
        }
        if let Err(e) = update_fastfetch(accent) {
            eprintln!("fastfetch: {e}");
        }
        update_fish(accent);
        update_wm(accent);
        update_templates(accent);
    }
