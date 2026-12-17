use std::path::PathBuf;
use std::sync::Arc;

use lofty::picture::PictureType;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TagValues {
    pub title: String,
    pub artist: String,
    pub album: String,
    pub album_artist: String,
    pub track: String,
    pub disc: String,
    pub date: String,
    pub genre: String,
    pub composer: String,
    pub comment: String,
}

impl TagValues {
    pub fn trim_whitespace(&mut self) {
        for field in Field::ALL {
            let value = field.get_mut(self);
            *value = value.trim().to_string();
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Title,
    Artist,
    Album,
    AlbumArtist,
    Track,
    Disc,
    Date,
    Genre,
    Composer,
    Comment,
}

impl Field {
    pub const ALL: [Self; 10] = [
        Self::Title,
        Self::Artist,
        Self::Album,
        Self::AlbumArtist,
        Self::Track,
        Self::Disc,
        Self::Date,
        Self::Genre,
        Self::Composer,
        Self::Comment,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::Artist => "Artist",
            Self::Album => "Album",
            Self::AlbumArtist => "Album artist",
            Self::Track => "Track number",
            Self::Disc => "Disc number",
            Self::Date => "Year / date",
            Self::Genre => "Genre",
            Self::Composer => "Composer",
            Self::Comment => "Comment",
        }
    }

    pub fn get(self, values: &TagValues) -> &str {
        match self {
            Self::Title => &values.title,
            Self::Artist => &values.artist,
            Self::Album => &values.album,
            Self::AlbumArtist => &values.album_artist,
            Self::Track => &values.track,
            Self::Disc => &values.disc,
            Self::Date => &values.date,
            Self::Genre => &values.genre,
            Self::Composer => &values.composer,
            Self::Comment => &values.comment,
        }
    }

    pub fn get_mut(self, values: &mut TagValues) -> &mut String {
        match self {
            Self::Title => &mut values.title,
            Self::Artist => &mut values.artist,
            Self::Album => &mut values.album,
            Self::AlbumArtist => &mut values.album_artist,
            Self::Track => &mut values.track,
            Self::Disc => &mut values.disc,
            Self::Date => &mut values.date,
            Self::Genre => &mut values.genre,
            Self::Composer => &mut values.composer,
            Self::Comment => &mut values.comment,
        }
    }

    pub fn is_numeric(self) -> bool {
        matches!(self, Self::Track | Self::Disc | Self::Date)
    }
}

#[derive(Clone, Debug)]
pub struct Cover {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    pub mime: String,
    pub picture_type: PictureType,
}

#[derive(Clone, Debug)]
pub struct Track {
    pub path: PathBuf,
    pub format: String,
    pub saved: TagValues,
    pub current: TagValues,
    pub original_cover: Option<Arc<Cover>>,
    pub cover: Option<Arc<Cover>>,
}

impl Track {
    pub fn is_dirty(&self) -> bool {
        self.current != self.saved || !cover_equal(&self.cover, &self.original_cover)
    }

    pub fn file_name(&self) -> String {
        self.path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }

    pub fn display_title(&self) -> String {
        if self.current.title.trim().is_empty() {
            self.file_name()
        } else {
            self.current.title.clone()
        }
    }

    pub fn display_subtitle(&self) -> String {
        let artist = if self.current.artist.trim().is_empty() {
            "Unknown artist"
        } else {
            self.current.artist.as_str()
        };
        let album = if self.current.album.trim().is_empty() {
            "No album"
        } else {
            self.current.album.as_str()
        };
        format!("{artist} · {album} · {}", self.format)
    }
}

pub fn cover_equal(left: &Option<Arc<Cover>>, right: &Option<Arc<Cover>>) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(left), Some(right)) => left.data == right.data,
        _ => false,
    }
}
