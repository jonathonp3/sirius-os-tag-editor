use std::fs::{self, File};
use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use anyhow::{Context, Result, bail};
use lofty::config::WriteOptions;
use lofty::file::{AudioFile, FileType, TaggedFile, TaggedFileExt};
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::probe::Probe;
use lofty::tag::items::Timestamp;
use lofty::tag::{Accessor, ItemKey, Tag};

use crate::model::{Cover, TagValues, Track};

pub const AUDIO_EXTENSIONS: &[&str] = &[
    "aac", "alac", "flac", "m4a", "m4b", "mp3", "oga", "ogg", "opus", "wav",
];

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

pub fn has_audio_extension(path: &Path) -> bool {
    path.extension()
        .map(|extension| {
            AUDIO_EXTENSIONS
                .iter()
                .any(|candidate| extension.eq_ignore_ascii_case(candidate))
        })
        .unwrap_or(false)
}

fn format_label(file_type: FileType, path: &Path) -> String {
    match file_type {
        FileType::Aac => "AAC".into(),
        FileType::Flac => "FLAC".into(),
        FileType::Mpeg => "MP3".into(),
        FileType::Mp4 => {
            if path
                .extension()
                .map(|extension| extension.eq_ignore_ascii_case("m4b"))
                .unwrap_or(false)
            {
                "M4B".into()
            } else {
                "M4A".into()
            }
        }
        FileType::Opus => "Ogg Opus".into(),
        FileType::Vorbis => "Ogg Vorbis".into(),
        FileType::Wav => "WAV".into(),
        FileType::Aiff => "AIFF".into(),
        FileType::Speex => "Ogg Speex".into(),
        FileType::Ape => "APE".into(),
        FileType::WavPack => "WavPack".into(),
        FileType::Mpc => "Musepack".into(),
        other => format!("{other:?}"),
    }
}

fn image_dimensions(data: &[u8]) -> Option<(u32, u32)> {
    let reader = image::ImageReader::new(Cursor::new(data))
        .with_guessed_format()
        .ok()?;
    reader.into_dimensions().ok()
}

fn read_tagged(path: &Path) -> Result<TaggedFile> {
    Probe::open(path)?
        .guess_file_type()?
        .read()
        .with_context(|| format!("reading tags from {}", path.display()))
}

pub fn read_track(path: &Path) -> Result<Track> {
    let tagged = read_tagged(path)?;
    let file_type = tagged.file_type();
    let format = format_label(file_type, path);
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());

    let values = match tag {
        Some(tag) => TagValues {
            title: tag
                .title()
                .map(|value| value.into_owned())
                .unwrap_or_default(),
            artist: tag
                .artist()
                .map(|value| value.into_owned())
                .unwrap_or_default(),
            album: tag
                .album()
                .map(|value| value.into_owned())
                .unwrap_or_default(),
            album_artist: tag
                .get_string(ItemKey::AlbumArtist)
                .unwrap_or_default()
                .to_string(),
            track: tag
                .track()
                .map(|value| value.to_string())
                .unwrap_or_default(),
            disc: tag
                .disk()
                .map(|value| value.to_string())
                .unwrap_or_default(),
            date: tag
                .date()
                .map(|value| value.to_string())
                .unwrap_or_default(),
            genre: tag
                .genre()
                .map(|value| value.into_owned())
                .unwrap_or_default(),
            composer: tag
                .get_string(ItemKey::Composer)
                .unwrap_or_default()
                .to_string(),
            comment: tag
                .comment()
                .map(|value| value.into_owned())
                .unwrap_or_default(),
        },
        None => TagValues::default(),
    };
    let cover = tag.and_then(read_cover);
    Ok(Track {
        path: path.to_path_buf(),
        format,
        saved: values.clone(),
        current: values,
        original_cover: cover.clone(),
        cover,
    })
}

fn read_cover(tag: &Tag) -> Option<Arc<Cover>> {
    let picture = tag
        .pictures()
        .iter()
        .find(|picture| picture.pic_type() == PictureType::CoverFront)
        .or_else(|| tag.pictures().first())?;
    let data = picture.data().to_vec();
    let (width, height) = image_dimensions(&data).unwrap_or((0, 0));
    let mime = picture
        .mime_type()
        .map(|mime| mime.as_str().to_string())
        .unwrap_or_else(|| "application/octet-stream".into());
    Some(Arc::new(Cover {
        data,
        width,
        height,
        mime,
        picture_type: picture.pic_type(),
    }))
}

pub fn image_mime(data: &[u8]) -> String {
    match image::guess_format(data) {
        Ok(image::ImageFormat::Jpeg) => "image/jpeg",
        Ok(image::ImageFormat::Png) => "image/png",
        Ok(image::ImageFormat::Gif) => "image/gif",
        Ok(image::ImageFormat::Bmp) => "image/bmp",
        Ok(image::ImageFormat::Tiff) => "image/tiff",
        Ok(image::ImageFormat::WebP) => "image/webp",
        _ => "application/octet-stream",
    }
    .to_string()
}

pub fn make_cover(data: Vec<u8>) -> Result<Cover> {
    let (width, height) = image_dimensions(&data)
        .ok_or_else(|| anyhow::anyhow!("unsupported or invalid image data"))?;
    let mime = image_mime(&data);
    Ok(Cover {
        data,
        width,
        height,
        mime,
        picture_type: PictureType::CoverFront,
    })
}

