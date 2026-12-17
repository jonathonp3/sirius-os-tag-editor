use std::fs;
use std::io::Cursor;
use std::path::PathBuf;

use image::{DynamicImage, ImageBuffer, ImageFormat, Rgba};
use mira::model::Cover;
use mira::tags::{read_track, write_track};

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

fn test_cover() -> Cover {
    let image: ImageBuffer<Rgba<u8>, Vec<u8>> =
        ImageBuffer::from_pixel(32, 32, Rgba([200, 30, 40, 255]));
    let mut png = Vec::new();
    DynamicImage::ImageRgba8(image)
        .write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .unwrap();
    mira::tags::make_cover(png).unwrap()
}

#[test]
fn roundtrips_required_formats() {
    for (fixture_name, expected_format) in [
        ("test.aac", "AAC"),
        ("test-aac.m4a", "M4A"),
        ("test-alac.m4a", "M4A"),
        ("test.flac", "FLAC"),
        ("test.mp3", "MP3"),
        ("test-opus.ogg", "Ogg Opus"),
        ("test-vorbis.ogg", "Ogg Vorbis"),
    ] {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join(fixture_name);
        fs::copy(fixture(fixture_name), &path).unwrap();

        let track = read_track(&path).unwrap();
        assert_eq!(track.format, expected_format, "{fixture_name}");
        if fixture_name != "test.aac" {
            assert_eq!(track.current.title, "Original Title", "{fixture_name}");
            assert_eq!(track.current.artist, "Original Artist", "{fixture_name}");
        }

        let mut next = track.current.clone();
        next.title = format!("New Title {fixture_name}");
        next.artist = "New Artist".into();
        next.album = "New Album".into();
        next.album_artist = "New Album Artist".into();
        next.track = "7".into();
        next.disc = "2".into();
        next.date = "2025".into();
        next.genre = "New Genre".into();
        next.composer = "New Composer".into();
        next.comment = "New Comment".into();
        let cover = test_cover();
        write_track(
            &path,
            &track.current,
            &next,
            track.original_cover.as_deref(),
            Some(&cover),
        )
        .unwrap();

        let reread = read_track(&path).unwrap();
        assert_eq!(reread.current.title, next.title, "{fixture_name}");
        assert_eq!(reread.current.artist, "New Artist", "{fixture_name}");
        assert_eq!(reread.current.album, "New Album", "{fixture_name}");
        assert_eq!(
            reread.current.album_artist, "New Album Artist",
            "{fixture_name}"
        );
        assert_eq!(reread.current.track, "7", "{fixture_name}");
        assert_eq!(reread.current.disc, "2", "{fixture_name}");
        assert_eq!(reread.current.date, "2025", "{fixture_name}");
        assert_eq!(reread.current.genre, "New Genre", "{fixture_name}");
        assert_eq!(reread.current.composer, "New Composer", "{fixture_name}");
        assert_eq!(reread.current.comment, "New Comment", "{fixture_name}");
        let reread_cover = reread
            .original_cover
            .as_ref()
            .expect("cover should be stored");
        assert_eq!(reread_cover.width, 32, "{fixture_name}");
        assert_eq!(reread_cover.height, 32, "{fixture_name}");

        let mut cleared = reread.current.clone();
        cleared.title.clear();
        cleared.comment.clear();
        write_track(
            &path,
            &reread.current,
            &cleared,
            reread.original_cover.as_deref(),
            reread.original_cover.as_deref(),
        )
        .unwrap();
        let after_clear = read_track(&path).unwrap();
        assert!(after_clear.current.title.is_empty(), "{fixture_name}");
        assert!(after_clear.current.comment.is_empty(), "{fixture_name}");
        assert_eq!(after_clear.current.artist, "New Artist", "{fixture_name}");
        assert!(
            after_clear.original_cover.is_some(),
            "clearing text must not remove art for {fixture_name}"
        );

        write_track(
            &path,
            &after_clear.current,
            &after_clear.current,
            after_clear.original_cover.as_deref(),
            None,
        )
        .unwrap();
        let after_remove = read_track(&path).unwrap();
        assert!(after_remove.original_cover.is_none(), "{fixture_name}");
    }
}

#[test]
fn preserves_id3v23_for_mp3() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("test.mp3");
    fs::copy(fixture("test.mp3"), &path).unwrap();
    let track = read_track(&path).unwrap();
    let mut next = track.current.clone();
    next.title = "ID3v2.3 Title".into();
    write_track(
        &path,
        &track.current,
        &next,
        track.original_cover.as_deref(),
        None,
    )
    .unwrap();
    let bytes = fs::read(&path).unwrap();
    assert_eq!(&bytes[0..3], b"ID3");
    assert_eq!(bytes[3], 3, "fixture was ID3v2.3 and must stay ID3v2.3");
}
