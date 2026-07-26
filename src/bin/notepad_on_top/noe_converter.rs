use super::{MicroNoEPack, StageEntry};
use ab_glyph::FontArc;
use image::{Rgb, RgbImage};
use imageproc::drawing::{
    draw_filled_circle_mut, draw_line_segment_mut, draw_text_mut,
};
use roxmltree::Document;
use serde::Deserialize;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::Path,
};

const SIZE: u32 = 3000;

#[derive(Deserialize)]
struct Tree {
    meta: TreeMeta,
    nodes: Vec<TreeNode>,
    edges: Vec<TreeEdge>,
    #[serde(rename = "orbitRadii")]
    orbit_radii: Vec<f32>,
    #[serde(rename = "skillsPerOrbit")]
    skills_per_orbit: Vec<u32>,
}

#[derive(Deserialize)]
struct TreeMeta {
    min_x: f32,
    min_y: f32,
    max_x: f32,
    max_y: f32,
}

#[derive(Deserialize)]
struct TreeNode {
    id: String,
    #[serde(default)]
    name: String,
    x: f32,
    y: f32,
    #[serde(default)]
    group_id: Option<i64>,
    #[serde(default)]
    group_x: Option<f32>,
    #[serde(default)]
    group_y: Option<f32>,
    #[serde(default)]
    orbit: Option<usize>,
    #[serde(default)]
    orbit_index: Option<u32>,
    #[serde(default)]
    ascendancy_name: String,
    #[serde(default)]
    is_notable: bool,
    #[serde(default)]
    is_keystone: bool,
    #[serde(default)]
    is_mastery: bool,
    #[serde(default)]
    is_jewel_socket: bool,
    #[serde(default)]
    is_ascendancy_start: bool,
}

#[derive(Deserialize)]
struct TreeEdge {
    a: String,
    b: String,
}

#[derive(Deserialize)]
struct Gem {
    name: String,
    #[serde(default)]
    color: u8,
}

pub fn convert(source: &Path, resources: &Path, output_root: &Path) -> Result<MicroNoEPack, String> {
    let xml = fs::read_to_string(source).map_err(|e| format!("Cannot read PoB: {e}"))?;
    let document = Document::parse(&xml).map_err(|e| format!("Invalid PoB XML: {e}"))?;
    let tree: Tree = read_json(&resources.join("tree_3_28_pob_lua.json"))?;
    let gems: Vec<Gem> = read_json(&resources.join("poe1_gems_v328.json"))?;
    let gem_colors: HashMap<_, _> = gems.into_iter().map(|gem| (gem.name, gem.color)).collect();
    let skillsets = collect_skillsets(&document, &gem_colors);
    let build = document.descendants().find(|node| node.has_tag_name("Build"));
    let ascendancy = build
        .and_then(|node| node.attribute("ascendClassName"))
        .unwrap_or("");
    let build_name = source
        .file_stem()
        .and_then(|name| name.to_str())
        .unwrap_or("build")
        .to_owned();
    let output_dir = output_root.join(sanitize(&build_name));
    let image_dir = output_dir.join("images");
    fs::create_dir_all(&image_dir).map_err(|e| format!("Cannot create build cache: {e}"))?;
    let mut stages = Vec::new();

    for (index, spec) in document
        .descendants()
        .filter(|node| node.has_tag_name("Spec"))
        .enumerate()
    {
        let title = spec.attribute("title").unwrap_or("Stage").to_owned();
        let allocated: HashSet<_> = spec
            .attribute("nodes")
            .unwrap_or("")
            .split(',')
            .filter(|id| !id.is_empty())
            .map(str::to_owned)
            .collect();
        let stem = format!("{:02}_{}", index + 1, sanitize(&title));
        let plain_path = image_dir.join(format!("{stem}_plain.png"));
        let label_path = image_dir.join(format!("{stem}.png"));
        render_tree(&tree, ascendancy, &allocated, &plain_path, &label_path)?;
        stages.push(StageEntry {
            title: title.clone(),
            gems_text: skillsets
                .get(&title)
                .or_else(|| skillsets.get("__default__"))
                .cloned()
                .unwrap_or_default(),
            image_path: path_text(&label_path),
            image_path_plain: path_text(&plain_path),
        });
    }

    let notes_text = document
        .descendants()
        .find(|node| node.has_tag_name("Notes"))
        .and_then(|node| node.text())
        .unwrap_or("")
        .trim()
        .to_owned();
    let pack = MicroNoEPack {
        build_name: build_name.clone(),
        source_pob: path_text(source),
        generated_at: String::new(),
        notes_text,
        stages,
    };
    let output_file = output_dir.join(format!("{}.micro_noe.json", sanitize(&build_name)));
    let json = serde_json::to_string_pretty(&pack).map_err(|e| e.to_string())?;
    fs::write(output_file, json).map_err(|e| format!("Cannot save build cache: {e}"))?;
    Ok(pack)
}

