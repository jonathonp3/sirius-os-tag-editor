use std::collections::HashMap;

use lofty::tag::items::Timestamp;

use crate::model::{Field, Track};

#[derive(Clone, Debug)]
pub struct CheckIssue {
    pub category: &'static str,
    pub message: String,
}

pub fn check_tracks(tracks: &[Track]) -> Vec<CheckIssue> {
    let mut issues = Vec::new();

    for track in tracks {
        let mut missing = Vec::new();
        for field in [Field::Title, Field::Artist, Field::Album, Field::Track] {
            if field.get(&track.current).trim().is_empty() {
                missing.push(field.label().to_lowercase());
            }
        }
        if !missing.is_empty() {
            issues.push(CheckIssue {
                category: "Missing fields",
                message: format!("{}: missing {}", track.file_name(), missing.join(", ")),
            });
        }
        if track.cover.is_none() {
            issues.push(CheckIssue {
                category: "Missing album art",
                message: track.file_name(),
            });
        }

        for (field, value) in [
            ("track number", track.current.track.as_str()),
            ("disc number", track.current.disc.as_str()),
            ("date/year", track.current.date.as_str()),
        ] {
            let value = value.trim();
            if value.is_empty() {
                continue;
            }
            let valid = if field == "date/year" {
                value.parse::<Timestamp>().is_ok()
            } else {
                value
                    .parse::<u32>()
                    .map(|number| number > 0)
                    .unwrap_or(false)
            };
            if !valid {
                issues.push(CheckIssue {
                    category: "Invalid numbers",
                    message: format!("{}: invalid {field} “{value}”", track.file_name()),
                });
            }
        }
    }

    check_name_consistency(tracks, Field::Artist, "artist", &mut issues);
    check_name_consistency(tracks, Field::Album, "album", &mut issues);
    check_name_consistency(tracks, Field::AlbumArtist, "album artist", &mut issues);

    let mut by_album: HashMap<String, Vec<&Track>> = HashMap::new();
    for track in tracks {
        let album = normalize(&track.current.album);
        if !album.is_empty() {
            by_album.entry(album).or_default().push(track);
        }
    }
    for (album, group) in by_album {
        let artists: Vec<String> = group
            .iter()
            .map(|track| normalize(&track.current.artist))
            .filter(|artist| !artist.is_empty())
            .collect();
        let artists: std::collections::HashSet<&String> = artists.iter().collect();
        if artists.len() > 1 {
            let album_artists: std::collections::HashSet<String> = group
                .iter()
                .map(|track| normalize(&track.current.album_artist))
                .filter(|artist| !artist.is_empty())
                .collect();
            if album_artists.len() != 1 {
                issues.push(CheckIssue {
                    category: "Inconsistent names",
                    message: format!(
                        "Album “{album}” has multiple artists; set a consistent album artist"
                    ),
                });
            }
        }
    }

    issues.sort_by(|left, right| {
        left.category
            .cmp(right.category)
            .then(left.message.cmp(&right.message))
    });
    issues.dedup_by(|left, right| left.category == right.category && left.message == right.message);
    issues
}

fn check_name_consistency(
    tracks: &[Track],
    field: Field,
    label: &str,
    issues: &mut Vec<CheckIssue>,
) {
    let mut groups: HashMap<String, Vec<String>> = HashMap::new();
    for track in tracks {
        let raw = field.get(&track.current).trim().to_string();
        if raw.is_empty() {
            continue;
        }
        groups.entry(normalize(&raw)).or_default().push(raw);
    }
    for (_, values) in groups {
        let mut unique: Vec<String> = values;
        unique.sort();
        unique.dedup();
        if unique.len() > 1 {
            issues.push(CheckIssue {
                category: "Inconsistent names",
                message: format!(
                    "Inconsistent {label} spelling: {}",
                    unique
                        .iter()
                        .map(|value| format!("“{value}”"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            });
        }
    }
}

fn normalize(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn trim_whitespace(tracks: &mut [Track]) {
    for track in tracks {
        track.current.trim_whitespace();
    }
}

pub fn clear_invalid_numbers(tracks: &mut [Track]) {
    for track in tracks {
        let track_number = track.current.track.trim().to_string();
        if !track_number.is_empty()
            && !track_number
                .parse::<u32>()
                .map(|value| value > 0)
                .unwrap_or(false)
        {
            track.current.track.clear();
        }
        let disc = track.current.disc.trim().to_string();
        if !disc.is_empty() && !disc.parse::<u32>().map(|value| value > 0).unwrap_or(false) {
            track.current.disc.clear();
        }
        let date = track.current.date.trim().to_string();
        if !date.is_empty() && date.parse::<Timestamp>().is_err() {
            track.current.date.clear();
        }
    }
}
