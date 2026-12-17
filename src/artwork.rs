use std::io::Read;
use std::sync::Arc;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::Deserialize;

use crate::model::Cover;
use crate::tags::make_cover;

#[derive(Clone, Debug)]
pub struct ArtResult {
    pub artist: String,
    pub album: String,
    pub cover: Arc<Cover>,
}

#[derive(Debug, Deserialize)]
struct SearchResponse {
    #[serde(default)]
    results: Vec<ItunesResult>,
}

#[derive(Debug, Deserialize)]
struct ItunesResult {
    #[serde(default, rename = "artistName")]
    artist: String,
    #[serde(default, rename = "collectionName")]
    album: String,
    #[serde(default, rename = "artworkUrl100")]
    artwork: String,
}

fn fetch(url: &str) -> Result<Vec<u8>> {
    let response = ureq::get(url)
        .set("User-Agent", "Mira/0.1 (Sirius OS Tag Editor)")
        .timeout(Duration::from_secs(20))
        .call()
        .with_context(|| format!("requesting {url}"))?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .read_to_end(&mut bytes)
        .context("reading image response")?;
    Ok(bytes)
}

fn fetch_text(url: &str) -> Result<String> {
    ureq::get(url)
        .set("User-Agent", "Mira/0.1 (Sirius OS Tag Editor)")
        .timeout(Duration::from_secs(20))
        .call()
        .with_context(|| format!("requesting {url}"))?
        .into_string()
        .context("reading search response")
}

pub fn search_album_art(artist: &str, album: &str) -> Result<Vec<ArtResult>> {
    let artist = artist.trim();
    let album = album.trim();
    if artist.is_empty() && album.is_empty() {
        bail!("enter an artist or album");
    }
    let query = format!("{artist} {album}");
    let term = urlencoding::encode(query.trim()).to_string();
    let url = format!(
        "https://itunes.apple.com/search?term={term}&media=music&entity=album&limit=12&country=US"
    );
    let response: SearchResponse =
        serde_json::from_str(&fetch_text(&url)?).context("parsing artwork search results")?;

    let mut results = Vec::new();
    let mut seen = std::collections::HashSet::new();
    for item in response.results {
        if item.artwork.is_empty() {
            continue;
        }
        let key = format!(
            "{}\u{1f}{}",
            item.artist.to_lowercase(),
            item.album.to_lowercase()
        );
        if !seen.insert(key) {
            continue;
        }
        let high = item
            .artwork
            .replace("100x100bb", "600x600bb")
            .replace("100x100", "600x600");
        let bytes = match fetch(&high) {
            Ok(bytes) if !bytes.is_empty() => bytes,
            _ => match fetch(&item.artwork) {
                Ok(bytes) if !bytes.is_empty() => bytes,
                _ => continue,
            },
        };
        let cover = match make_cover(bytes) {
            Ok(cover) => Arc::new(cover),
            Err(_) => continue,
        };
        results.push(ArtResult {
            artist: item.artist,
            album: item.album,
            cover,
        });
        if results.len() >= 8 {
            break;
        }
    }
    if results.is_empty() {
        bail!("no artwork found for that artist/album");
    }
    Ok(results)
}
