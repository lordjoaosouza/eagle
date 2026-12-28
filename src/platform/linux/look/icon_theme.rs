use super::interface_setting;
use crate::config::home;
use crate::platform::Pixels;
use png::{ColorType, Decoder, Transformations};
use resvg::{tiny_skia, usvg};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

const USUAL_THEME: &str = "Yaru";
const LAST_RESORTS: [&str; 2] = ["Yaru", "Adwaita"];
const SHARED_BY_ALL: &str = "hicolor";
const MOST_THEMES: usize = 12;
const DEEPEST_FOLDER: u8 = 4;

const ANY_SIZE: i32 = 1000;
const FIXED_SVG: i32 = 500;
const LARGEST_SVG_BONUS: i32 = 400;
const LARGEST_PNG: i32 = 256;

type Index = HashMap<String, PathBuf>;

pub fn find(name: &str) -> Option<PathBuf> {
    static INDEXES: Mutex<Vec<Index>> = Mutex::new(Vec::new());
    let mut indexes = INDEXES.lock().unwrap();
    for (n, theme) in themes().iter().enumerate() {
        if indexes.len() <= n {
            indexes.push(index(theme));
        }
        if let Some(path) = indexes[n].get(name) {
            return Some(path.clone());
        }
    }
    None
}

fn themes() -> &'static [PathBuf] {
    static THEMES: OnceLock<Vec<PathBuf>> = OnceLock::new();
    THEMES.get_or_init(|| {
        let chosen = interface_setting("icon-theme").unwrap_or_else(|| USUAL_THEME.into());
        let roots = [
            home().join(".local/share/icons"),
            home().join(".icons"),
            "/usr/local/share/icons".into(),
            "/usr/share/icons".into(),
        ];
        with_parents(&chosen, &roots)
    })
}

fn with_parents(chosen: &str, roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut names = vec![chosen.to_string()];
    let mut folders = vec![];
    let mut next = 0;
    while next < names.len().min(MOST_THEMES) {
        for root in roots {
            let folder = root.join(&names[next]);
            if let Ok(about) = fs::read_to_string(folder.join("index.theme")) {
                add_missing(&mut names, parents_in(&about));
                folders.push(folder);
            }
        }
        next += 1;
        if next == names.len() {
            add_missing(&mut names, LAST_RESORTS.into_iter());
        }
    }
    folders
}

fn add_missing<'a>(names: &mut Vec<String>, more: impl Iterator<Item = &'a str>) {
    for name in more {
        if !names.iter().any(|n| n == name) {
            names.push(name.into());
        }
    }
}

fn parents_in(index_theme: &str) -> impl Iterator<Item = &str> {
    index_theme
        .lines()
        .find_map(|line| line.strip_prefix("Inherits="))
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|name| !name.is_empty() && *name != SHARED_BY_ALL)
}

fn index(theme: &Path) -> Index {
    let mut found = HashMap::new();
    walk(theme, 0, &mut found);
    found
}

fn walk(folder: &Path, depth: u8, found: &mut Index) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();
        if depth < DEEPEST_FOLDER && path.is_dir() {
            walk(&path, depth + 1, found);
            continue;
        }
        let part = |p: Option<&std::ffi::OsStr>| p.and_then(|s| s.to_str()).map(str::to_string);
        let (Some(name), Some("svg" | "png")) =
            (part(path.file_stem()), part(path.extension()).as_deref())
        else {
            continue;
        };
        let is_better = |old: &PathBuf| quality(&path) > quality(old);
        if found.get(&name).is_none_or(is_better) {
            found.insert(name, path);
        }
    }
}

fn quality(icon: &Path) -> i32 {
    let path = icon.to_string_lossy();
    if !path.ends_with(".svg") {
        return folder_size(&path).min(LARGEST_PNG);
    }
    if path.contains("scalable") || path.contains("symbolic") {
        ANY_SIZE
    } else {
        FIXED_SVG + folder_size(&path).min(LARGEST_SVG_BONUS)
    }
}

