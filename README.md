# Sirius OS Tag Editor — Mira

**Mira** is the dedicated audio tag and album art editor for Sirius OS. It is
part of the same astronomical app family as Rigel, Bellatrix and Pictor.

Mira is a binary star system in Cetus. The name means "wonderful" in Latin and
keeps the tag editor out of Orion, where Rigel and Bellatrix live.

**Download:** [Mira 0.1.3 AppImage](https://github.com/jonathonp3/sirius-os-tag-editor/releases/download/latest/Mira-0.1.3.AppImage) · [Latest release](https://github.com/jonathonp3/sirius-os-tag-editor/releases/tag/latest)

## Screenshot

![Mira main window](screenshots/mira.png)

## Purpose

Mira is where you inspect and fix metadata without using a general-purpose
audio tagger. It is designed for careful, batch-friendly editing:

- Edit title, artist, album, album artist, track/disc number, year/date,
  genre, composer and comment
- Batch-edit shared values across a selection while keeping track-specific
  fields intact
- View, add, replace and remove album art, with image dimensions shown
- Find album art online and apply a chosen preview to one or more files
- Rename files from tag patterns and fill tags from filename patterns
- Check for missing fields, invalid numbers and inconsistent album/artist names
- Save safely with unsaved-change indicators, undo history and a confirmation
  before overwriting files
- Automatic Sweet and Space-dark libadwaita color overlays matched to GNOME’s
  GTK theme and light/dark mode

Playback remains the job of Rigel, Bellatrix and Pictor. Mira is focused on
tag and artwork editing.

## Theme integration

Mira follows GNOME's GTK theme and light/dark color scheme and includes bundled
libadwaita overlays for the Sweet family and Space-dark. Selecting one of
those themes with the Quick Theme Switcher extension—or changing `gtk-theme`
or `color-scheme` another way—updates the open window without a restart.
There is no per-app switch to enable.

Themes without a bundled overlay use their own libadwaita CSS when present,
otherwise libadwaita's default colors. Per-user overrides live at
`~/.local/share/themes/<gtk-theme>/libadwaita/{light,dark}.css`.

See [App theme integration](https://github.com/jonathonp3/sirius-os-themes/blob/main/docs/app-theme-integration.md)
for the switch flow, bundled variants, and resolution order.

## Formats

Mira uses `lofty` for tag and artwork handling. Verified formats:

- AAC (raw ADTS)
- M4A (AAC and ALAC)
- MP3
- FLAC
- Ogg Vorbis
- ALAC in M4A
- Ogg Opus (extra)
- WAV (extra)

Mira detects the container from file contents rather than trusting the
extension. Existing tags that are not being edited are preserved. ID3v2.3 MP3
files remain ID3v2.3 when saved; new ID3 tags default to the library's current
version. Saves copy the file to a same-directory temporary file, write the
updated tags with Lofty, and atomically replace the original. If writing fails,
the temporary file is removed and the original is left untouched.

## File list

- Open individual audio files or open a folder
- The last used folder is remembered in
  `$XDG_CONFIG_HOME/sirius-os/mira.json`
- Ctrl+click toggles selection; Shift+click selects a range
- Shift+Up and Shift+Down extend the selection from the keyboard
- Search across filename, format, title, artist, album, album artist, track,
  disc, date, genre, composer and comment
- Filter by common missing fields, missing album art, or format
- Sort by file name, title, artist, album or format

## Album art

- Shows the selected cover and its dimensions, for example `600 × 600 px`
- Choose an image file to add or replace the cover
- Remove the cover
- Search the public iTunes Search API by artist and/or album
- Results are downloaded as high-resolution previews with their actual
  decoded dimensions
- Apply a result to all currently selected files

The online search requires a network connection and uses no API key.

## Metadata tools

**Check metadata** reports:

- Missing title, artist, album or track number
- Missing album art
- Invalid track number, disc number or date/year
- Case/whitespace-inconsistent artist, album or album artist names
- Albums with multiple artists but no consistent album artist

The check window can trim whitespace from tag fields and clear invalid numeric
fields. Both actions are undoable before saving.

**Rename and tag from filenames** accepts patterns using:

```text
{title} {artist} {album} {albumartist} {track} {disc}
{date} {genre} {composer} {comment}
```

Use `{track:02}` for zero-padding. Rename patterns build the base filename and
keep the original extension. Renames refuse to overwrite existing files or to
rename multiple files to the same target. Filename-to-tag patterns parse the
filename without its extension and leave fields not named by the pattern
unchanged.

## Saving and undo

- Unsaved files are marked in the list and counted above the editor
- Undo restores prior unsaved tag and artwork states; the history supports
  multiple steps while changes remain unsaved
- Saving asks for confirmation before overwriting the selected dirty files
- Numeric fields are validated before writing
- After a successful save, the undo history is cleared
- Closing the window or replacing the list with an unsaved folder asks before
  discarding changes

## Keyboard shortcuts

| Shortcut | Action |
| --- | --- |
| Ctrl+O | Open audio files |
| Ctrl+Shift+O | Open an audio folder |
| Ctrl+S | Save changes |
| Ctrl+Z | Undo outside a text entry |
| Ctrl+F | Focus the file search |
| Ctrl+Q | Close Mira |
| Tab / Shift+Tab | Move between tag fields |
| Shift+Up / Shift+Down | Extend file selection |

Inside a text entry, Ctrl+Z uses the entry's own undo.

## Install

### COPR RPM (Wolf-OS)

Mira is also available as the `sirius-os-tag-editor` package from COPR:

```bash
sudo curl -Lo /etc/yum.repos.d/_copr_jonathonp3-sirius-os.repo \
  "https://copr.fedorainfracloud.org/coprs/jonathonp3/sirius-os/repo/fedora-$(rpm -E %fedora)/jonathonp3-sirius-os-fedora-$(rpm -E %fedora).repo"
sudo rpm-ostree install sirius-os-tag-editor
sudo systemctl reboot
```

Release tags are `v<version>`; pushing a tag builds an SRPM with vendored
Cargo dependencies, submits it to COPR, and attaches it to a draft GitHub
release.

### AppImage

Mira is published through GitHub Actions as:

```text
Mira-0.1.3.AppImage
Mira-0.1.3.AppImage.zsync
Mira-0.1.3.AppImage.sha256
```

Download from the [latest release](https://github.com/jonathonp3/sirius-os-tag-editor/releases/tag/latest).

Download the AppImage, verify its checksum, make it executable and run it:

```bash
sha256sum -c Mira-0.1.3.AppImage.sha256
chmod +x Mira-0.1.3.AppImage
./Mira-0.1.3.AppImage
```

The AppImage uses the host GTK4 and libadwaita libraries. Online artwork search
needs network access.

The AppImage is built in GitHub Actions inside a Fedora 45 container using
Fedora's GTK4 and libadwaita development packages. The installed AppImage uses
the host Fedora libraries.

## Build

Fedora build dependencies:

```bash
sudo dnf install gtk4-devel libadwaita-devel pkgconf-pkg-config rust cargo
```

Build and run:

```bash
cargo build --release
./target/release/mira
```

Mira accepts files and folders from the command line and through the desktop
file-open interface.

## Tests

```bash
cargo test
```

The regular suite covers tag round-trips for every target format, album art
replacement and removal, ID3v2.3 preservation, filename patterns, metadata
checking and field clearing. The live artwork search test is ignored by default
because it uses the network:

```bash
cargo test --test artwork_live -- --ignored
```

## Project status

Version **0.1.3** adds automatic Sweet and Space-dark window overlays. Version
**0.1.2** builds the AppImage in a Fedora 45 container. Version
**0.1.1** adds the GNOME-native header actions, dialogs, About window,
album-art controls and status bar. Version **0.1.0** was the first packaged
release and implemented the requested v1 feature set. GitHub Actions builds
and publishes the current AppImage.

App ID: `org.siriusos.Mira`  
Desktop name: **Mira**  
Generic name: **Audio Tag Editor**
License: MIT
