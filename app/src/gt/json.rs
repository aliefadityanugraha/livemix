//! JSON title template loader (`formatVersion: 1`) plus built-in templates and user template discovery.

use super::*;
use serde::Deserialize;

/// Built-in original JSON title templates embedded directly in the binary.
pub(crate) const BUILTIN_TITLES: [(&str, &str, &str); 4] = [
    (
        "builtin:lower-third-clean",
        "Lower Third — Clean Blue",
        include_str!("../../assets/titles/lower-third-clean.json"),
    ),
    (
        "builtin:lower-third-gold",
        "Lower Third — Gold Elegance",
        include_str!("../../assets/titles/lower-third-gold.json"),
    ),
    (
        "builtin:breaking-banner",
        "Breaking News Banner",
        include_str!("../../assets/titles/breaking-banner.json"),
    ),
    (
        "builtin:minimal-headline",
        "Minimal Headline",
        include_str!("../../assets/titles/minimal-headline.json"),
    ),
];

/// Returns the operator's custom titles directory (`%LOCALAPPDATA%\LiveMix\titles` on Windows).
pub(crate) fn user_titles_dir() -> PathBuf {
    #[cfg(windows)]
    {
        if let Some(base) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(base).join("LiveMix").join("titles");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("LiveMix")
                .join("titles");
        }
    }
    std::env::current_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
        .join("titles")
}

/// Lists custom `.json` and `.gtzip` title templates from `user_titles_dir()` as well as
/// local `assets/titles` folders beside the executable or working directory.
pub(crate) fn list_user_titles() -> Vec<PathBuf> {
    let mut dirs = vec![user_titles_dir()];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            dirs.push(dir.join("titles"));
            dirs.push(dir.join("assets").join("titles"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd.join("assets").join("titles"));
        dirs.push(cwd.join("app").join("assets").join("titles"));
    }

    let skip = [
        "catalog.json",
        "lower-third-clean.json",
        "lower-third-gold.json",
        "breaking-banner.json",
        "minimal-headline.json",
    ];
    let mut seen = HashSet::new();
    let mut found = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if !p.is_file() {
                continue;
            }
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let lower = name.to_ascii_lowercase();
            if skip.contains(&lower.as_str()) {
                continue;
            }
            let valid_ext = p.extension().and_then(|x| x.to_str()).is_some_and(|ext| {
                ext.eq_ignore_ascii_case("json") || ext.eq_ignore_ascii_case("gtzip")
            });
            if valid_ext && seen.insert(lower) {
                found.push(p);
            }
        }
    }
    found.sort_by(|a, b| {
        a.file_name()
            .unwrap_or_default()
            .to_ascii_lowercase()
            .cmp(&b.file_name().unwrap_or_default().to_ascii_lowercase())
    });
    found
}

/// Friendly display name for a built-in title ID (e.g. `"builtin:lower-third-clean"`).
pub(crate) fn builtin_name(id: &str) -> Option<&'static str> {
    BUILTIN_TITLES
        .iter()
        .find(|(key, _, _)| *key == id)
        .map(|(_, name, _)| *name)
}

/// Loads a built-in title template by its `"builtin:..."` identifier.
pub(super) fn load_builtin(id: &str) -> Result<Document> {
    let Some((_, _, text)) = BUILTIN_TITLES.iter().find(|(key, _, _)| *key == id) else {
        return Err(format!("Unknown built-in title template: {id}"));
    };
    parse_json_title(text)
}

/// Parses a `#RRGGBBAA` or `#RRGGBB` hex color string into `Color32`.
fn parse_hex_rgba(s: &str) -> Color32 {
    let h = s.trim().trim_start_matches('#');
    let byte = |i: usize| -> Option<u8> { u8::from_str_radix(h.get(i..i + 2)?, 16).ok() };
    match h.len() {
        8 => Color32::from_rgba_unmultiplied(
            byte(0).unwrap_or(255),
            byte(2).unwrap_or(255),
            byte(4).unwrap_or(255),
            byte(6).unwrap_or(255),
        ),
        6 => Color32::from_rgb(
            byte(0).unwrap_or(255),
            byte(2).unwrap_or(255),
            byte(4).unwrap_or(255),
        ),
        _ => Color32::TRANSPARENT,
    }
}

