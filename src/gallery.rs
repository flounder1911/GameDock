//! Finds the screenshots people took in their games. Nothing is copied, changed or sent anywhere.

use crate::core::*;
use crate::scanner::file_name;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Clone, Debug, PartialEq)]
pub struct Shot {
    pub file: PathBuf,
    /// The id of the game in the library. Empty when it isn't known.
    pub game: String,
    pub name: String,
    pub when: u64,
}

const MOST: usize = 3000;

/// Where to look besides the games' own folders.
pub struct Places {
    pub steam: Option<PathBuf>,
    /// Windows' own game captures.
    pub captures: Option<PathBuf>,
    /// NVIDIA and AMD make a folder per game in here.
    pub videos: Option<PathBuf>,
    /// Folders people added themselves.
    pub mine: Vec<PathBuf>,
}

impl Places {
    pub fn of(s: &State) -> Places {
        let videos = shell_folder("My Video");
        Places {
            steam: crate::scanner::steam_root(),
            captures: shell_folder("{EDC0FE71-98D8-4F4A-B920-C8DC133CB165}").or_else(|| videos.as_ref().map(|v| v.join("Captures"))),
            videos,
            mine: s.shot_dirs.clone(),
        }
    }
}

fn entries(dir: &Path) -> Vec<PathBuf> {
    fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.path()).collect()
}

fn is_picture(p: &Path) -> bool {
    p.extension().is_some_and(|e| ["png", "jpg", "jpeg", "webp"].contains(&e.to_string_lossy().to_lowercase().as_str()))
}

/// Newest first.
pub fn find(games: &[Game], places: &Places) -> Vec<Shot> {
    let mut out: Vec<Shot> = Vec::new();
    let mut seen = HashSet::new();
    let mut add = |file: PathBuf, game: Option<&Game>, other: &str| {
        let Some(meta) = file.metadata().ok().filter(|m| m.is_file() && m.len() > 0 && is_picture(&file)) else { return };
        if !seen.insert(file.to_string_lossy().to_lowercase()) {
            return;
        }
        let when = meta.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        out.push(Shot { file, game: game.map(|g| g.id.clone()).unwrap_or_default(), name: game.map_or(other.to_string(), |g| g.name.clone()), when });
    };
    // Windows names a picture "Game 12_27_2026 1_02_03 AM.png". The longest name wins, so a second
    // part of a series isn't taken for the first.
    let named = |text: &str| {
        let text = normalize(text);
        games.iter().filter(|g| { let n = normalize(&g.name); n.len() > 2 && text.starts_with(&n) }).max_by_key(|g| normalize(&g.name).len())
    };
    for user in places.steam.iter().flat_map(|s| entries(&s.join("userdata"))) {
        for app in entries(&user.join("760").join("remote")) {
            let id = file_name(&app);
            let game = games.iter().find(|g| g.steam_id.as_deref() == Some(id.as_str()));
            for f in entries(&app.join("screenshots")) {
                add(f, game, "Another Steam game");
            }
        }
    }
    for g in games {
        // On Windows "screenshots" finds "ScreenShots" too.
        for f in g.dir.iter().flat_map(|d| entries(&d.join("screenshots"))) {
            add(f, Some(g), "");
        }
    }
    for f in places.captures.iter().flat_map(|c| entries(c)) {
        let game = named(&f.file_stem().unwrap_or_default().to_string_lossy());
        add(f, game, "Windows captures");
    }
    for dir in places.videos.iter().flat_map(|v| entries(v)).filter(|d| d.is_dir()) {
        // Only folders named after a game: the rest are people's own videos.
        if let Some(g) = games.iter().find(|g| normalize(&g.name) == normalize(&file_name(&dir))) {
            for f in entries(&dir) {
                add(f, Some(g), "");
            }
        }
    }
    for dir in &places.mine {
        let mut folders = vec![dir.clone()];
        folders.extend(entries(dir).into_iter().filter(|d| d.is_dir()));
        for d in folders {
            let inside = file_name(&d);
            for f in entries(&d) {
                let game = named(&f.file_stem().unwrap_or_default().to_string_lossy()).or_else(|| named(&inside));
                add(f, game, &inside);
            }
        }
    }
    out.sort_by(|a, b| b.when.cmp(&a.when).then_with(|| b.file.cmp(&a.file)));
    out.truncate(MOST);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screenshots_are_found_and_belong_to_their_game() {
        let dir = std::env::temp_dir().join(format!("gamedock-gallery-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let put = |rel: &str| {
            let f = dir.join(rel);
            fs::create_dir_all(f.parent().unwrap()).unwrap();
            fs::write(&f, "x").unwrap();
        };
        for f in [
            r"steam\userdata\1\760\remote\10\screenshots\a.jpg", r"steam\userdata\1\760\remote\10\screenshots\thumbnails\a.jpg", r"steam\userdata\1\760\remote\99\screenshots\b.jpg",
            r"captures\Portal 2 12_27_2026 1_02_03 AM.png", r"captures\Portal 12_27_2026 1_02_03 AM.png", r"captures\Portal 2 clip.mp4", r"captures\Notepad.png",
            r"videos\Portal 2\c.png", r"videos\Family\private.png", r"games\craft\screenshots\d.png", r"mine\e.png", r"mine\Portal\f.png",
        ] {
            put(f);
        }
        fs::write(dir.join(r"mine\empty.png"), "").unwrap();
        let g = |id: &str, name: &str, steam: Option<&str>, folder: Option<&str>| Game { id: id.into(), name: name.into(), steam_id: steam.map(Into::into), dir: folder.map(|f| dir.join(f)), ..Default::default() };
        let games = [g("p1", "Portal", Some("5"), None), g("p2", "Portal 2", Some("10"), None), g("mc", "Craft", None, Some(r"games\craft"))];
        let places = Places { steam: Some(dir.join("steam")), captures: Some(dir.join("captures")), videos: Some(dir.join("videos")), mine: vec![dir.join("mine"), dir.join("mine"), dir.join("gone")] };
        let all = find(&games, &places);
        let mut got: Vec<(String, String)> = all.iter().map(|s| (file_name(&s.file), if s.game.is_empty() { s.name.clone() } else { s.game.clone() })).collect();
        got.sort();
        let want = [("Notepad.png", "Windows captures"), ("Portal 12_27_2026 1_02_03 AM.png", "p1"), ("Portal 2 12_27_2026 1_02_03 AM.png", "p2"), ("a.jpg", "p2"), ("b.jpg", "Another Steam game"), ("c.png", "p2"), ("d.png", "mc"), ("e.png", "mine"), ("f.png", "p1")];
        assert_eq!(got, want.map(|(a, b)| (a.to_string(), b.to_string())));
        assert!(find(&games, &Places { steam: None, captures: None, videos: None, mine: vec![] }).len() == 1);
        fs::remove_dir_all(&dir).unwrap();
    }
}
