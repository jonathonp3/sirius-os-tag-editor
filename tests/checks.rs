use std::path::PathBuf;
use std::sync::Arc;

use lofty::picture::PictureType;
use mira::checks::{check_tracks, clear_invalid_numbers, trim_whitespace};
use mira::model::{Cover, TagValues, Track};

fn track(title: &str, artist: &str, album: &str, album_artist: &str, number: &str) -> Track {
    let values = TagValues {
        title: title.into(),
        artist: artist.into(),
        album: album.into(),
        album_artist: album_artist.into(),
        track: number.into(),
        ..TagValues::default()
    };
    let cover = Arc::new(Cover {
        data: vec![1, 2, 3],
        width: 1,
        height: 1,
        mime: "image/png".into(),
        picture_type: PictureType::CoverFront,
    });
    Track {
        path: PathBuf::from(format!("{artist}-{title}.mp3")),
        format: "MP3".into(),
        saved: values.clone(),
        current: values,
        original_cover: Some(cover.clone()),
        cover: Some(cover),
    }
}

#[test]
fn flags_missing_fields_and_invalid_numbers() {
    let mut missing = track("", "", "", "", "not-a-number");
    missing.cover = None;
    let issues = check_tracks(&[missing]);
    assert!(
        issues
            .iter()
            .any(|issue| issue.category == "Missing fields" && issue.message.contains("title"))
    );
    assert!(
        issues
            .iter()
            .any(|issue| issue.category == "Invalid numbers"
                && issue.message.contains("track number"))
    );
    assert!(
        issues
            .iter()
            .any(|issue| issue.category == "Missing album art")
    );
}

#[test]
fn flags_inconsistent_names_and_missing_album_artist() {
    let first = track("One", "The Band", "Record", "", "1");
    let second = track("Two", "the  band", "record ", "", "2");
    let issues = check_tracks(&[first, second]);
    assert!(issues
        .iter()
        .any(|issue| issue.category == "Inconsistent names" && issue.message.contains("artist")));
    assert!(
        issues
            .iter()
            .any(|issue| issue.category == "Inconsistent names" && issue.message.contains("album"))
    );
    let third = track("One", "Artist A", "Shared Album", "", "1");
    let fourth = track("Two", "Artist B", "Shared Album", "", "2");
    let issues = check_tracks(&[third, fourth]);
    assert!(
        issues
            .iter()
            .any(|issue| issue.category == "Inconsistent names"
                && issue.message.contains("multiple artists"))
    );
}

#[test]
fn cleaning_trims_whitespace_and_clears_invalid_numbers() {
    let mut item = track(" Title ", " Artist ", " Album ", " Album Artist ", "nope");
    item.current.disc = "0".into();
    item.current.date = "not a date".into();
    let mut items = [item];
    trim_whitespace(&mut items);
    assert_eq!(items[0].current.title, "Title");
    assert_eq!(items[0].current.artist, "Artist");
    assert_eq!(items[0].current.album, "Album");
    assert_eq!(items[0].current.album_artist, "Album Artist");
    clear_invalid_numbers(&mut items);
    assert!(items[0].current.track.is_empty());
    assert!(items[0].current.disc.is_empty());
    assert!(items[0].current.date.is_empty());
}
