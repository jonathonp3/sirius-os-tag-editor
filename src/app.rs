use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;

use adw::prelude::*;
use anyhow::Result;
use glib::ControlFlow;
use gtk::gio;
use gtk4 as gtk;
use libadwaita as adw;
use serde::{Deserialize, Serialize};

use crate::art_window;
use crate::dialogs;
use crate::tools;
use mira::model::{Cover, Field, TagValues, Track, cover_equal};
use mira::tags;

thread_local! {
    static CURRENT_APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) };
}

const FILTER_LABELS: [&str; 13] = [
    "All files",
    "Missing title",
    "Missing artist",
    "Missing album",
    "Missing track number",
    "Missing album art",
    "MP3",
    "FLAC",
    "M4A",
    "AAC",
    "Ogg Vorbis",
    "Ogg Opus",
    "WAV",
];

const SORT_LABELS: [&str; 5] = ["File name", "Title", "Artist", "Album", "Format"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FilterMode {
    All,
    MissingTitle,
    MissingArtist,
    MissingAlbum,
    MissingTrack,
    MissingCover,
    Mp3,
    Flac,
    M4a,
    Aac,
    OggVorbis,
    OggOpus,
    Wav,
}

impl FilterMode {
    fn from_index(index: u32) -> Self {
        match index {
            1 => Self::MissingTitle,
            2 => Self::MissingArtist,
            3 => Self::MissingAlbum,
            4 => Self::MissingTrack,
            5 => Self::MissingCover,
            6 => Self::Mp3,
            7 => Self::Flac,
            8 => Self::M4a,
            9 => Self::Aac,
            10 => Self::OggVorbis,
            11 => Self::OggOpus,
            12 => Self::Wav,
            _ => Self::All,
        }
    }

    fn matches(self, track: &Track) -> bool {
        match self {
            Self::All => true,
            Self::MissingTitle => track.current.title.trim().is_empty(),
            Self::MissingArtist => track.current.artist.trim().is_empty(),
            Self::MissingAlbum => track.current.album.trim().is_empty(),
            Self::MissingTrack => track.current.track.trim().is_empty(),
            Self::MissingCover => track.cover.is_none(),
            Self::Mp3 => track.format.eq_ignore_ascii_case("MP3"),
            Self::Flac => track.format.eq_ignore_ascii_case("FLAC"),
            Self::M4a => track.format.eq_ignore_ascii_case("M4A"),
            Self::Aac => track.format.eq_ignore_ascii_case("AAC"),
            Self::OggVorbis => track.format.eq_ignore_ascii_case("Ogg Vorbis"),
            Self::OggOpus => track.format.eq_ignore_ascii_case("Ogg Opus"),
            Self::Wav => track.format.eq_ignore_ascii_case("WAV"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum SortMode {
    Filename,
    Title,
    Artist,
    Album,
    Format,
}

impl SortMode {
    fn from_index(index: u32) -> Self {
        match index {
            1 => Self::Title,
            2 => Self::Artist,
            3 => Self::Album,
            4 => Self::Format,
            _ => Self::Filename,
        }
    }

    fn compare(self, left: &Track, right: &Track) -> std::cmp::Ordering {
        let key = |track: &Track| -> String {
            match self {
                Self::Filename => track.file_name().to_lowercase(),
                Self::Title => track.current.title.to_lowercase(),
                Self::Artist => track.current.artist.to_lowercase(),
                Self::Album => track.current.album.to_lowercase(),
                Self::Format => track.format.to_lowercase(),
            }
        };
        let left_key = key(left);
        let right_key = key(right);
        let empty_left = left_key.trim().is_empty();
        let empty_right = right_key.trim().is_empty();
        match (empty_left, empty_right) {
            (true, false) => std::cmp::Ordering::Greater,
            (false, true) => std::cmp::Ordering::Less,
            _ => left_key.cmp(&right_key).then_with(|| {
                left.file_name()
                    .to_lowercase()
                    .cmp(&right.file_name().to_lowercase())
            }),
        }
    }
}

#[derive(Serialize, Deserialize, Default)]
struct Config {
    #[serde(default)]
    last_folder: Option<String>,
}

fn config_path() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config")))?;
    Some(base.join("sirius-os").join("mira.json"))
}

fn load_config() -> Config {
    config_path()
        .and_then(|path| std::fs::read_to_string(path).ok())
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

fn save_config(config: &Config) {
    let Some(path) = config_path() else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(config) {
        let _ = std::fs::write(path, text);
    }
}

#[derive(Clone)]
struct TrackSnapshot {
    index: usize,
    current: TagValues,
    cover: Option<Arc<Cover>>,
}

pub struct App {
    pub window: adw::ApplicationWindow,
    list: gtk::ListBox,
    search: gtk::SearchEntry,
    filter: gtk::DropDown,
    sort: gtk::DropDown,
    count_label: gtk::Label,
    selection_label: gtk::Label,
    unsaved_label: gtk::Label,
    pub status_label: gtk::Label,
    cover_picture: gtk::Picture,
    cover_info: gtk::Label,
    choose_cover_button: gtk::Button,
    remove_cover_button: gtk::Button,
    cover_search_button: gtk::Button,
    fields: Vec<(Field, gtk::Entry)>,
    save_button: gtk::Button,
    undo_button: gtk::Button,
    pub tracks: RefCell<Vec<Track>>,
    pub selected: RefCell<Vec<usize>>,
    visible: RefCell<Vec<usize>>,
    filter_mode: Cell<FilterMode>,
    sort_mode: Cell<SortMode>,
    row_labels: RefCell<HashMap<usize, (gtk::Label, gtk::Label)>>,
    guard: Cell<bool>,
    undo_stack: RefCell<Vec<Vec<TrackSnapshot>>>,
    coalescing: Cell<bool>,
    last_folder: RefCell<Option<PathBuf>>,
    allow_close: Cell<bool>,
}

impl App {
    pub fn has_selection(&self) -> bool {
        !self.selected.borrow().is_empty()
    }

    fn status(&self, text: impl AsRef<str>) {
        self.status_label.set_text(text.as_ref());
    }

    pub fn set_status(&self, text: impl AsRef<str>) {
        self.status(text);
    }

    fn has_dirty(&self) -> bool {
        self.tracks.borrow().iter().any(Track::is_dirty)
    }

    fn selected_indices(&self) -> Vec<usize> {
        self.selected.borrow().clone()
    }

    fn push_undo(&self, indices: &[usize]) {
        let tracks = self.tracks.borrow();
        let snapshot: Vec<TrackSnapshot> = indices
            .iter()
            .filter_map(|index| {
                tracks.get(*index).map(|track| TrackSnapshot {
                    index: *index,
                    current: track.current.clone(),
                    cover: track.cover.clone(),
                })
            })
            .collect();
        if snapshot.is_empty() {
            return;
        }
        let mut stack = self.undo_stack.borrow_mut();
        stack.push(snapshot);
        if stack.len() > 50 {
            stack.remove(0);
        }
    }

    fn push_undo_now(&self, indices: &[usize]) {
        self.coalescing.set(false);
        self.push_undo(indices);
    }

    fn update_row_label(&self, index: usize) {
        let Some((title, subtitle)) = self.row_labels.borrow().get(&index).cloned() else {
            return;
        };
        let track = {
            let tracks = self.tracks.borrow();
            tracks.get(index).cloned()
        };
        let Some(track) = track else {
            return;
        };
        let prefix = if track.is_dirty() { "• " } else { "" };
        title.set_text(&format!("{prefix}{}", track.display_title()));
        subtitle.set_text(&track.display_subtitle());
    }

    fn update_all_row_labels(&self) {
        let indices: Vec<usize> = self.row_labels.borrow().keys().copied().collect();
        for index in indices {
            self.update_row_label(index);
        }
    }

    fn update_count_label(&self) {
        let visible = self.visible.borrow().len();
        let total = self.tracks.borrow().len();
        let selected = self.selected.borrow().len();
        let text = if total == 0 {
            "No audio files loaded".to_string()
        } else if visible == total {
            format!("{total} files · {selected} selected")
        } else {
            format!("{visible} of {total} files · {selected} selected")
        };
        self.count_label.set_text(&text);
    }

    fn update_selection_label(&self) {
        let selected = self.selected.borrow().clone();
        let text = if selected.is_empty() {
            "No file selected".to_string()
        } else if selected.len() == 1 {
            self.tracks
                .borrow()
                .get(selected[0])
                .map(Track::file_name)
                .unwrap_or_else(|| "No file selected".into())
        } else {
            format!("{} files selected", selected.len())
        };
        self.selection_label.set_text(&text);
    }

    fn update_dirty_ui(&self) {
        let dirty_count = self
            .tracks
            .borrow()
            .iter()
            .filter(|track| track.is_dirty())
            .count();
        let history = !self.undo_stack.borrow().is_empty();
        self.save_button.set_sensitive(dirty_count > 0);
        self.undo_button.set_sensitive(dirty_count > 0 || history);
        if dirty_count == 0 {
            self.unsaved_label.set_text("No unsaved changes");
        } else if dirty_count == 1 {
            self.unsaved_label.set_text("1 file has unsaved changes");
        } else {
            self.unsaved_label
                .set_text(&format!("{dirty_count} files have unsaved changes"));
        }
        self.window
            .set_title(Some(if dirty_count == 0 { "Mira" } else { "Mira *" }));
    }

    fn load_fields(&self) {
        let selected = self.selected.borrow().clone();
        let tracks = self.tracks.borrow();
        let active = !selected.is_empty();
        self.guard.set(true);
        for (field, entry) in &self.fields {
            if !active {
                entry.set_text("");
                entry.set_placeholder_text(Some("—"));
                entry.set_sensitive(false);
                continue;
            }
            let mut values = selected
                .iter()
                .filter_map(|index| tracks.get(*index))
                .map(|track| field.get(&track.current));
            let first = values.next().unwrap_or("");
            let same = values.all(|value| value == first);
            if same {
                entry.set_text(first);
                entry.set_placeholder_text(if first.is_empty() { Some("—") } else { None });
            } else {
                entry.set_text("");
                entry.set_placeholder_text(Some("Mixed"));
            }
            entry.set_sensitive(true);
        }
        self.guard.set(false);

        let covers: Vec<Option<Arc<Cover>>> = selected
            .iter()
            .filter_map(|index| tracks.get(*index))
            .map(|track| track.cover.clone())
            .collect();
        let first = covers.iter().find_map(|cover| cover.clone());
        let all_same = covers
            .iter()
            .all(|cover| cover_equal(cover, &covers.first().cloned().flatten()));
        if !active {
            self.cover_picture.set_paintable(None::<&gtk::gdk::Texture>);
            self.cover_info.set_text("No cover art");
        } else if all_same {
            match first {
                Some(cover) => {
                    self.show_cover(Some(&cover));
                    self.cover_info
                        .set_text(&format!("{} × {} px", cover.width, cover.height));
                }
                None => {
                    self.cover_picture.set_paintable(None::<&gtk::gdk::Texture>);
                    self.cover_info.set_text("No cover art");
                }
            }
        } else {
            self.show_cover(first.as_deref());
            self.cover_info
                .set_text(&format!("Mixed covers · {} files", selected.len()));
        }
        let any_cover = selected
            .iter()
            .filter_map(|index| tracks.get(*index))
            .any(|track| track.cover.is_some());
        self.choose_cover_button.set_sensitive(active);
        self.cover_search_button.set_sensitive(active);
        self.remove_cover_button.set_sensitive(active && any_cover);
        drop(tracks);

        self.update_selection_label();
    }

    fn show_cover(&self, cover: Option<&Cover>) {
        let Some(cover) = cover else {
            self.cover_picture.set_paintable(None::<&gtk::gdk::Texture>);
            return;
        };
        let bytes = glib::Bytes::from(&cover.data);
        match gtk::gdk::Texture::from_bytes(&bytes) {
            Ok(texture) => self.cover_picture.set_paintable(Some(&texture)),
            Err(_) => self.cover_picture.set_paintable(None::<&gtk::gdk::Texture>),
        }
    }

    fn refresh_list(&self) {
        let query = self.search.text().to_lowercase();
        let filter_mode = self.filter_mode.get();
        let sort_mode = self.sort_mode.get();
        let tracks = self.tracks.borrow();
        let mut visible: Vec<usize> = (0..tracks.len())
            .filter(|index| {
                let track = &tracks[*index];
                if !filter_mode.matches(track) {
                    return false;
                }
                if query.is_empty() {
                    return true;
                }
                let haystack = format!(
                    "{} {} {} {} {} {} {} {} {} {} {} {}",
                    track.file_name(),
                    track.format,
                    track.current.title,
                    track.current.artist,
                    track.current.album,
                    track.current.album_artist,
                    track.current.track,
                    track.current.disc,
                    track.current.date,
                    track.current.genre,
                    track.current.composer,
                    track.current.comment,
                )
                .to_lowercase();
                haystack.contains(&query)
            })
            .collect();
        visible.sort_by(|left, right| sort_mode.compare(&tracks[*left], &tracks[*right]));
        let selected: Vec<usize> = self
            .selected
            .borrow()
            .iter()
            .copied()
            .filter(|index| visible.contains(index))
            .collect();
        let rows: Vec<(usize, gtk::ListBoxRow, gtk::Label, gtk::Label)> = visible
            .iter()
            .map(|index| {
                let track = &tracks[*index];
                let (row, title, subtitle) = build_row(track);
                (*index, row, title, subtitle)
            })
            .collect();
        drop(tracks);

        *self.visible.borrow_mut() = visible.clone();
        *self.selected.borrow_mut() = selected.clone();
        self.guard.set(true);
        self.list.remove_all();
        self.row_labels.borrow_mut().clear();
        for (index, row, title, subtitle) in rows {
            self.row_labels
                .borrow_mut()
                .insert(index, (title, subtitle));
            self.list.append(&row);
        }
        for index in &selected {
            if let Some(position) = visible.iter().position(|candidate| candidate == index)
                && let Some(row) = self.list.row_at_index(position as i32)
            {
                self.list.select_row(Some(&row));
            }
        }
        self.guard.set(false);
        self.load_fields();
        self.update_count_label();
        self.update_dirty_ui();
    }

    fn selected_from_list(&self) -> Vec<usize> {
        let visible = self.visible.borrow();
        self.list
            .selected_rows()
            .into_iter()
            .filter_map(|row| visible.get(row.index() as usize).copied())
            .collect()
    }

    fn load_files(&self, files: Vec<PathBuf>, replace: bool) {
        let mut loaded = Vec::new();
        let mut errors = Vec::new();
        for path in files {
            if !tags::has_audio_extension(&path) {
                continue;
            }
            if !replace && self.tracks.borrow().iter().any(|track| track.path == path) {
                continue;
            }
            match tags::read_track(&path) {
                Ok(track) => loaded.push(track),
                Err(error) => errors.push(format!("{}: {error}", path.display())),
            }
        }
        if replace {
            self.tracks.borrow_mut().clear();
            self.selected.borrow_mut().clear();
            self.undo_stack.borrow_mut().clear();
            self.coalescing.set(false);
        }
        let added_count = loaded.len();
        {
            let mut tracks = self.tracks.borrow_mut();
            for track in loaded {
                if !tracks.iter().any(|existing| existing.path == track.path) {
                    tracks.push(track);
                }
            }
            if (replace || self.selected.borrow().is_empty()) && !tracks.is_empty() {
                self.selected.replace(vec![0]);
            }
        }
        self.refresh_list();
        if errors.is_empty() {
            if added_count == 0 {
                self.status("No supported audio files found");
            } else {
                self.status(format!("Loaded {added_count} files"));
            }
        } else {
            self.status(format!(
                "Loaded {added_count} files; {} failed — {}",
                errors.len(),
                errors[0]
            ));
        }
    }

    fn load_folder_replace(&self, folder: &Path) {
        if !folder.is_dir() {
            self.status(format!("Folder not found: {}", folder.display()));
            return;
        }
        let files = collect_audio_files(folder);
        self.remember_folder(folder);
        self.load_files(files, true);
    }

    fn remember_folder(&self, folder: &Path) {
        *self.last_folder.borrow_mut() = Some(folder.to_path_buf());
        save_config(&Config {
            last_folder: Some(folder.to_string_lossy().into_owned()),
        });
    }

    pub fn open_files_dialog(self: &Rc<Self>) {
        let dialog = gtk::FileDialog::new();
        dialog.set_title("Open audio files");
        dialog.set_modal(true);
        if let Some(folder) = self.last_folder.borrow().as_ref() {
            dialog.set_initial_folder(Some(&gio::File::for_path(folder)));
        }
        let app = self.clone();
        dialog.open_multiple(Some(&self.window), gio::Cancellable::NONE, move |result| {
            let Ok(model) = result else {
                return;
            };
            let mut paths = Vec::new();
            for index in 0..model.n_items() {
                if let Some(file) = model
                    .item(index)
                    .and_then(|item| item.downcast::<gio::File>().ok())
                    && let Some(path) = file.path()
                {
                    paths.push(path);
                }
            }
            if let Some(first) = paths.first()
                && let Some(parent) = first.parent()
            {
                app.remember_folder(parent);
            }
            app.load_files(paths, false);
        });
    }

    pub fn open_folder_dialog(self: &Rc<Self>) {
        let dialog = gtk::FileDialog::new();
        dialog.set_title("Open audio folder");
        dialog.set_modal(true);
        if let Some(folder) = self.last_folder.borrow().as_ref() {
            dialog.set_initial_folder(Some(&gio::File::for_path(folder)));
        }
        let app = self.clone();
        dialog.select_folder(
            Some(&self.window),
            gio::Cancellable::NONE,
            move |result| {
                let Ok(folder) = result else {
                    return;
                };
                let Some(path) = folder.path() else {
                    return;
                };
                if app.has_dirty() {
                    let window = app.window.clone();
                    let callback_app = app.clone();
                    dialogs::confirm(
                        &window,
                        "Discard unsaved changes?",
                        "Opening a folder will replace the current file list and discard unsaved tag edits.",
                        "Discard and open",
                        true,
                        move || callback_app.load_folder_replace(&path),
                    );
                } else {
                    app.load_folder_replace(&path);
                }
            },
        );
    }

    pub fn choose_cover(self: &Rc<Self>) {
        if !self.has_selection() {
            return;
        }
        let dialog = gtk::FileDialog::new();
        dialog.set_title("Choose album art");
        dialog.set_modal(true);
        let app = self.clone();
        dialog.open(Some(&self.window), gio::Cancellable::NONE, move |result| {
            let Ok(file) = result else {
                return;
            };
            let Some(path) = file.path() else {
                return;
            };
            let bytes = match std::fs::read(&path) {
                Ok(bytes) => bytes,
                Err(error) => {
                    dialogs::show_error(&app.window, "Could not read image", &error.to_string());
                    return;
                }
            };
            match tags::make_cover(bytes) {
                Ok(cover) => app.apply_cover_to_selected(Arc::new(cover)),
                Err(error) => {
                    dialogs::show_error(&app.window, "Unsupported image", &error.to_string())
                }
            }
        });
    }

    pub fn apply_cover_to_selected(&self, cover: Arc<Cover>) {
        let selected = self.selected_indices();
        if selected.is_empty() {
            self.status("Select one or more files first");
            return;
        }
        self.push_undo_now(&selected);
        {
            let mut tracks = self.tracks.borrow_mut();
            for index in &selected {
                if let Some(track) = tracks.get_mut(*index) {
                    track.cover = Some(cover.clone());
                }
            }
        }
        self.load_fields();
        for index in &selected {
            self.update_row_label(*index);
        }
        self.update_dirty_ui();
        self.status(format!("Applied album art to {} files", selected.len()));
    }

    pub fn remove_cover_selected(&self) {
        let selected = self.selected_indices();
        if selected.is_empty() {
            return;
        }
        self.push_undo_now(&selected);
        {
            let mut tracks = self.tracks.borrow_mut();
            for index in &selected {
                if let Some(track) = tracks.get_mut(*index) {
                    track.cover = None;
                }
            }
        }
        self.load_fields();
        for index in &selected {
            self.update_row_label(*index);
        }
        self.update_dirty_ui();
        self.status("Cover art removed (not saved)");
    }

    pub fn request_save(self: &Rc<Self>) {
        let dirty: Vec<usize> = self
            .tracks
            .borrow()
            .iter()
            .enumerate()
            .filter(|(_, track)| track.is_dirty())
            .map(|(index, _)| index)
            .collect();
        if dirty.is_empty() {
            return;
        }
        for index in &dirty {
            let tracks = self.tracks.borrow();
            if let Some(track) = tracks.get(*index)
                && let Err(error) = tags::validate_numeric(&track.current)
            {
                let message = format!("{}: {error}", track.file_name());
                drop(tracks);
                dialogs::show_error(&self.window, "Cannot save yet", &message);
                self.status(message);
                return;
            }
        }
        let app = self.clone();
        let message = if dirty.len() == 1 {
            "Overwrite the tags in this file? The audio data is preserved and the file is replaced atomically.".into()
        } else {
            format!(
                "Overwrite the tags in {} files? Audio data is preserved and each file is replaced atomically.",
                dirty.len()
            )
        };
        dialogs::confirm(
            &self.window,
            "Save changes",
            &message,
            "Save",
            false,
            move || {
                app.perform_save();
            },
        );
    }

    fn perform_save(&self) {
        let dirty: Vec<usize> = self
            .tracks
            .borrow()
            .iter()
            .enumerate()
            .filter(|(_, track)| track.is_dirty())
            .map(|(index, _)| index)
            .collect();
        let mut saved_count = 0;
        let mut error_message = None;
        for index in dirty {
            let (path, saved, current, old_cover, cover) = {
                let tracks = self.tracks.borrow();
                let Some(track) = tracks.get(index) else {
                    continue;
                };
                (
                    track.path.clone(),
                    track.saved.clone(),
                    track.current.clone(),
                    track.original_cover.clone(),
                    track.cover.clone(),
                )
            };
            match tags::write_track(
                &path,
                &saved,
                &current,
                old_cover.as_deref(),
                cover.as_deref(),
            ) {
                Ok(()) => {
                    let mut tracks = self.tracks.borrow_mut();
                    if let Some(track) = tracks.get_mut(index) {
                        track.saved = current;
                        track.original_cover = cover;
                    }
                    saved_count += 1;
                }
                Err(error) => {
                    error_message = Some(format!("{}: {error}", path.display()));
                    break;
                }
            }
        }
        self.undo_stack.borrow_mut().clear();
        self.coalescing.set(false);
        self.load_fields();
        self.update_all_row_labels();
        self.update_dirty_ui();
        if let Some(error) = error_message {
            self.status(format!("Saved {saved_count} files; save failed: {error}"));
            dialogs::show_error(&self.window, "Save failed", &error);
        } else {
            self.status(format!("Saved {saved_count} files"));
        }
    }

    fn undo(&self) {
        let snapshot = self.undo_stack.borrow_mut().pop();
        let mut restored = false;
        if let Some(snapshot) = snapshot {
            let mut tracks = self.tracks.borrow_mut();
            for entry in snapshot {
                if let Some(track) = tracks.get_mut(entry.index) {
                    track.current = entry.current;
                    track.cover = entry.cover;
                }
            }
            restored = true;
        } else if self.has_dirty() {
            let mut tracks = self.tracks.borrow_mut();
            for track in tracks.iter_mut() {
                track.current = track.saved.clone();
                track.cover = track.original_cover.clone();
            }
            restored = true;
        }
        if restored {
            self.coalescing.set(false);
            self.load_fields();
            self.update_all_row_labels();
            self.update_dirty_ui();
            self.status("Undid change");
        }
    }

    pub fn first_selected_path_values(&self) -> Option<(PathBuf, TagValues)> {
        let selected = self.selected.borrow();
        let tracks = self.tracks.borrow();
        let track = selected.first().and_then(|index| tracks.get(*index))?;
        Some((track.path.clone(), track.current.clone()))
    }

    pub fn selected_artist_album(&self) -> (String, String) {
        let selected = self.selected.borrow();
        let tracks = self.tracks.borrow();
        let Some(track) = selected.first().and_then(|index| tracks.get(*index)) else {
            return (String::new(), String::new());
        };
        (track.current.artist.clone(), track.current.album.clone())
    }

    pub fn metadata_issues(&self) -> Vec<mira::checks::CheckIssue> {
        mira::checks::check_tracks(&self.tracks.borrow())
    }

    pub fn trim_whitespace_all(&self) -> usize {
        let all: Vec<usize> = (0..self.tracks.borrow().len()).collect();
        if all.is_empty() {
            return 0;
        }
        self.push_undo_now(&all);
        mira::checks::trim_whitespace(&mut self.tracks.borrow_mut());
        self.coalescing.set(false);
        self.load_fields();
        self.update_all_row_labels();
        self.update_dirty_ui();
        self.status("Trimmed whitespace in metadata fields");
        all.len()
    }

    pub fn clear_invalid_numbers_all(&self) -> usize {
        let all: Vec<usize> = (0..self.tracks.borrow().len()).collect();
        if all.is_empty() {
            return 0;
        }
        self.push_undo_now(&all);
        mira::checks::clear_invalid_numbers(&mut self.tracks.borrow_mut());
        self.coalescing.set(false);
        self.load_fields();
        self.update_all_row_labels();
        self.update_dirty_ui();
        self.status("Cleared invalid numeric fields");
        all.len()
    }

    pub fn rename_selected(&self, pattern: &str) -> Result<usize> {
        let selected = self.selected_indices();
        if selected.is_empty() {
            anyhow::bail!("select one or more files first");
        }
        let tracks = self.tracks.borrow();
        let mut plans = Vec::new();
        let mut planned_targets = HashSet::new();
        for index in &selected {
            let Some(track) = tracks.get(*index) else {
                continue;
            };
            let target = mira::patterns::target_filename(pattern, &track.current, &track.path)?;
            if !planned_targets.insert(target.clone()) {
                anyhow::bail!("multiple files would be renamed to: {}", target.display());
            }
            if target != track.path && target.exists() {
                anyhow::bail!("target already exists: {}", target.display());
            }
            plans.push((*index, track.path.clone(), target));
        }
        drop(tracks);
        let mut count = 0;
        for (index, source, target) in plans {
            if source != target {
                std::fs::rename(&source, &target)?;
            }
            let mut tracks = self.tracks.borrow_mut();
            if let Some(track) = tracks.get_mut(index) {
                track.path = target;
                count += 1;
            }
        }
        self.update_all_row_labels();
        self.update_dirty_ui();
        self.status(format!("Renamed {count} files"));
        Ok(count)
    }

    pub fn tags_from_filename_selected(&self, pattern: &str) -> Result<usize> {
        let selected = self.selected_indices();
        if selected.is_empty() {
            anyhow::bail!("select one or more files first");
        }
        let tracks = self.tracks.borrow();
        let mut updates = Vec::new();
        for index in &selected {
            let Some(track) = tracks.get(*index) else {
                continue;
            };
            if let Some(values) = mira::patterns::parse_filename(pattern, &track.path)? {
                updates.push((*index, values));
            }
        }
        drop(tracks);
        if updates.is_empty() {
            anyhow::bail!("no selected filenames matched that pattern");
        }
        self.push_undo_now(&selected);
        {
            let mut tracks = self.tracks.borrow_mut();
            for (index, values) in &updates {
                if let Some(track) = tracks.get_mut(*index) {
                    for (field, value) in values {
                        *field.get_mut(&mut track.current) = value.clone();
                    }
                }
            }
        }
        self.coalescing.set(false);
        self.load_fields();
        self.update_all_row_labels();
        self.update_dirty_ui();
        self.status(format!("Filled tags for {} files", updates.len()));
        Ok(updates.len())
    }

    pub fn open_external_paths(&self, paths: Vec<PathBuf>) {
        let replace = paths.iter().any(|path| path.is_dir());
        let mut files = Vec::new();
        let mut remembered = None;
        for path in paths {
            if path.is_dir() {
                files.extend(collect_audio_files(&path));
                remembered = Some(path);
            } else if path.is_file() {
                if remembered.is_none() {
                    remembered = path.parent().map(Path::to_path_buf);
                }
                files.push(path);
            }
        }
        if let Some(folder) = remembered {
            self.remember_folder(&folder);
        }
        self.load_files(files, replace);
        self.window.present();
    }

    pub fn set_search_focus(&self) {
        self.search.grab_focus();
    }
}

fn build_row(track: &Track) -> (gtk::ListBoxRow, gtk::Label, gtk::Label) {
    let title = gtk::Label::new(Some(&format!(
        "{}{}",
        if track.is_dirty() { "• " } else { "" },
        track.display_title()
    )));
    title.set_xalign(0.0);
    title.set_hexpand(true);
    title.set_ellipsize(gtk::pango::EllipsizeMode::End);
    let subtitle = gtk::Label::new(Some(&track.display_subtitle()));
    subtitle.set_xalign(0.0);
    subtitle.set_hexpand(true);
    subtitle.set_ellipsize(gtk::pango::EllipsizeMode::End);
    subtitle.add_css_class("dim-label");
    let content = gtk::Box::new(gtk::Orientation::Vertical, 2);
    content.set_margin_top(6);
    content.set_margin_bottom(6);
    content.set_margin_start(8);
    content.set_margin_end(8);
    content.append(&title);
    content.append(&subtitle);
    let row = gtk::ListBoxRow::new();
    row.set_child(Some(&content));
    row.set_tooltip_text(Some(&track.path.to_string_lossy()));
    (row, title, subtitle)
}

fn collect_audio_files(folder: &Path) -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = walkdir::WalkDir::new(folder)
        .follow_links(false)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|entry| entry.file_type().is_file())
        .map(|entry| entry.into_path())
        .filter(|path| tags::has_audio_extension(path))
        .collect();
    files.sort_by(|left, right| {
        left.file_name()
            .map(|name| name.to_string_lossy().to_lowercase())
            .cmp(
                &right
                    .file_name()
                    .map(|name| name.to_string_lossy().to_lowercase()),
            )
    });
    files
}

pub fn activate_application(application: &adw::Application) {
    let existing = CURRENT_APP.with(|slot| slot.borrow().clone());
    if let Some(app) = existing {
        app.window.present();
    } else {
        build_ui(application, Vec::new());
    }
}

pub fn open_paths(application: &adw::Application, paths: Vec<PathBuf>) {
    let existing = CURRENT_APP.with(|slot| slot.borrow().clone());
    if let Some(app) = existing {
        app.open_external_paths(paths);
    } else {
        build_ui(application, paths);
    }
}

pub fn build_ui(application: &adw::Application, initial_paths: Vec<PathBuf>) {
    let window = adw::ApplicationWindow::builder()
        .application(application)
        .title("Mira")
        .default_width(1220)
        .default_height(800)
        .build();
    window.set_size_request(900, 600);

    let header = adw::HeaderBar::new();
    let open_button = gtk::MenuButton::new();
    open_button.set_icon_name("folder-open-symbolic");
    open_button.set_tooltip_text(Some("Open audio files or a folder"));
    let open_popover = gtk::Popover::new();
    let open_menu = gtk::Box::new(gtk::Orientation::Vertical, 4);
    open_menu.set_margin_top(6);
    open_menu.set_margin_bottom(6);
    open_menu.set_margin_start(6);
    open_menu.set_margin_end(6);
    let open_files_button = gtk::Button::with_label("Open files…");
    let open_folder_button = gtk::Button::with_label("Open folder…");
    open_menu.append(&open_files_button);
    open_menu.append(&open_folder_button);
    for button in [&open_files_button, &open_folder_button] {
        button.add_css_class("flat");
        button.set_halign(gtk::Align::Fill);
    }
    open_popover.set_child(Some(&open_menu));
    open_button.set_popover(Some(&open_popover));

    let more_button = gtk::MenuButton::new();
    more_button.set_icon_name("open-menu-symbolic");
    more_button.set_tooltip_text(Some("Main menu"));
    let more_popover = gtk::Popover::new();
    let more_menu = gtk::Box::new(gtk::Orientation::Vertical, 4);
    more_menu.set_margin_top(6);
    more_menu.set_margin_bottom(6);
    more_menu.set_margin_start(6);
    more_menu.set_margin_end(6);
    let check_button = gtk::Button::with_label("Check metadata");
    let rename_button = gtk::Button::with_label("Rename files from tags…");
    let fill_tags_button = gtk::Button::with_label("Fill tags from filenames…");
    let online_art_button = gtk::Button::with_label("Find album art online…");
    let shortcuts_button = gtk::Button::with_label("Keyboard shortcuts");
    let about_button = gtk::Button::with_label("About Mira");
    more_menu.append(&check_button);
    more_menu.append(&rename_button);
    more_menu.append(&fill_tags_button);
    more_menu.append(&online_art_button);
    let separator = gtk::Separator::new(gtk::Orientation::Horizontal);
    more_menu.append(&separator);
    more_menu.append(&shortcuts_button);
    more_menu.append(&about_button);
    for button in [
        &check_button,
        &rename_button,
        &fill_tags_button,
        &online_art_button,
        &shortcuts_button,
        &about_button,
    ] {
        button.add_css_class("flat");
        button.set_halign(gtk::Align::Fill);
    }
    more_popover.set_child(Some(&more_menu));
    more_button.set_popover(Some(&more_popover));

    let save_button = gtk::Button::from_icon_name("document-save-symbolic");
    save_button.set_sensitive(false);
    save_button.add_css_class("suggested-action");
    save_button.set_tooltip_text(Some("Save changes"));
    let undo_button = gtk::Button::from_icon_name("edit-undo-symbolic");
    undo_button.set_sensitive(false);
    undo_button.set_tooltip_text(Some("Undo"));
    let title = adw::WindowTitle::new("Mira", "Audio tags and album art");
    header.set_title_widget(Some(&title));
    header.pack_start(&open_button);
    header.pack_end(&more_button);
    header.pack_end(&save_button);
    header.pack_end(&undo_button);

    let paned = gtk::Paned::new(gtk::Orientation::Horizontal);
    paned.set_vexpand(true);
    paned.set_wide_handle(true);
    paned.set_position(430);

    let file_pane = gtk::Box::new(gtk::Orientation::Vertical, 8);
    file_pane.set_size_request(360, -1);
    file_pane.set_margin_top(12);
    file_pane.set_margin_bottom(12);
    file_pane.set_margin_start(12);
    file_pane.set_margin_end(12);
    let file_heading = gtk::Label::new(Some("Audio files"));
    file_heading.set_xalign(0.0);
    file_heading.add_css_class("heading");
    let search = gtk::SearchEntry::new();
    search.set_placeholder_text(Some("Search title, artist, album or filename…"));
    let filter = gtk::DropDown::from_strings(&FILTER_LABELS);
    filter.set_selected(0);
    filter.set_hexpand(true);
    let sort = gtk::DropDown::from_strings(&SORT_LABELS);
    sort.set_selected(0);
    sort.set_hexpand(true);
    let filter_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let filter_label = gtk::Label::new(Some("Filter"));
    filter_label.set_xalign(0.0);
    filter_label.add_css_class("dim-label");
    filter_row.append(&filter_label);
    filter_row.append(&filter);
    let sort_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let sort_label = gtk::Label::new(Some("Sort"));
    sort_label.set_xalign(0.0);
    sort_label.add_css_class("dim-label");
    sort_row.append(&sort_label);
    sort_row.append(&sort);
    let list = gtk::ListBox::new();
    list.set_selection_mode(gtk::SelectionMode::Multiple);
    list.set_activate_on_single_click(true);
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_vexpand(true);
    scrolled.set_child(Some(&list));
    let count_label = gtk::Label::new(Some("No audio files loaded"));
    count_label.set_xalign(0.0);
    count_label.add_css_class("dim-label");
    file_pane.append(&file_heading);
    file_pane.append(&search);
    file_pane.append(&filter_row);
    file_pane.append(&sort_row);
    file_pane.append(&scrolled);
    file_pane.append(&count_label);

    let editor_scroll = gtk::ScrolledWindow::new();
    editor_scroll.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    editor_scroll.set_vexpand(true);
    let editor = gtk::Box::new(gtk::Orientation::Vertical, 12);
    editor.set_margin_top(18);
    editor.set_margin_bottom(18);
    editor.set_margin_start(18);
    editor.set_margin_end(18);
    let selection_label = gtk::Label::new(Some("No file selected"));
    selection_label.set_xalign(0.0);
    selection_label.add_css_class("title-3");
    let unsaved_label = gtk::Label::new(Some("No unsaved changes"));
    unsaved_label.set_xalign(0.0);
    unsaved_label.add_css_class("dim-label");
    editor.append(&selection_label);
    editor.append(&unsaved_label);

    let cover_picture = gtk::Picture::new();
    cover_picture.set_size_request(190, 190);
    cover_picture.set_content_fit(gtk::ContentFit::Contain);
    cover_picture.set_can_shrink(true);
    let cover_frame = gtk::Box::new(gtk::Orientation::Vertical, 0);
    cover_frame.add_css_class("card");
    cover_frame.set_halign(gtk::Align::Start);
    cover_frame.set_size_request(200, 200);
    cover_frame.append(&cover_picture);
    let cover_info = gtk::Label::new(Some("No cover art"));
    cover_info.set_xalign(0.0);
    cover_info.add_css_class("dim-label");
    let choose_cover_button = gtk::Button::from_icon_name("image-x-generic-symbolic");
    choose_cover_button.add_css_class("flat");
    choose_cover_button.set_tooltip_text(Some("Choose image…"));
    let remove_cover_button = gtk::Button::from_icon_name("user-trash-symbolic");
    remove_cover_button.add_css_class("flat");
    remove_cover_button.set_tooltip_text(Some("Remove cover"));
    let cover_search_button = gtk::Button::from_icon_name("system-search-symbolic");
    cover_search_button.add_css_class("flat");
    cover_search_button.set_tooltip_text(Some("Find album art online…"));
    choose_cover_button.set_sensitive(false);
    remove_cover_button.set_sensitive(false);
    cover_search_button.set_sensitive(false);
    let cover_buttons = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    cover_buttons.append(&choose_cover_button);
    cover_buttons.append(&remove_cover_button);
    cover_buttons.append(&cover_search_button);
    let cover_side = gtk::Box::new(gtk::Orientation::Vertical, 8);
    cover_side.set_hexpand(true);
    let art_heading = gtk::Label::new(Some("Album art"));
    art_heading.set_xalign(0.0);
    art_heading.add_css_class("heading");
    cover_side.append(&art_heading);
    cover_side.append(&cover_info);
    cover_side.append(&cover_buttons);
    let art_row = gtk::Box::new(gtk::Orientation::Horizontal, 16);
    art_row.append(&cover_frame);
    art_row.append(&cover_side);
    editor.append(&art_row);
    editor.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

    let fields_grid = gtk::Grid::new();
    fields_grid.set_column_spacing(20);
    fields_grid.set_row_spacing(10);
    fields_grid.set_column_homogeneous(true);
    fields_grid.set_vexpand(true);
    let mut fields = Vec::new();
    for (index, field) in Field::ALL.iter().enumerate() {
        let entry = gtk::Entry::new();
        entry.set_hexpand(true);
        entry.set_placeholder_text(Some("—"));
        entry.set_sensitive(false);
        let tag = gtk::Label::new(Some(field.label()));
        tag.set_xalign(0.0);
        tag.add_css_class("dim-label");
        let cell = gtk::Box::new(gtk::Orientation::Vertical, 4);
        cell.set_hexpand(true);
        cell.append(&tag);
        cell.append(&entry);
        fields_grid.attach(&cell, (index % 2) as i32, (index / 2) as i32, 1, 1);
        fields.push((*field, entry));
    }
    editor.append(&fields_grid);
    editor_scroll.set_child(Some(&editor));

    paned.set_start_child(Some(&file_pane));
    paned.set_end_child(Some(&editor_scroll));

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.append(&paned);
    let status_label = gtk::Label::new(Some("Ready"));
    status_label.set_xalign(0.0);
    status_label.set_margin_top(4);
    status_label.set_margin_bottom(6);
    status_label.set_margin_start(12);
    status_label.set_margin_end(12);
    status_label.add_css_class("dim-label");
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&content));
    toolbar.add_bottom_bar(&status_label);
    window.set_content(Some(&toolbar));

    let config = load_config();
    let last_folder = config
        .last_folder
        .map(PathBuf::from)
        .filter(|folder| folder.is_dir());
    let app = Rc::new(App {
        window: window.clone(),
        list,
        search,
        filter,
        sort,
        count_label,
        selection_label,
        unsaved_label,
        status_label,
        cover_picture,
        cover_info,
        choose_cover_button,
        remove_cover_button,
        cover_search_button,
        fields,
        save_button,
        undo_button,
        tracks: RefCell::new(Vec::new()),
        selected: RefCell::new(Vec::new()),
        visible: RefCell::new(Vec::new()),
        filter_mode: Cell::new(FilterMode::All),
        sort_mode: Cell::new(SortMode::Filename),
        row_labels: RefCell::new(HashMap::new()),
        guard: Cell::new(false),
        undo_stack: RefCell::new(Vec::new()),
        coalescing: Cell::new(false),
        last_folder: RefCell::new(last_folder.clone()),
        allow_close: Cell::new(false),
    });

    CURRENT_APP.with(|slot| {
        *slot.borrow_mut() = Some(app.clone());
    });
    connect_signals(
        &app,
        &open_popover,
        &more_popover,
        &open_files_button,
        &open_folder_button,
        &check_button,
        &rename_button,
        &fill_tags_button,
        &online_art_button,
        &shortcuts_button,
        &about_button,
    );
    wire_shortcuts(&app);
    window.present();
    app.initialize(initial_paths, last_folder);
    window.connect_close_request({
        let app = app.clone();
        move |_| {
            if app.allow_close.get() || !app.has_dirty() {
                return glib::Propagation::Proceed;
            }
            let window = app.window.clone();
            let callback_app = app.clone();
            dialogs::confirm(
                &window,
                "Unsaved changes",
                "Close Mira without saving your changes?",
                "Close without saving",
                true,
                move || {
                    callback_app.allow_close.set(true);
                    callback_app.window.close();
                },
            );
            glib::Propagation::Stop
        }
    });
}

impl App {
    fn initialize(&self, initial_paths: Vec<PathBuf>, last_folder: Option<PathBuf>) {
        if initial_paths.is_empty() {
            if let Some(folder) = last_folder {
                self.load_folder_replace(&folder);
            } else {
                self.status("Open a folder or audio files to begin");
            }
            return;
        }
        let mut files = Vec::new();
        let mut remembered = None;
        for path in initial_paths {
            if path.is_dir() {
                files.extend(collect_audio_files(&path));
                remembered = Some(path);
            } else if path.is_file() {
                if remembered.is_none() {
                    remembered = path.parent().map(Path::to_path_buf);
                }
                files.push(path);
            }
        }
        if let Some(folder) = remembered {
            self.remember_folder(&folder);
        }
        self.load_files(files, true);
    }
}

#[allow(clippy::too_many_arguments)]
fn connect_signals(
    app: &Rc<App>,
    open_popover: &gtk::Popover,
    more_popover: &gtk::Popover,
    open_files_button: &gtk::Button,
    open_folder_button: &gtk::Button,
    check_button: &gtk::Button,
    rename_button: &gtk::Button,
    fill_tags_button: &gtk::Button,
    online_art_button: &gtk::Button,
    shortcuts_button: &gtk::Button,
    about_button: &gtk::Button,
) {
    {
        let u = app.clone();
        app.list.connect_selected_rows_changed(move |_| {
            if u.guard.get() {
                return;
            }
            let selected = u.selected_from_list();
            *u.selected.borrow_mut() = selected;
            u.coalescing.set(false);
            u.load_fields();
            u.update_count_label();
            u.update_dirty_ui();
        });
    }
    {
        let u = app.clone();
        app.search.connect_search_changed(move |_| {
            u.refresh_list();
        });
    }
    {
        let u = app.clone();
        app.filter.connect_selected_notify(move |drop| {
            u.filter_mode.set(FilterMode::from_index(drop.selected()));
            u.refresh_list();
        });
    }
    {
        let u = app.clone();
        app.sort.connect_selected_notify(move |drop| {
            u.sort_mode.set(SortMode::from_index(drop.selected()));
            u.refresh_list();
        });
    }
    for (field, entry) in &app.fields {
        let field = *field;
        let u = app.clone();
        entry.connect_changed(move |entry| {
            if u.guard.get() {
                return;
            }
            let selected = u.selected_indices();
            if selected.is_empty() {
                return;
            }
            if !u.coalescing.get() {
                u.push_undo(&selected);
                u.coalescing.set(true);
                let current = u.clone();
                glib::timeout_add_local(std::time::Duration::from_millis(700), move || {
                    current.coalescing.set(false);
                    ControlFlow::Break
                });
            }
            let text = entry.text().to_string();
            {
                let mut tracks = u.tracks.borrow_mut();
                for index in &selected {
                    if let Some(track) = tracks.get_mut(*index) {
                        *field.get_mut(&mut track.current) = text.clone();
                    }
                }
            }
            for index in &selected {
                u.update_row_label(*index);
            }
            u.update_dirty_ui();
        });
    }
    {
        let u = app.clone();
        let popover = open_popover.clone();
        open_files_button.connect_clicked(move |_| {
            popover.popdown();
            u.open_files_dialog();
        });
    }
    {
        let u = app.clone();
        let popover = open_popover.clone();
        open_folder_button.connect_clicked(move |_| {
            popover.popdown();
            u.open_folder_dialog();
        });
    }
    {
        let u = app.clone();
        app.save_button.connect_clicked(move |_| {
            u.request_save();
        });
    }
    {
        let u = app.clone();
        app.undo_button.connect_clicked(move |_| {
            u.undo();
        });
    }
    {
        let u = app.clone();
        app.choose_cover_button.connect_clicked(move |_| {
            u.choose_cover();
        });
    }
    {
        let u = app.clone();
        app.remove_cover_button.connect_clicked(move |_| {
            u.remove_cover_selected();
        });
    }
    {
        let u = app.clone();
        app.cover_search_button.connect_clicked(move |_| {
            art_window::open(u.clone());
        });
    }
    {
        let u = app.clone();
        let popover = more_popover.clone();
        check_button.connect_clicked(move |_| {
            popover.popdown();
            tools::open_metadata_check(u.clone());
        });
    }
    {
        let u = app.clone();
        let popover = more_popover.clone();
        rename_button.connect_clicked(move |_| {
            popover.popdown();
            tools::open_pattern_window(u.clone());
        });
    }
    {
        let u = app.clone();
        let popover = more_popover.clone();
        fill_tags_button.connect_clicked(move |_| {
            popover.popdown();
            tools::open_pattern_window(u.clone());
        });
    }
    {
        let u = app.clone();
        let popover = more_popover.clone();
        online_art_button.connect_clicked(move |_| {
            popover.popdown();
            art_window::open(u.clone());
        });
    }
    {
        let u = app.clone();
        let popover = more_popover.clone();
        shortcuts_button.connect_clicked(move |_| {
            popover.popdown();
            tools::open_shortcuts(&u);
        });
    }
    {
        let u = app.clone();
        let popover = more_popover.clone();
        about_button.connect_clicked(move |_| {
            popover.popdown();
            tools::open_about(&u);
        });
    }
}

fn wire_shortcuts(app: &Rc<App>) {
    let controller = gtk::EventControllerKey::new();
    controller.set_propagation_phase(gtk::PropagationPhase::Capture);
    let u = app.clone();
    controller.connect_key_pressed(move |_, key, _, state| {
        let control = state.contains(gtk::gdk::ModifierType::CONTROL_MASK);
        let shift = state.contains(gtk::gdk::ModifierType::SHIFT_MASK);
        if control && key == gtk::gdk::Key::o {
            if shift {
                u.open_folder_dialog();
            } else {
                u.open_files_dialog();
            }
            return glib::Propagation::Stop;
        }
        if control && key == gtk::gdk::Key::s {
            u.request_save();
            return glib::Propagation::Stop;
        }
        if control && key == gtk::gdk::Key::f {
            u.set_search_focus();
            return glib::Propagation::Stop;
        }
        if control && key == gtk::gdk::Key::q {
            u.window.close();
            return glib::Propagation::Stop;
        }
        if control && key == gtk::gdk::Key::z {
            let editing = gtk::prelude::GtkWindowExt::focus(&u.window)
                .and_then(|widget| widget.downcast::<gtk::Entry>().ok())
                .is_some();
            if editing {
                return glib::Propagation::Proceed;
            }
            u.undo();
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    app.window.add_controller(controller);
}
