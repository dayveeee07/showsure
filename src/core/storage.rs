use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::adapter;
use super::model::{PlaylistId, SCHEMA_VERSION, State};
use super::{Item, Presentation, Room, unique_id};

pub struct Store {
    directory: PathBuf,
}

impl Store {
    pub fn local() -> io::Result<Self> {
        let base = std::env::var_os("LOCALAPPDATA")
            .filter(|path| !path.is_empty())
            .ok_or_else(|| {
                io::Error::new(io::ErrorKind::NotFound, "LOCALAPPDATA is unavailable")
            })?;
        Ok(Self::new(PathBuf::from(base).join("ShowSure")))
    }

    pub fn new(data_root: PathBuf) -> Self {
        Self {
            directory: data_root.join("v2"),
        }
    }

    pub fn root(&self) -> &Path {
        &self.directory
    }

    pub fn save(&self, presentation: &mut Presentation) -> io::Result<()> {
        let mut updated = presentation.clone();
        self.write(|state| adapter::save_playlist(state, &mut updated))?;
        *presentation = updated;
        Ok(())
    }

    pub fn open(&self, id: &str) -> io::Result<Presentation> {
        let Loaded { state, .. } = self.load()?;
        let playlist = state
            .content
            .playlists
            .iter()
            .find(|playlist| playlist.id.as_str() == id)
            .ok_or_else(|| {
                io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("Presentation {id:?} not found"),
                )
            })?;
        Ok(adapter::open_playlist(&state.content, playlist))
    }

    pub fn recent(&self) -> io::Result<Vec<Presentation>> {
        let Loaded { state, .. } = self.load()?;
        Ok(state
            .content
            .playlists
            .iter()
            .map(|playlist| adapter::open_playlist(&state.content, playlist))
            .collect())
    }

    pub fn library(&self) -> io::Result<Vec<Item>> {
        let Loaded { state, .. } = self.load()?;
        Ok(state
            .content
            .items
            .iter()
            .map(adapter::library_item_for_operator)
            .collect())
    }

    pub fn last_opened_playlist(&self) -> io::Result<Option<String>> {
        Ok(self
            .load()?
            .state
            .last_opened_playlist
            .map(|id| id.as_str().to_owned()))
    }

    pub fn remember_opened_playlist(&self, id: &str) -> io::Result<()> {
        self.write(|state| {
            state.last_opened_playlist = Some(PlaylistId::new(id));
            Ok(())
        })
    }

    pub fn load_room(&self) -> io::Result<Room> {
        adapter::open_room(&self.load()?.state)
    }

    pub fn save_room(&self, room: &Room) -> io::Result<()> {
        self.write(|state| adapter::save_room(state, room))
    }

    fn load(&self) -> io::Result<Loaded> {
        let primary_path = self.directory.join("state.json");
        let backup_path = self.directory.join("state.json.bak");
        let primary = match read_state(&primary_path) {
            Ok(Some((state, bytes))) => {
                return Ok(Loaded {
                    state,
                    primary: Some(bytes),
                });
            }
            Err(error) if error.kind() == io::ErrorKind::Unsupported => return Err(error),
            other => other,
        };
        let backup = read_state(&backup_path);
        match (primary, backup) {
            (_, Ok(Some((state, _)))) => Ok(Loaded {
                state,
                primary: None,
            }),
            (Ok(None), Ok(None)) => Ok(Loaded {
                state: adapter::empty_state(),
                primary: None,
            }),
            (primary, backup) => Err(invalid_data(format!(
                "Could not open {} ({}) or {} ({}). Restore a valid ShowSure v2 state before saving.",
                primary_path.display(),
                failed_copy(primary),
                backup_path.display(),
                failed_copy(backup)
            ))),
        }
    }

    fn write(&self, update: impl FnOnce(&mut State) -> io::Result<()>) -> io::Result<()> {
        fs::create_dir_all(&self.directory)?;
        let lock_path = self.directory.join("state.lock");
        let lock = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&lock_path)?;
        match lock.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => {
                return Err(io::Error::new(
                    io::ErrorKind::WouldBlock,
                    format!(
                        "{} is in use by another save. Retry once it finishes.",
                        lock_path.display()
                    ),
                ));
            }
            Err(std::fs::TryLockError::Error(error)) => return Err(error),
        }

        // Read under the lock so a stale operator or room write cannot replace the other section.
        let Loaded { mut state, primary } = self.load()?;
        update(&mut state)?;
        state.validate().map_err(invalid_data)?;
        let bytes = serde_json::to_vec_pretty(&state).map_err(io::Error::other)?;
        if let Some(previous) = primary {
            if previous == bytes {
                return Ok(());
            }
            write_atomic(&self.directory.join("state.json.bak"), &previous)?;
        }
        write_atomic(&self.directory.join("state.json"), &bytes)
    }
}

struct Loaded {
    state: State,
    primary: Option<Vec<u8>>,
}

type StateCopy = io::Result<Option<(State, Vec<u8>)>>;

fn read_state(path: &Path) -> StateCopy {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(error),
    };

    #[derive(Deserialize)]
    struct Version {
        schema_version: u64,
    }

    let version: Version = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
    if version.schema_version > u64::from(SCHEMA_VERSION) {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            format!(
                "{} uses schema version {}. Open it with a newer version of ShowSure.",
                path.display(),
                version.schema_version
            ),
        ));
    }
    let state: State = serde_json::from_slice(&bytes).map_err(io::Error::other)?;
    state.validate().map_err(invalid_data)?;
    Ok(Some((state, bytes)))
}

fn failed_copy(copy: StateCopy) -> String {
    match copy {
        Ok(_) => "not found".to_owned(),
        Err(error) => error.to_string(),
    }
}

pub(super) fn invalid_data(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let temporary = path.with_extension(format!("{}.tmp", unique_id()));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let written = file.write_all(data).and_then(|()| file.sync_all());
    drop(file);
    let result = written.and_then(|()| fs::rename(&temporary, path));
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

#[cfg(test)]
mod tests;