#[derive(Deserialize)]
struct JsonTitle {
    #[serde(rename = "formatVersion", default = "default_one_u32")]
    format_version: u32,
    #[serde(default = "default_width")]
    width: f32,
    #[serde(default = "default_height")]
    height: f32,
    #[serde(default)]
    nodes: Vec<JsonNode>,
    #[serde(default)]
    storyboards: Vec<JsonStoryboard>,
}

fn default_one_u32() -> u32 {
    1
}
fn default_width() -> f32 {
    1920.0
}
fn default_height() -> f32 {
    1080.0
}
fn default_one_f32() -> f32 {
    1.0
}
fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
struct JsonPoint {
    #[serde(default)]
    x: f32,
    #[serde(default)]
    y: f32,
}

#[derive(Deserialize)]
struct JsonStop {
    #[serde(default)]
    position: f32,
    #[serde(default)]
    color: String,
}

#[derive(Deserialize)]
struct JsonBrush {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    color: String,
    start: Option<JsonPoint>,
    end: Option<JsonPoint>,
    #[serde(default)]
    stops: Vec<JsonStop>,
}

#[derive(Deserialize)]
struct JsonField {
    #[serde(default)]
    label: String,
}

#[derive(Deserialize)]
struct JsonText {
    #[serde(default)]
    string: String,
    #[serde(rename = "fontFamily", default = "default_font")]
    font_family: String,
    #[serde(rename = "fontSize", default = "default_font_size")]
    font_size: f32,
    #[serde(default = "default_weight")]
    weight: u16,
    #[serde(default)]
    italic: bool,
    #[serde(default)]
    uppercase: bool,
    #[serde(default)]
    wrap: bool,
    #[serde(rename = "lineSpacing", default)]
    line_spacing: f32,
    #[serde(default)]
    alignment: String,
    #[serde(rename = "verticalAlignment", default)]
    vertical_alignment: String,
    #[serde(default)]
    fit: String,
}

fn default_font() -> String {
    "Segoe UI".into()
}
fn default_font_size() -> f32 {
    32.0
}
fn default_weight() -> u16 {
    400
}

#[derive(Deserialize)]
struct JsonNode {
    #[serde(default)]
    name: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    x: f32,
    #[serde(default)]
    y: f32,
    #[serde(default)]
    width: f32,
    #[serde(default)]
    height: f32,
    #[serde(rename = "cornerRadius", default)]
    corner_radius: f32,
    #[serde(default)]
    rotation: f32,
    #[serde(default = "default_one_f32")]
    opacity: f32,
    #[serde(default = "default_true")]
    visible: bool,
    fill: Option<JsonBrush>,
    stroke: Option<JsonBrush>,
    #[serde(rename = "strokeWidth", default)]
    stroke_width: f32,
    field: Option<JsonField>,
    text: Option<JsonText>,
}

#[derive(Deserialize)]
struct JsonAnim {
    #[serde(default)]
    target: String,
    #[serde(default)]
    effect: String,
    #[serde(default)]
    direction: String,
    #[serde(default)]
    delay: f32,
    #[serde(default)]
    duration: f32,
    #[serde(default)]
    easing: String,
    #[serde(rename = "fromCenter", default)]
    from_center: bool,
    #[serde(default)]
    reverse: bool,
}

#[derive(Deserialize)]
struct JsonStoryboard {
    #[serde(default)]
    kind: String,
    #[serde(default)]
    animations: Vec<JsonAnim>,
}

fn to_brush(brush: Option<JsonBrush>) -> Brush {
    let Some(b) = brush else {
        return Brush::Solid(Color32::TRANSPARENT);
    };
    if b.kind.eq_ignore_ascii_case("linear") && b.stops.len() >= 2 {
        let start = b
            .start
            .map_or(Vec2::new(0.0, 0.0), |p| Vec2::new(p.x, p.y));
        let end = b.end.map_or(Vec2::new(0.0, 1.0), |p| Vec2::new(p.x, p.y));
        let stops = b
            .stops
            .into_iter()
            .map(|st| (st.position.clamp(0.0, 1.0), parse_hex_rgba(&st.color)))
            .collect();
        Brush::Linear {
            start,
            end,
            stops,
            wrap: Wrap::Clamp,
        }
    } else {
        Brush::Solid(parse_hex_rgba(&b.color))
    }
}

