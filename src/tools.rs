use std::collections::BTreeMap;
use std::rc::Rc;

use gtk::prelude::*;
use gtk4 as gtk;

use crate::app::App;
use crate::dialogs;
use mira::checks::CheckIssue;
use mira::patterns;

pub fn open_metadata_check(app: Rc<App>) {
    let window = gtk::Window::builder()
        .title("Metadata check")
        .transient_for(&app.window)
        .modal(true)
        .default_width(700)
        .default_height(560)
        .build();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(18);
    content.set_margin_bottom(18);
    content.set_margin_start(18);
    content.set_margin_end(18);
    let report = gtk::Label::new(None);
    report.set_xalign(0.0);
    report.set_wrap(true);
    report.set_selectable(true);
    report.set_hexpand(false);
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_vexpand(true);
    scrolled.set_child(Some(&report));
    content.append(&scrolled);

    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    let trim = gtk::Button::with_label("Trim whitespace");
    let clear = gtk::Button::with_label("Clear invalid numbers");
    let close = gtk::Button::with_label("Close");
    buttons.append(&trim);
    buttons.append(&clear);
    buttons.append(&close);
    content.append(&buttons);
    window.set_child(Some(&content));

    let refresh_report = {
        let report = report.clone();
        let app = app.clone();
        move || {
            let issues = app.metadata_issues();
            report.set_text(&format_issues(&issues));
        }
    };
    refresh_report();
    {
        let app = app.clone();
        let refresh_report = refresh_report.clone();
        trim.connect_clicked(move |_| {
            let count = app.trim_whitespace_all();
            app.set_status(format!("Trimmed whitespace in {count} files"));
            refresh_report();
        });
    }
    {
        let app = app.clone();
        let refresh_report = refresh_report.clone();
        clear.connect_clicked(move |_| {
            let count = app.clear_invalid_numbers_all();
            app.set_status(format!("Cleared invalid numeric fields in {count} files"));
            refresh_report();
        });
    }
    {
        let close_window = window.clone();
        close.connect_clicked(move |_| close_window.close());
    }
    window.present();
}

fn format_issues(issues: &[CheckIssue]) -> String {
    if issues.is_empty() {
        return "No metadata issues found.".into();
    }
    let mut grouped: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for issue in issues {
        grouped
            .entry(issue.category)
            .or_default()
            .push(&issue.message);
    }
    let mut lines = Vec::new();
    for (category, messages) in grouped {
        lines.push(format!("{category} ({})", messages.len()));
        for message in messages {
            lines.push(format!("  • {message}"));
        }
        lines.push(String::new());
    }
    lines.join("\n").trim_end().to_string()
}