fn id3v23(path: &Path) -> bool {
    let mut header = [0_u8; 10];
    let Ok(mut file) = File::open(path) else {
        return false;
    };
    if file.read_exact(&mut header).is_err() {
        return false;
    }
    &header[0..3] == b"ID3" && header[3] == 3
}

fn temp_path(path: &Path) -> Result<PathBuf> {
    let parent = path
        .parent()
        .ok_or_else(|| anyhow::anyhow!("file has no parent directory"))?;
    let stem = path
        .file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_else(|| "track".into());
    let extension = path
        .extension()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default();
    let counter = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
    let name = if extension.is_empty() {
        format!(".{stem}.mira-{}-{counter}", std::process::id())
    } else {
        format!(".{stem}.mira-{}-{counter}.{extension}", std::process::id())
    };
    Ok(parent.join(name))
}

pub fn write_track(
    path: &Path,
    saved: &TagValues,
    current: &TagValues,
    saved_cover: Option<&Cover>,
    current_cover: Option<&Cover>,
) -> Result<()> {
    let temp = temp_path(path)?;
    fs::copy(path, &temp).with_context(|| format!("copying {} for save", path.display()))?;

    let result = (|| -> Result<()> {
        let mut tagged = read_tagged(&temp)?;
        let tag_type = tagged.primary_tag_type();
        if tagged.primary_tag_mut().is_none() {
            tagged.insert_tag(Tag::new(tag_type));
        }
        let tag = tagged
            .primary_tag_mut()
            .ok_or_else(|| anyhow::anyhow!("could not create a tag for this file"))?;

        if current.title != saved.title {
            if current.title.is_empty() {
                tag.remove_title();
            } else {
                tag.set_title(current.title.clone());
            }
        }
        if current.artist != saved.artist {
            if current.artist.is_empty() {
                tag.remove_artist();
            } else {
                tag.set_artist(current.artist.clone());
            }
        }
        if current.album != saved.album {
            if current.album.is_empty() {
                tag.remove_album();
            } else {
                tag.set_album(current.album.clone());
            }
        }
        if current.genre != saved.genre {
            if current.genre.is_empty() {
                tag.remove_genre();
            } else {
                tag.set_genre(current.genre.clone());
            }
        }
        if current.comment != saved.comment {
            if current.comment.is_empty() {
                tag.remove_comment();
            } else {
                tag.set_comment(current.comment.clone());
            }
        }
        if current.album_artist != saved.album_artist {
            if current.album_artist.is_empty() {
                tag.remove_key(ItemKey::AlbumArtist);
            } else {
                tag.insert_text(ItemKey::AlbumArtist, current.album_artist.clone());
            }
        }
        if current.composer != saved.composer {
            if current.composer.is_empty() {
                tag.remove_key(ItemKey::Composer);
            } else {
                tag.insert_text(ItemKey::Composer, current.composer.clone());
            }
        }
        if current.track != saved.track {
            if current.track.trim().is_empty() {
                tag.remove_track();
            } else {
                let value = current
                    .track
                    .trim()
                    .parse::<u32>()
                    .with_context(|| format!("invalid track number: {}", current.track))?;
                tag.set_track(value);
            }
        }
        if current.disc != saved.disc {
            if current.disc.trim().is_empty() {
                tag.remove_disk();
            } else {
                let value = current
                    .disc
                    .trim()
                    .parse::<u32>()
                    .with_context(|| format!("invalid disc number: {}", current.disc))?;
                tag.set_disk(value);
            }
        }
        if current.date != saved.date {
            if current.date.trim().is_empty() {
                tag.remove_date();
            } else {
                let value = current
                    .date
                    .trim()
                    .parse::<Timestamp>()
                    .with_context(|| format!("invalid date/year: {}", current.date))?;
                tag.set_date(value);
            }
        }

        let covers_differ = match (saved_cover, current_cover) {
            (None, None) => false,
            (Some(left), Some(right)) => left.data != right.data,
            _ => true,
        };
        if covers_differ {
            if let Some(cover) = saved_cover {
                tag.remove_picture_type(cover.picture_type);
            }
            if let Some(cover) = current_cover {
                tag.remove_picture_type(PictureType::CoverFront);
                let picture = Picture::unchecked(cover.data.clone())
                    .pic_type(PictureType::CoverFront)
                    .mime_type(MimeType::from_str(&cover.mime))
                    .build();
                tag.push_picture(picture);
            }
        }

        let mut options = WriteOptions::new();
        if id3v23(path) {
            options = options.use_id3v23(true);
        }
        tagged.save_to_path(&temp, options)?;
        Ok(())
    })();

    match result {
        Ok(()) => {
            if let Err(error) = fs::rename(&temp, path) {
                let _ = fs::remove_file(&temp);
                return Err(error).with_context(|| format!("replacing {}", path.display()));
            }
            Ok(())
        }
        Err(error) => {
            let _ = fs::remove_file(&temp);
            Err(error)
        }
    }
}

pub fn validate_numeric(current: &TagValues) -> Result<()> {
    for (field, value) in [
        ("track", current.track.as_str()),
        ("disc", current.disc.as_str()),
        ("date", current.date.as_str()),
    ] {
        let value = value.trim();
        if value.is_empty() {
            continue;
        }
        if field == "date" {
            value
                .parse::<Timestamp>()
                .map_err(|_| anyhow::anyhow!("Invalid date/year: {value}"))?;
        } else if value.parse::<u32>().is_err() {
            bail!("Invalid {field} number: {value}");
        }
    }
    Ok(())
}