fn brush_color(brush: Option<&JsonBrush>, fallback: Color32) -> Color32 {
    brush.map_or(fallback, |b| {
        if !b.color.is_empty() {
            parse_hex_rgba(&b.color)
        } else if let Some(first) = b.stops.first() {
            parse_hex_rgba(&first.color)
        } else {
            fallback
        }
    })
}

fn to_motion(name: &str) -> Motion {
    match name.to_ascii_lowercase().as_str() {
        "fade" => Motion::Fade,
        "reveal" | "wipe" => Motion::Reveal,
        "zoomfade" | "zoom_fade" => Motion::ZoomFade,
        "zoom" => Motion::Zoom,
        "fly" => Motion::Fly,
        "bounce" => Motion::Bounce,
        "expand" => Motion::Expand,
        "rotate" => Motion::Rotate,
        "hidden" => Motion::Hidden,
        "scroll" => Motion::Scroll,
        _ => Motion::Fade,
    }
}

fn to_ease(name: &str) -> Ease {
    match name.to_ascii_lowercase().as_str() {
        "linear" => Ease::Linear,
        "easein" | "in" => Ease::In,
        "easeout" | "out" => Ease::Out,
        "easeinout" | "inout" => Ease::InOut,
        "bouncein" => Ease::BounceIn,
        "bounceout" => Ease::BounceOut,
        _ => Ease::Out,
    }
}

fn to_direction(dir: &str) -> Vec2 {
    match dir.to_ascii_lowercase().as_str() {
        "right" => Vec2::new(1.0, 0.0),
        "up" | "top" => Vec2::new(0.0, -1.0),
        "down" | "bottom" => Vec2::new(0.0, 1.0),
        _ => Vec2::new(-1.0, 0.0),
    }
}