pub fn open_pattern_window(app: Rc<App>) {
    let window = gtk::Window::builder()
        .title("Rename and tag from filenames")
        .transient_for(&app.window)
        .modal(true)
        .default_width(700)
        .default_height(600)
        .build();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(18);
    content.set_margin_bottom(18);
    content.set_margin_start(18);
    content.set_margin_end(18);
    let tokens = gtk::Label::new(Some(
        "Tokens: {title} {artist} {album} {albumartist} {track} {disc} {date} {genre} {composer} {comment}. Use {track:02} for zero-padding. Extensions are preserved.",
    ));
    tokens.set_wrap(true);
    tokens.set_xalign(0.0);
    tokens.add_css_class("dim-label");
    content.append(&tokens);

    let rename_heading = gtk::Label::new(Some("Rename files from tags"));
    rename_heading.set_xalign(0.0);
    rename_heading.add_css_class("heading");
    content.append(&rename_heading);
    let rename_note = gtk::Label::new(Some(
        "Build filenames from the current tags. The original extension is kept.",
    ));
    rename_note.set_wrap(true);
    rename_note.set_xalign(0.0);
    rename_note.add_css_class("dim-label");
    content.append(&rename_note);
    let rename_entry = gtk::Entry::new();
    rename_entry.set_text("{track:02} - {artist} - {title}");
    let rename_preview = gtk::Label::new(None);
    rename_preview.set_xalign(0.0);
    rename_preview.set_wrap(true);
    rename_preview.add_css_class("dim-label");
    let rename_button = gtk::Button::with_label("Rename selected…");
    rename_button.set_halign(gtk::Align::Start);
    content.append(&rename_entry);
    content.append(&rename_preview);
    content.append(&rename_button);

    content.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let fill_heading = gtk::Label::new(Some("Fill tags from filenames"));
    fill_heading.set_xalign(0.0);
    fill_heading.add_css_class("heading");
    content.append(&fill_heading);
    let fill_note = gtk::Label::new(Some(
        "Parse the filename without its extension using this pattern. Currently selected files keep fields not named by the pattern.",
    ));
    fill_note.set_wrap(true);
    fill_note.set_xalign(0.0);
    fill_note.add_css_class("dim-label");
    content.append(&fill_note);
    let fill_entry = gtk::Entry::new();
    fill_entry.set_text("{track} - {artist} - {title}");
    let fill_preview = gtk::Label::new(None);
    fill_preview.set_xalign(0.0);
    fill_preview.set_wrap(true);
    fill_preview.add_css_class("dim-label");
    let fill_button = gtk::Button::with_label("Fill tags for selected");
    fill_button.set_halign(gtk::Align::Start);
    content.append(&fill_entry);
    content.append(&fill_preview);
    content.append(&fill_button);

    let result = gtk::Label::new(None);
    result.set_xalign(0.0);
    result.set_wrap(true);
    result.add_css_class("dim-label");
    content.append(&result);
    let close = gtk::Button::with_label("Close");
    close.set_halign(gtk::Align::End);
    content.append(&close);
    window.set_child(Some(&content));

    let update_rename_preview = {
        let app = app.clone();
        let label = rename_preview.clone();
        let entry = rename_entry.clone();
        move || {
            label.set_text(&rename_preview_text(&app, &entry.text()));
        }
    };
    let update_fill_preview = {
        let app = app.clone();
        let label = fill_preview.clone();
        let entry = fill_entry.clone();
        move || {
            label.set_text(&fill_preview_text(&app, &entry.text()));
        }
    };
    update_rename_preview();
    update_fill_preview();
    {
        let update = update_rename_preview.clone();
        rename_entry.connect_changed(move |_| update());
    }
    {
        let update = update_fill_preview.clone();
        fill_entry.connect_changed(move |_| update());
    }
    {
        let app = app.clone();
        let window = window.clone();
        let entry = rename_entry.clone();
        let result = result.clone();
        let update_preview = update_rename_preview.clone();
        rename_button.connect_clicked(move |_| {
            let count = app.selected.borrow().len();
            if count == 0 {
                result.set_text("Select one or more files first.");
                return;
            }
            let pattern = entry.text().to_string();
            if let Err(error) = patterns::render(&pattern, &mira::model::TagValues::default()) {
                result.set_text(&format!("Pattern error: {error}"));
                return;
            }
            let callback_app = app.clone();
            let callback_entry = entry.clone();
            let result_callback = result.clone();
            let update_callback = update_preview.clone();
            let parent = window.clone();
            let message = format!("Rename {count} selected files using this pattern? Existing files are never overwritten.");
            dialogs::confirm(
                &parent,
                "Rename files",
                &message,
                "Rename",
                false,
                move || match callback_app.rename_selected(&callback_entry.text()) {
                    Ok(renamed) => {
                        result_callback.set_text(&format!("Renamed {renamed} files."));
                        update_callback();
                    }
                    Err(error) => {
                        result_callback.set_text(&format!("Rename failed: {error}"));
                        dialogs::show_error(&callback_app.window, "Rename failed", &error.to_string());
                    }
                },
            );
        });
    }
    {
        let app = app.clone();
        let entry = fill_entry.clone();
        let result = result.clone();
        let update_preview = update_fill_preview.clone();
        fill_button.connect_clicked(move |_| {
            let pattern = entry.text().to_string();
            match app.tags_from_filename_selected(&pattern) {
                Ok(count) => {
                    result.set_text(&format!(
                        "Filled tags from filenames for {count} files. Save to write them."
                    ));
                    update_preview();
                }
                Err(error) => {
                    result.set_text(&format!("Could not fill tags: {error}"));
                }
            }
        });
    }
    {
        let close_window = window.clone();
        close.connect_clicked(move |_| close_window.close());
    }
    window.present();
}