fn read_json<T: for<'a> Deserialize<'a>>(path: &Path) -> Result<T, String> {
    let text = fs::read_to_string(path)
        .map_err(|e| format!("Cannot read resource {}: {e}", path.display()))?;
    serde_json::from_str(&text)
        .map_err(|e| format!("Invalid resource {}: {e}", path.display()))
}

fn collect_skillsets(document: &Document<'_>, colors: &HashMap<String, u8>) -> HashMap<String, String> {
    let active = document
        .descendants()
        .find(|node| node.has_tag_name("Skills"))
        .and_then(|node| node.attribute("activeSkillSet"))
        .unwrap_or("");
    let mut output = HashMap::new();
    for set in document.descendants().filter(|node| node.has_tag_name("SkillSet")) {
        let mut lines = Vec::new();
        for skill in set.children().filter(|node| node.has_tag_name("Skill")) {
            if skill.attribute("enabled") != Some("true") {
                continue;
            }
            let gems: Vec<_> = skill
                .children()
                .filter(|node| node.has_tag_name("Gem") && node.attribute("enabled") == Some("true"))
                .filter_map(|node| node.attribute("nameSpec"))
                .filter(|name| !name.is_empty())
                .collect();
            if !gems.is_empty() {
                lines.push(format_gems(&gems, colors));
            }
        }
        let text = lines.join("\n");
        let title = set.attribute("title").unwrap_or("").to_owned();
        output.insert(title, text.clone());
        if set.attribute("id") == Some(active) {
            output.insert("__default__".to_owned(), text);
        }
    }
    if !output.contains_key("__default__") {
        let fallback = output.values().find(|value| !value.is_empty()).cloned().unwrap_or_default();
        output.insert("__default__".to_owned(), fallback);
    }
    output
}

fn format_gems(gems: &[&str], colors: &HashMap<String, u8>) -> String {
    let sockets = gems
        .iter()
        .map(|name| socket_code(*colors.get(*name).unwrap_or(&0)))
        .collect::<Vec<_>>()
        .join("-");
    let names = gems
        .iter()
        .map(|name| format!("{}{}^0", color_code(*colors.get(*name).unwrap_or(&0)), name))
        .collect::<Vec<_>>()
        .join(" ^7- ");
    format!("[{sockets}] {names}")
}

fn socket_code(color: u8) -> &'static str {
    match color {
        1 => "^xE07070R^0",
        2 => "^x70D070G^0",
        3 => "^x7070FFB^0",
        _ => "^0W^0",
    }
}

fn color_code(color: u8) -> &'static str {
    match color {
        1 => "^xE07070",
        2 => "^x70D070",
        3 => "^x7070FF",
        _ => "^0",
    }
}

fn render_tree(
    tree: &Tree,
    ascendancy: &str,
    allocated: &HashSet<String>,
    plain_path: &Path,
    label_path: &Path,
) -> Result<(), String> {
    let positions: HashMap<_, _> = tree
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node_position(node, tree)))
        .collect();
    let node_index: HashMap<_, _> = tree
        .nodes
        .iter()
        .enumerate()
        .map(|(index, node)| (node.id.as_str(), index))
        .collect();
    let special_groups: HashSet<_> = tree
        .nodes
        .iter()
        .filter(|node| !node.ascendancy_name.is_empty())
        .filter_map(|node| node.group_id)
        .collect();
    let show_ascendancy = tree.nodes.iter().any(|node| {
        allocated.contains(&node.id)
            && node.ascendancy_name == ascendancy
            && !node.is_ascendancy_start
    });
    let visible_special: HashSet<_> = tree
        .nodes
        .iter()
        .filter(|node| show_ascendancy && node.ascendancy_name == ascendancy)
        .filter_map(|node| node.group_id)
        .collect();
    let visible = |node: &TreeNode| {
        node.group_id.is_some_and(|group| {
            visible_special.contains(&group) || !special_groups.contains(&group)
        })
    };
    let scale = (SIZE as f32 / (tree.meta.max_x - tree.meta.min_x))
        .min(SIZE as f32 / (tree.meta.max_y - tree.meta.min_y));
    let project = |(x, y): (f32, f32)| {
        ((x - tree.meta.min_x) * scale, (y - tree.meta.min_y) * scale)
    };
    let mut image = RgbImage::from_pixel(SIZE, SIZE, Rgb([6, 9, 16]));

    for edge in &tree.edges {
        let Some((&a_index, &b_index)) = node_index.get(edge.a.as_str()).zip(node_index.get(edge.b.as_str())) else {
            continue;
        };
        let (a, b) = (&tree.nodes[a_index], &tree.nodes[b_index]);
        if !visible(a) || !visible(b) || hidden_edge(a, b, &special_groups, &visible_special) {
            continue;
        }
        let pa = project(positions[edge.a.as_str()]);
        let pb = project(positions[edge.b.as_str()]);
        let color = if allocated.contains(&edge.a) && allocated.contains(&edge.b) {
            Rgb([84, 154, 255])
        } else {
            Rgb([24, 35, 52])
        };
        draw_line_segment_mut(&mut image, pa, pb, color);
    }

    for node in &tree.nodes {
        if !visible(node) {
            continue;
        }
        let (x, y) = project(positions[node.id.as_str()]);
        let mut radius = if node.is_keystone { 5 } else if node.is_notable { 4 } else { 2 };
        let mut color = Rgb([32, 48, 70]);
        if allocated.contains(&node.id) {
            (radius, color) = allocated_style(node);
        } else if node.group_id.is_some_and(|group| visible_special.contains(&group)) {
            radius = 8;
            color = Rgb([62, 64, 72]);
        }
        draw_filled_circle_mut(&mut image, (x as i32, y as i32), radius, color);
    }
    image.save(plain_path).map_err(|e| format!("Cannot save tree image: {e}"))?;

    let mut labeled = image;
    if let Some(font) = system_font() {
        for node in tree.nodes.iter().filter(|node| {
            allocated.contains(&node.id) && (node.is_keystone || node.is_notable || node.is_mastery)
        }).take(24) {
            let (x, y) = project(positions[node.id.as_str()]);
            let label = compact_label(&node.name);
            draw_text_mut(&mut labeled, Rgb([230, 236, 245]), x as i32 + 16, y as i32 - 11, 24.0, &font, &label);
        }
    }
    labeled.save(label_path).map_err(|e| format!("Cannot save labeled tree: {e}"))
}

