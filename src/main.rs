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
    let img = image::open(path).ok()?.thumbnail(100, 100).to_rgb8();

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
    let dir = home().join(".config/waybar");
    fs::create_dir_all(&dir)?;
    fs::write(
        dir.join("colors.css"),
        format!(
            "@define-color accent {};\n@define-color accent_dim {};\n",
            hex(accent),
            hex(dim(accent))
        ),
    )?;

    let style_path = dir.join("style.css");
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
    let dir = home().join(".config/fastfetch");
    fs::create_dir_all(&dir)?;
    let path = dir.join("config.jsonc");
    let color = ansi(accent);

    let mut text = fs::read_to_string(&path).unwrap_or_default();
    if !text.contains("// wc") {
        if path.exists() {
            fs::copy(&path, dir.join("config.jsonc.bak"))?;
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
        if in_path("fish") {
            let script = format!(
                "set -U fish_color_user {a}; set -U fish_color_host {a}; set -U fish_color_cwd {l}",
                a = hex_nohash(accent),
                                 l = hex_nohash(light),
            );
            let _ = Command::new("fish")
            .args(["--no-config", "-c", &script])
            .status();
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
                                  pf(dim(accent)),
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
      fn main() {
            let path = env::args()
        .nth(1)
        .map(PathBuf::from)
        .or_else(wallpaper_from_sway)
        .or_else(wallpaper_from_niri)
        .unwrap_or_else(|| {
            eprintln!("Не удалось распознать, укажите путь вручную: wallcolor /path/to/img.png");
            std::process::exit(1);
        });

    let Some(base) = dominant_color(&path) else {
        eprintln!("Произошел сбой при чтении изображения: {}", path.display());
        std::process::exit(1);
    };
    let accent = brighten(base);
    println!("Основной цвет обнаружен как : {} -> акцент {}", hex(base), hex(accent));

    if let Err(e) = update_waybar(accent) {
        eprintln!("waybar: {e}");
    }
    if let Err(e) = update_fastfetch(accent) {
        eprintln!("fastfetch: {e}");
    }
    update_fish(accent);
    fn update_wm(accent: Rgb) {
        if env::var_os("NIRI_SOCKET").is_some() {
            println!("Оконный менеджер: niri");
            if !cfg().join("niri/config.kdl").exists() {
                eprintln!("Не найдена конфигурация для niri {}", cfg().join("niri/config.kdl").display());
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