fn rename_preview_text(app: &App, pattern: &str) -> String {
    let Some((path, values)) = app.first_selected_path_values() else {
        return "Select one or more files to preview a rename.".into();
    };
    match patterns::target_filename(pattern, &values, &path) {
        Ok(target) => {
            let from = path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string());
            let to = target
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| target.display().to_string());
            format!("Preview: {from} → {to}")
        }
        Err(error) => format!("Pattern error: {error}"),
    }
}

fn fill_preview_text(app: &App, pattern: &str) -> String {
    let Some((path, _)) = app.first_selected_path_values() else {
        return "Select one or more files to preview tag filling.".into();
    };
    match patterns::parse_filename(pattern, &path) {
        Ok(Some(values)) => {
            let fields = values
                .iter()
                .map(|(field, value)| format!("{}={value}", field.label()))
                .collect::<Vec<_>>()
                .join(", ");
            format!("Preview: {fields}")
        }
        Ok(None) => "The filename does not match this pattern.".into(),
        Err(error) => format!("Pattern error: {error}"),
    }
}

pub fn open_shortcuts(app: &Rc<App>) {
    let window = gtk::Window::builder()
        .title("Keyboard shortcuts")
        .transient_for(&app.window)
        .modal(true)
        .default_width(480)
        .default_height(500)
        .build();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
    content.set_margin_top(18);
    content.set_margin_bottom(18);
    content.set_margin_start(18);
    content.set_margin_end(18);
    let heading = gtk::Label::new(Some("Keyboard shortcuts"));
    heading.set_xalign(0.0);
    heading.add_css_class("title-3");
    content.append(&heading);
    let grid = gtk::Grid::new();
    grid.set_column_spacing(24);
    grid.set_row_spacing(8);
    for (row, (keys, action)) in [
        ("Ctrl+O", "Open audio files"),
        ("Ctrl+Shift+O", "Open audio folder"),
        ("Ctrl+S", "Save changes"),
        ("Ctrl+Z", "Undo outside a text field"),
        ("Ctrl+F", "Focus the file search"),
        ("Ctrl+Q", "Close Mira"),
        ("Ctrl/Shift+click", "Select multiple files"),
        ("Shift+↑ / Shift+↓", "Extend the file selection"),
        ("Tab / Shift+Tab", "Move between tag fields"),
    ]
    .iter()
    .enumerate()
    {
        let key = gtk::Label::new(Some(keys));
        key.set_xalign(0.0);
        key.add_css_class("dim-label");
        let action = gtk::Label::new(Some(action));
        action.set_xalign(0.0);
        grid.attach(&key, 0, row as i32, 1, 1);
        grid.attach(&action, 1, row as i32, 1, 1);
    }
    content.append(&grid);
    let close = gtk::Button::with_label("Close");
    close.set_halign(gtk::Align::End);
    let close_window = window.clone();
    close.connect_clicked(move |_| close_window.close());
    content.append(&close);
    window.set_child(Some(&content));
    window.present();
}

pub fn open_about(app: &Rc<App>) {
    let window = gtk::Window::builder()
        .title("About Mira")
        .transient_for(&app.window)
        .modal(true)
        .default_width(480)
        .build();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
    content.set_margin_top(24);
    content.set_margin_bottom(24);
    content.set_margin_start(24);
    content.set_margin_end(24);
    let title = gtk::Label::new(Some("Mira"));
    title.add_css_class("title-1");
    let version = gtk::Label::new(Some(&format!("Version {}", env!("CARGO_PKG_VERSION"))));
    let comment = gtk::Label::new(Some(
        "Audio tag and album art editor for Sirius OS.\nPart of the Rigel, Bellatrix and Pictor app family.",
    ));
    comment.set_wrap(true);
    comment.add_css_class("dim-label");
    let formats = gtk::Label::new(Some(
        "Supported tags: AAC, M4A (AAC/ALAC), MP3, FLAC, Ogg Vorbis and Ogg Opus.",
    ));
    formats.set_wrap(true);
    formats.add_css_class("dim-label");
    content.append(&title);
    content.append(&version);
    content.append(&comment);
    content.append(&formats);
    let close = gtk::Button::with_label("Close");
    close.set_halign(gtk::Align::End);
    let close_window = window.clone();
    close.connect_clicked(move |_| close_window.close());
    content.append(&close);
    window.set_child(Some(&content));
    window.present();
}