fn folder_size(path: &str) -> i32 {
    let size = |folder: &str| {
        let (folder, scale) = match folder.strip_suffix("@2x") {
            Some(folder) => (folder, 2),
            None => (folder, 1),
        };
        let side: i32 = folder.split('x').next()?.parse().ok()?;
        Some(side * scale)
    };
    path.split('/').find_map(size).unwrap_or(0)
}

pub fn load(path: &Path, side: u32) -> Option<Pixels> {
    if path.extension().is_some_and(|e| e == "png") {
        load_png(path)
    } else {
        draw_svg(&fs::read(path).ok()?, side)
    }
}

fn load_png(path: &Path) -> Option<Pixels> {
    let mut decoder = Decoder::new(BufReader::new(File::open(path).ok()?));
    decoder.set_transformations(Transformations::normalize_to_color8() | Transformations::ALPHA);
    let mut reader = decoder.read_info().ok()?;
    let mut rgba = vec![0; reader.output_buffer_size()?];
    let frame = reader.next_frame(&mut rgba).ok()?;
    (frame.color_type == ColorType::Rgba).then_some(Pixels {
        w: frame.width,
        h: frame.height,
        rgba,
    })
}

fn draw_svg(svg: &[u8], side: u32) -> Option<Pixels> {
    let options = usvg::Options::default();
    let tree = usvg::Tree::from_data(svg, &options, &usvg::Resolvers::default()).ok()?;
    let mut image = tiny_skia::Pixmap::new(side, side)?;
    let scale = side as f32 / tree.size().width().max(tree.size().height());
    let transform = tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut image.as_mut());
    let rgba = image.pixels().iter().flat_map(|p| {
        let c = p.demultiply();
        [c.red(), c.green(), c.blue(), c.alpha()]
    });
    Some(Pixels {
        w: side,
        h: side,
        rgba: rgba.collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::temp_dir;

    #[test]
    fn prefers_large_icons() {
        let q = |p: &str| quality(Path::new(p));
        assert!(q("/i/T/scalable/places/folder.svg") > q("/i/T/48x48@2x/places/folder.png"));
        assert!(q("/i/T/48x48@2x/places/folder.png") > q("/i/T/48x48/places/folder.png"));
        assert!(q("/i/T/64/places/folder.svg") > q("/i/T/16/places/folder.svg"));
    }

    #[test]
    fn a_theme_falls_back_to_its_parents() {
        let root = temp_dir("icon-themes");
        for (name, about) in [
            ("Mine", "[Icon Theme]\nInherits=Parent, hicolor,Mine\n"),
            ("Parent", "[Icon Theme]\n"),
            ("Adwaita", ""),
            ("hicolor", ""),
        ] {
            fs::create_dir(root.join(name)).unwrap();
            fs::write(root.join(name).join("index.theme"), about).unwrap();
        }
        let themes = with_parents("Mine", std::slice::from_ref(&root));
        assert_eq!(themes, ["Mine", "Parent", "Adwaita"].map(|n| root.join(n)));
    }

    #[test]
    fn finds_the_best_file_of_a_theme() {
        let theme = temp_dir("icon-index");
        for file in [
            "16x16/a.png",
            "48x48/a.png",
            "scalable/b.svg",
            "48x48/b.png",
        ] {
            let path = theme.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "").unwrap();
        }
        fs::write(theme.join("48x48/c.txt"), "").unwrap();
        let found = index(&theme);
        assert_eq!(found["a"], theme.join("48x48/a.png"));
        assert_eq!(found["b"], theme.join("scalable/b.svg"));
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn draws_svg_with_straight_alpha() {
        let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" width="2" height="2">
            <rect width="2" height="2" fill="red" fill-opacity=".5"/></svg>"#;
        let p = draw_svg(svg, 4).unwrap();
        assert_eq!((p.w, p.h, p.rgba.len()), (4, 4, 64));
        assert_eq!(p.rgba[0], 255);
        assert!((126..=129).contains(&p.rgba[3]));
    }
}
