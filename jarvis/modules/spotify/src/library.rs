use crate::parse::{Now, Track, valid_uri};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{fs, path::PathBuf};

const MAX_PLAYLISTS: usize = 60;
const MAX_TRACKS: usize = 100;

#[derive(Serialize, Deserialize)]
struct Playlist {
    uri: String,
    title: String,
    tracks: Vec<Track>,
}

/// История Spotify Connect на этой колонке. Soloist не отдаёт всю медиатеку аккаунта.
#[derive(Default)]
pub(crate) struct Library {
    path: Option<PathBuf>,
    recent: Vec<Playlist>,
}

fn playlist_uri(uri: &str) -> bool {
    uri.strip_prefix("spotify:playlist:").is_some_and(|id| {
        !id.is_empty() && id.len() <= 64 && id.bytes().all(|c| c.is_ascii_alphanumeric())
    })
}

fn playable(uri: &str) -> bool {
    (uri.starts_with("spotify:track:") || uri.starts_with("spotify:episode:")) && valid_uri(uri)
}

impl Library {
    pub fn open(path: Option<PathBuf>) -> Self {
        let mut recent = path.as_ref()
            .and_then(|p| fs::read(p).ok())
            .and_then(|bytes| serde_json::from_slice::<Vec<Playlist>>(&bytes).ok())
            .unwrap_or_default();
        recent.retain(|p| playlist_uri(&p.uri));
        recent.truncate(MAX_PLAYLISTS);
        for p in &mut recent {
            p.tracks.retain(|t| playable(&t.id));
            p.tracks.truncate(MAX_TRACKS);
        }
        Self { path, recent }
    }

    fn save(&self) -> std::io::Result<()> {
        use std::io::Write;
        let Some(path) = &self.path else { return Ok(()) };
        let tmp = path.with_extension("tmp");
        let mut options = fs::OpenOptions::new();
        #[cfg(unix)]
        std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
        let mut file = options.create(true).truncate(true).write(true).open(&tmp)?;
        file.write_all(&serde_json::to_vec(&self.recent)?)?;
        fs::rename(tmp, path)
    }

    pub fn remember(&mut self, now: &Now, upcoming: Vec<Track>) {
        if !playlist_uri(&now.context_uri) || !playable(&now.uri) {
            return;
        }
        let index = self.recent.iter().position(|p| p.uri == now.context_uri);
        let mut changed = index != Some(0);
        let mut playlist = match index {
            Some(i) => self.recent.remove(i),
            None => Playlist { uri: now.context_uri.clone(), title: "Плейлист Spotify".into(), tracks: Vec::new() },
        };
        let name = now.context_name.trim();
        if !name.is_empty() && playlist.title != name {
            playlist.title = name.to_owned();
            changed = true;
        }
        let current = Track {
            id: now.uri.clone(), title: now.title.clone(), author: now.artist.clone(), art: now.cover.clone(),
        };
        for track in std::iter::once(current).chain(upcoming) {
            if playable(&track.id) && !playlist.tracks.iter().any(|t| t.id == track.id) {
                if playlist.tracks.len() == MAX_TRACKS {
                    playlist.tracks.remove(0);
                }
                playlist.tracks.push(track);
                changed = true;
            }
        }
        self.recent.insert(0, playlist);
        self.recent.truncate(MAX_PLAYLISTS);
        if changed && let Err(e) = self.save() {
            log::warn!("spotify: не удалось сохранить плейлисты: {e}");
        }
    }

    pub fn list(&self) -> Value {
        let playlists: Vec<_> = self.recent.iter().map(|p| json!({
            "ID":p.uri, "Title":p.title, "Author":"На Станции", "Count":p.tracks.len(),
            "Art":p.tracks.first().map(|t| t.art.as_str()).unwrap_or_default()
        })).collect();
        json!({"playlists":playlists})
    }

    pub fn contains(&self, id: &str) -> bool {
        self.recent.iter().any(|p| p.uri == id)
    }

    pub fn items(&self, id: &str) -> Result<Value, String> {
        let p = self.recent.iter().find(|p| p.uri == id)
            .ok_or("Сначала откройте этот плейлист в Spotify на Станции")?;
        Ok(json!({"tracks":p.tracks, "total":p.tracks.len()}))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_survives_restart_and_keeps_contexts_separate() {
        let file = std::env::temp_dir().join(format!("spotify-history-{}.json", std::process::id()));
        let _ = fs::remove_file(&file);
        let mut lib = Library::open(Some(file.clone()));
        let mut now = Now { uri: "spotify:track:abc".into(), context_uri: "spotify:album:one".into(), ..Now::default() };
        lib.remember(&now, vec![]);
        assert_eq!(lib.list()["playlists"], json!([]));
        now.context_uri = "spotify:playlist:first".into();
        now.context_name = "Первый".into();
        let next = Track { id: "spotify:track:def".into(), ..Track::default() };
        lib.remember(&now, vec![next.clone(), next]);
        now.context_name = "Второй".into();
        now.context_uri = "spotify:playlist:second".into();
        lib.remember(&now, vec![]);
        let saved = Library::open(Some(file.clone()));
        fs::remove_file(file).unwrap();
        assert_eq!(saved.list()["playlists"][0]["Title"], "Второй");
        assert_eq!(saved.items("spotify:playlist:first").unwrap()["total"], 2);
        assert_eq!(saved.items("spotify:playlist:second").unwrap()["total"], 1);
        assert!(!saved.contains("spotify:track:abc"));
    }
}
