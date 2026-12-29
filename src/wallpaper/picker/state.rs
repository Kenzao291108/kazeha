use std::env;
use std::fs;
use std::path::Path;

use amane::Service;

use crate::motion::{self, Glide};
use crate::settings::Settings;

// the formats amane can decode
const EXTENSIONS: [&str; 3] = ["png", "jpg", "jpeg"];

// how long the cards take to slide one place
const SLIDE: u64 = 320;

// the wallpaper picker, a band of cards across the middle of the screen
pub struct Picker {
    pub shown: bool,

    // every wallpaper discovered under the folder, sorted by display name
    pub all_files: Vec<String>,

    // the filtered list shown by the carousel
    pub files: Vec<String>,

    // live type-to-search query
    pub query: String,

    // which card is in the middle, counted without wrapping, so a slide past the end keeps going
    pub position: Glide,
    pub target: i64,

    // fades the band in and out, 0 to 1
    pub opacity: Glide,
}

impl Service for Picker {
    fn new() -> Self {
        Self {
            shown: false,
            all_files: Vec::new(),
            files: Vec::new(),
            query: String::new(),
            position: motion::spatial(0.0, SLIDE),
            target: 0,
            opacity: motion::effects(0.0, motion::DEFAULT_EFFECTS),
        }
    }

    // it only changes through input
    fn listen() {}
}

impl Picker {
    // opens on the wallpaper that is on screen, with the folder read again
    pub fn show(&mut self, current: &str) {
        self.query.clear();
        self.all_files = list_folder();
        self.files = self.all_files.clone();

        let index = self
            .files
            .iter()
            .position(|file| file == current)
            .unwrap_or(0);

        self.target = index as i64;
        self.position = motion::spatial(index as f32, SLIDE);

        self.shown = true;
        self.opacity.to(1.0);
    }

    pub fn hide(&mut self) {
        self.shown = false;
        self.opacity.to(0.0);
    }

    pub fn push_char(&mut self, ch: char) {
        self.query.push(ch);
        self.apply_filter(None);
    }

    pub fn pop_char(&mut self) {
        if self.query.pop().is_some() {
            self.apply_filter(None);
        }
    }

    pub fn clear_query(&mut self) {
        if self.query.is_empty() {
            return;
        }

        let current = self.selected().cloned();
        self.query.clear();
        self.apply_filter(current.as_deref());
    }

    fn apply_filter(&mut self, keep: Option<&str>) {
        let query = self.query.trim().to_lowercase();
        let terms: Vec<&str> = query.split_whitespace().collect();

        if terms.is_empty() {
            self.files = self.all_files.clone();
        } else {
            self.files = self
                .all_files
                .iter()
                .filter(|path| {
                    let name = display_name(path).to_lowercase();
                    terms.iter().all(|term| name.contains(term))
                })
                .cloned()
                .collect();
        }

        let index = keep
            .and_then(|target| self.files.iter().position(|file| file == target))
            .unwrap_or(0);

        self.target = index as i64;
        self.position = motion::spatial(index as f32, SLIDE);
    }

    // by any number of cards, left when negative
    pub fn slide(&mut self, cards: i64) {
        if self.files.len() < 2 {
            return;
        }

        self.target += cards;
        self.position.to(self.target as f32);
    }

    pub fn selected(&self) -> Option<&String> {
        let count = self.files.len() as i64;

        if count == 0 {
            return None;
        }

        let index = self.target.rem_euclid(count);

        self.files.get(index as usize)
    }
}

// the folder from the settings, where a leading ~ means home
pub fn folder() -> String {
    let home = env::var("HOME").expect("failed to find home: HOME is not set");

    let folder = String::from(Settings::read().text("wallpaper_folder"));

    match folder.strip_prefix('~') {
        Some(rest) => format!("{home}{rest}"),
        None => folder,
    }
}

// relative path inside the wallpaper folder, falling back to the filename
pub fn display_name(path: &str) -> String {
    let root = folder();
    let prefix = format!("{}/", root.trim_end_matches('/'));

    if let Some(relative) = path.strip_prefix(&prefix) {
        return String::from(relative);
    }

    Path::new(path)
        .file_name()
        .and_then(|name| name.to_str())
        .map(String::from)
        .unwrap_or_else(|| String::from(path))
}

pub fn list_folder() -> Vec<String> {
    let root = folder();
    let mut files = Vec::new();

    collect_images(Path::new(&root), &mut files);

    // by name whatever its case, like a file manager lists them
    files.sort_by_key(|file| display_name(file).to_lowercase());

    files
}

fn collect_images(dir: &Path, files: &mut Vec<String>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        let path = entry.path();
        let hidden = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.starts_with('.'));

        if hidden {
            continue;
        }

        if path.is_dir() {
            collect_images(&path, files);
            continue;
        }

        let extension = path
            .extension()
            .and_then(|extension| extension.to_str())
            .map(str::to_lowercase)
            .unwrap_or_default();

        if path.is_file() && EXTENSIONS.contains(&extension.as_str()) {
            files.push(path.display().to_string());
        }
    }
}