/// Parses a JSON title document (`formatVersion: 1`) into a LiveMix `gt::Document`.
pub(super) fn parse_json_title(raw: &str) -> Result<Document> {
    let parsed: JsonTitle =
        serde_json::from_str(raw).map_err(|e| format!("Invalid JSON title template: {e}"))?;
    if parsed.format_version != 1 {
        return Err(format!(
            "Unsupported JSON title formatVersion: {}",
            parsed.format_version
        ));
    }
    let size = Vec2::new(parsed.width.max(1.0), parsed.height.max(1.0));
    let mut objects = Vec::with_capacity(parsed.nodes.len());
    let mut fields = BTreeMap::new();
    let mut bounds = HashMap::new();

    for node in parsed.nodes {
        let loc = Vec2::new(node.x, node.y);
        let sz = Vec2::new(node.width.max(0.0), node.height.max(0.0));
        bounds.insert(node.name.clone(), Rect::from_min_size(loc.to_pos2(), sz));

        let kind = if node.kind.eq_ignore_ascii_case("text") {
            let t = node.text.unwrap_or(JsonText {
                string: String::new(),
                font_family: default_font(),
                font_size: default_font_size(),
                weight: default_weight(),
                italic: false,
                uppercase: false,
                wrap: false,
                line_spacing: 0.0,
                alignment: "left".into(),
                vertical_alignment: "center".into(),
                fit: "shrink".into(),
            });
            let horiz = match t.alignment.to_ascii_lowercase().as_str() {
                "center" => 0.5,
                "right" => 1.0,
                _ => 0.0,
            };
            let vert = match t.vertical_alignment.to_ascii_lowercase().as_str() {
                "top" => 0.0,
                "bottom" => 1.0,
                _ => 0.5,
            };
            let color = brush_color(node.fill.as_ref(), Color32::WHITE);
            let stroke = brush_color(node.stroke.as_ref(), Color32::TRANSPARENT);
            let txt = Text {
                value: t.string.clone(),
                family: t.font_family,
                size: t.font_size.max(1.0),
                spacing: t.line_spacing,
                weight: t.weight.clamp(100, 900),
                italic: t.italic,
                horizontal: horiz,
                vertical: vert,
                wrap: t.wrap,
                shrink: t.fit.eq_ignore_ascii_case("shrink"),
                case: if t.uppercase {
                    TextCase::Upper
                } else {
                    TextCase::Normal
                },
                stretch: fontdb::Stretch::Normal,
                color,
                stroke,
                thickness: node.stroke_width.max(0.0),
            };
            if node.field.as_ref().is_some_and(|f| !f.label.is_empty()) || !node.name.is_empty() {
                if node.field.is_some() {
                    fields.insert(node.name.clone(), t.string);
                }
            }
            ObjectKind::Text(txt)
        } else {
            let shape_kind = if node.corner_radius > 0.0 {
                ShapeKind::Rounded(Vec2::splat(node.corner_radius))
            } else {
                ShapeKind::Rectangle
            };
            ObjectKind::Shape {
                kind: shape_kind,
                fill: to_brush(node.fill),
                stroke: to_brush(node.stroke),
                thickness: node.stroke_width.max(0.0),
                cube_depth: None,
            }
        };

        objects.push(Object {
            name: node.name,
            location: loc,
            size: sz,
            opacity: node.opacity.clamp(0.0, 1.0),
            visible: node.visible,
            crop: None,
            skew: Vec2::ZERO,
            shadow: None,
            rotation: node.rotation.to_radians(),
            mirror: [false, false],
            tilt: [0.0, 0.0],
            mask: None,
            kind,
        });
    }

    let mut entrance = Storyboard::default();
    let mut exit = Storyboard::default();
    let mut data_in = Storyboard::default();
    let mut data_out = Storyboard::default();

    for sb in parsed.storyboards {
        let dst = match sb.kind.to_ascii_lowercase().as_str() {
            "intro" => &mut entrance,
            "outro" => &mut exit,
            "updatein" => &mut data_in,
            "updateout" => &mut data_out,
            _ => continue,
        };
        for a in sb.animations {
            let dur = a.duration.max(0.001);
            let end_t = a.delay.max(0.0) + dur;
            if end_t > dst.seconds {
                dst.seconds = end_t;
            }
            dst.animations
                .entry(a.target)
                .or_default()
                .push(Animation {
                    effect: to_motion(&a.effect),
                    delay: a.delay.max(0.0),
                    duration: dur,
                    direction: to_direction(&a.direction),
                    centered: a.from_center,
                    reverse: a.reverse,
                    ease: to_ease(&a.easing),
                });
        }
    }

    Ok(Document {
        size,
        objects,
        assets: HashMap::new(),
        entrance,
        exit,
        data_in,
        data_out,
        field_boards: HashMap::new(),
        rotations: HashMap::new(),
        drifts: HashMap::new(),
        fields,
        unsupported: BTreeSet::new(),
        ignored: BTreeSet::new(),
        approximated: BTreeSet::new(),
        bounds,
        pages: BTreeMap::new(),
        frames: HashMap::new(),
        sequences: HashSet::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_builtin_json_titles_parse_cleanly() {
        for (id, name, raw) in BUILTIN_TITLES {
            let doc = parse_json_title(raw).unwrap_or_else(|e| panic!("{id} ({name}): {e}"));
            assert_eq!(doc.size, Vec2::new(1920.0, 1080.0), "{id}");
            assert!(!doc.objects.is_empty(), "{id} has objects");
            assert!(!doc.fields.is_empty(), "{id} has editable fields");
            assert!(doc.entrance.seconds > 0.0, "{id} has intro storyboard");
            assert!(doc.exit.seconds > 0.0, "{id} has outro storyboard");
        }
    }

    #[test]
    fn hex_rgba_and_fields_map_correctly() {
        assert_eq!(
            parse_hex_rgba("#11223344"),
            Color32::from_rgba_unmultiplied(0x11, 0x22, 0x33, 0x44)
        );
        assert_eq!(parse_hex_rgba("#FF8800"), Color32::from_rgb(0xff, 0x88, 0x00));
        let doc = load_builtin("builtin:lower-third-clean").unwrap();
        assert_eq!(
            doc.fields.get("Title").map(String::as_str),
            Some("Alex Morgan")
        );
        assert_eq!(
            doc.fields.get("Subtitle").map(String::as_str),
            Some("Live Broadcast Host")
        );
    }
}