fn node_position(node: &TreeNode, tree: &Tree) -> (f32, f32) {
    let (Some(orbit), Some(index)) = (node.orbit, node.orbit_index) else {
        return (node.x, node.y);
    };
    if orbit == 0 {
        return (node.group_x.unwrap_or(node.x), node.group_y.unwrap_or(node.y));
    }
    let Some((&radius, &count)) = tree.orbit_radii.get(orbit).zip(tree.skills_per_orbit.get(orbit)) else {
        return (node.x, node.y);
    };
    let angle = -std::f32::consts::FRAC_PI_2 + std::f32::consts::TAU * index as f32 / count as f32;
    (
        node.group_x.unwrap_or(node.x) + angle.cos() * radius,
        node.group_y.unwrap_or(node.y) + angle.sin() * radius,
    )
}

fn hidden_edge(a: &TreeNode, b: &TreeNode, special: &HashSet<i64>, visible: &HashSet<i64>) -> bool {
    match (a.group_id, b.group_id) {
        (Some(ga), Some(gb)) if ga == gb && visible.contains(&ga) => false,
        (Some(ga), Some(gb)) => special.contains(&ga) || special.contains(&gb),
        _ => true,
    }
}

fn allocated_style(node: &TreeNode) -> (i32, Rgb<u8>) {
    if node.is_keystone {
        (12, Rgb([255, 186, 92]))
    } else if node.is_notable {
        (10, Rgb([255, 111, 111]))
    } else if node.is_mastery {
        (11, Rgb([205, 132, 255]))
    } else if node.is_jewel_socket {
        (10, Rgb([99, 255, 203]))
    } else {
        (6, Rgb([133, 196, 255]))
    }
}

fn system_font() -> Option<FontArc> {
    [
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
    ]
    .iter()
    .find_map(|path| fs::read(path).ok().and_then(|bytes| FontArc::try_from_vec(bytes).ok()))
}

fn sanitize(text: &str) -> String {
    let value: String = text
        .chars()
        .map(|ch| if ch.is_ascii_alphanumeric() || "._-".contains(ch) { ch } else { '_' })
        .collect();
    value.trim_matches('_').to_owned()
}

fn path_text(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn compact_label(label: &str) -> String {
    const LIMIT: usize = 24;
    if label.chars().count() <= LIMIT {
        return label.to_owned();
    }
    format!("{}...", label.chars().take(LIMIT - 3).collect::<String>())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn converts_real_pob_when_fixture_is_available() {
        let Ok(source) = std::env::var("NOE_TEST_POB") else {
            return;
        };
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let output = std::env::temp_dir().join(format!("noe-converter-{}", std::process::id()));
        let resources = output.join("resources");
        fs::create_dir_all(&resources).unwrap();
        fs::copy(manifest.join("data/tree_3_28_pob_lua.json"), resources.join("tree_3_28_pob_lua.json")).unwrap();
        fs::copy(manifest.join("data/poe1_gems_v328.json"), resources.join("poe1_gems_v328.json")).unwrap();
        let pack = convert(Path::new(&source), &resources, &output).unwrap();
        assert!(!pack.stages.is_empty());
        assert!(Path::new(&pack.stages[0].image_path).exists());
    }
}
