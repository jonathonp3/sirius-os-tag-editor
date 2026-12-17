use std::path::{Path, PathBuf};

use anyhow::{Result, bail};
use regex::Regex;

use crate::model::{Field, TagValues};

#[derive(Clone, Debug)]
enum Part {
    Literal(String),
    Token { field: Field, width: Option<usize> },
}

fn field_from_name(name: &str) -> Option<Field> {
    match name.to_ascii_lowercase().as_str() {
        "title" => Some(Field::Title),
        "artist" => Some(Field::Artist),
        "album" => Some(Field::Album),
        "albumartist" | "album_artist" | "album-artist" => Some(Field::AlbumArtist),
        "track" => Some(Field::Track),
        "disc" => Some(Field::Disc),
        "date" | "year" => Some(Field::Date),
        "genre" => Some(Field::Genre),
        "composer" => Some(Field::Composer),
        "comment" => Some(Field::Comment),
        _ => None,
    }
}

fn parse_pattern(pattern: &str) -> Result<Vec<Part>> {
    let mut parts = Vec::new();
    let mut rest = pattern;
    while let Some(open) = rest.find('{') {
        if open > 0 {
            parts.push(Part::Literal(rest[..open].to_string()));
        }
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find('}') else {
            bail!("unclosed token in pattern");
        };
        let token = &after_open[..close];
        let (name, width) = match token.split_once(':') {
            Some((name, width)) => {
                let width = width
                    .parse::<usize>()
                    .map_err(|_| anyhow::anyhow!("invalid width in {{{token}}}"))?;
                (name, Some(width))
            }
            None => (token, None),
        };
        let field = field_from_name(name.trim())
            .ok_or_else(|| anyhow::anyhow!("unknown pattern token: {{{token}}}"))?;
        parts.push(Part::Token { field, width });
        rest = &after_open[close + 1..];
    }
    if !rest.is_empty() {
        parts.push(Part::Literal(rest.to_string()));
    }
    if parts.is_empty() {
        bail!("pattern is empty");
    }
    Ok(parts)
}

pub fn render(pattern: &str, values: &TagValues) -> Result<String> {
    let parts = parse_pattern(pattern)?;
    let mut result = String::new();
    for part in parts {
        match part {
            Part::Literal(text) => result.push_str(&text),
            Part::Token { field, width } => {
                let value = field.get(values).trim();
                if let (Some(width), Ok(number)) = (width, value.parse::<u32>()) {
                    result.push_str(&format!("{number:0width$}"));
                    continue;
                }
                result.push_str(value);
            }
        }
    }
    Ok(result)
}

pub fn target_filename(pattern: &str, values: &TagValues, original: &Path) -> Result<PathBuf> {
    let rendered = render(pattern, values)?;
    let rendered = sanitize_component(&rendered);
    if rendered.is_empty() {
        bail!("pattern produced an empty filename");
    }
    let extension = original
        .extension()
        .map(|value| value.to_string_lossy().into_owned());
    let filename = match extension {
        Some(extension) if !extension.is_empty() => format!("{rendered}.{extension}"),
        _ => rendered,
    };
    let parent = original
        .parent()
        .ok_or_else(|| anyhow::anyhow!("file has no parent directory"))?;
    Ok(parent.join(filename))
}

pub fn sanitize_component(input: &str) -> String {
    let mut output = String::new();
    for character in input.chars() {
        match character {
            '/' | '\\' | '\0' => output.push('_'),
            character if character.is_control() => output.push('_'),
            character => output.push(character),
        }
    }
    let output = output.trim().trim_end_matches('.').to_string();
    if output.is_empty() {
        "Untitled".into()
    } else {
        output
    }
}

pub fn parse_filename(pattern: &str, path: &Path) -> Result<Option<Vec<(Field, String)>>> {
    let parts = parse_pattern(pattern)?;
    let stem = path
        .file_stem()
        .map(|value| value.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut expression = String::from("^");
    let mut tokens = Vec::new();
    for part in &parts {
        match part {
            Part::Literal(text) => expression.push_str(&regex::escape(text)),
            Part::Token { field, .. } => {
                tokens.push(*field);
                if tokens.len() == count_tokens(&parts) {
                    expression.push_str("(.*)");
                } else {
                    expression.push_str("(.*?)");
                }
            }
        }
    }
    expression.push('$');
    let regex = Regex::new(&expression)?;
    let Some(captures) = regex.captures(&stem) else {
        return Ok(None);
    };
    let mut values = Vec::new();
    for (index, field) in tokens.into_iter().enumerate() {
        if let Some(value) = captures.get(index + 1) {
            values.push((field, value.as_str().trim().to_string()));
        }
    }
    Ok(Some(values))
}

fn count_tokens(parts: &[Part]) -> usize {
    parts
        .iter()
        .filter(|part| matches!(part, Part::Token { .. }))
        .count()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_tokens_and_padding() {
        let values = TagValues {
            title: "Song".into(),
            artist: "Artist".into(),
            track: "3".into(),
            ..TagValues::default()
        };
        assert_eq!(
            render("{track:02} - {artist} - {title}", &values).unwrap(),
            "03 - Artist - Song"
        );
    }

    #[test]
    fn parses_filename_tokens() {
        let fields = parse_filename(
            "{track} - {artist} - {title}",
            Path::new("03 - Artist - Song.mp3"),
        )
        .unwrap()
        .unwrap();
        assert!(fields.contains(&(Field::Track, "03".into())));
        assert!(fields.contains(&(Field::Artist, "Artist".into())));
        assert!(fields.contains(&(Field::Title, "Song".into())));
    }
}
