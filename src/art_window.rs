use std::cell::RefCell;
use std::rc::Rc;
use std::sync::Arc;
use std::sync::mpsc::{self, TryRecvError};
use std::time::Duration;

use gtk::prelude::*;
use gtk4 as gtk;

use crate::app::App;
use mira::artwork::{self, ArtResult};
use mira::model::Cover;

pub fn open(app: Rc<App>) {
    let window = gtk::Window::builder()
        .title("Find album art online")
        .transient_for(&app.window)
        .modal(true)
        .default_width(760)
        .default_height(700)
        .build();
    let content = gtk::Box::new(gtk::Orientation::Vertical, 10);
    content.set_margin_top(16);
    content.set_margin_bottom(16);
    content.set_margin_start(18);
    content.set_margin_end(18);
    let intro = gtk::Label::new(Some(
        "Search by artist or album, then apply an artwork preview to the selected track(s).",
    ));
    intro.set_wrap(true);
    intro.set_xalign(0.0);
    intro.add_css_class("dim-label");
    content.append(&intro);

    let search_grid = gtk::Grid::new();
    search_grid.set_column_spacing(10);
    search_grid.set_row_spacing(8);
    let artist_entry = gtk::Entry::new();
    artist_entry.set_placeholder_text(Some("Artist"));
    artist_entry.set_hexpand(true);
    let album_entry = gtk::Entry::new();
    album_entry.set_placeholder_text(Some("Album"));
    album_entry.set_hexpand(true);
    let (artist, album) = app.selected_artist_album();
    artist_entry.set_text(&artist);
    album_entry.set_text(&album);
    let search_button = gtk::Button::with_label("Search");
    search_button.add_css_class("suggested-action");
    search_grid.attach(&gtk::Label::new(Some("Artist")), 0, 0, 1, 1);
    search_grid.attach(&artist_entry, 1, 0, 1, 1);
    search_grid.attach(&gtk::Label::new(Some("Album")), 0, 1, 1, 1);
    search_grid.attach(&album_entry, 1, 1, 1, 1);
    search_grid.attach(&search_button, 2, 1, 1, 1);
    content.append(&search_grid);

    let status = gtk::Label::new(Some(if app.has_selection() {
        "Choose Search to load artwork."
    } else {
        "Select one or more tracks to apply artwork."
    }));
    status.set_xalign(0.0);
    status.set_wrap(true);
    status.add_css_class("dim-label");
    content.append(&status);

    let results = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let scrolled = gtk::ScrolledWindow::new();
    scrolled.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scrolled.set_vexpand(true);
    scrolled.set_child(Some(&results));
    content.append(&scrolled);
    let close = gtk::Button::with_label("Close");
    close.set_halign(gtk::Align::End);
    content.append(&close);
    window.set_child(Some(&content));

    {
        let click_button = search_button.clone();
        let artist_activate = artist_entry.clone();
        let album_activate = album_entry.clone();
        let search = Rc::new({
            let app = app.clone();
            let artist_entry = artist_entry.clone();
            let album_entry = album_entry.clone();
            let search_button = search_button.clone();
            let status = status.clone();
            let results = results.clone();
            move || {
                let artist = artist_entry.text().to_string();
                let album = album_entry.text().to_string();
                if artist.trim().is_empty() && album.trim().is_empty() {
                    status.set_text("Enter an artist or album.");
                    return;
                }
                clear_box(&results);
                status.set_text("Searching for artwork…");
                search_button.set_sensitive(false);
                let (sender, receiver) = mpsc::channel();
                std::thread::spawn(move || {
                    let result = artwork::search_album_art(&artist, &album)
                        .map_err(|error| error.to_string());
                    let _ = sender.send(result);
                });
                let ui = app.clone();
                let status = status.clone();
                let results = results.clone();
                let search_button = search_button.clone();
                let receiver = RefCell::new(Some(receiver));
                glib::timeout_add_local(Duration::from_millis(100), move || {
                    let received = receiver
                        .borrow()
                        .as_ref()
                        .map(|receiver| receiver.try_recv());
                    match received {
                        Some(Ok(Ok(results_list))) => {
                            *receiver.borrow_mut() = None;
                            status.set_text(&format!("{} artwork result(s).", results_list.len()));
                            render_results(&ui, &results, &status, results_list);
                            search_button.set_sensitive(true);
                            glib::ControlFlow::Break
                        }
                        Some(Ok(Err(error))) => {
                            *receiver.borrow_mut() = None;
                            status.set_text(&format!("Search failed: {error}"));
                            search_button.set_sensitive(true);
                            glib::ControlFlow::Break
                        }
                        Some(Err(TryRecvError::Empty)) => glib::ControlFlow::Continue,
                        Some(Err(TryRecvError::Disconnected)) => {
                            *receiver.borrow_mut() = None;
                            status.set_text("Search stopped unexpectedly.");
                            search_button.set_sensitive(true);
                            glib::ControlFlow::Break
                        }
                        None => glib::ControlFlow::Break,
                    }
                });
            }
        });
        {
            let search = search.clone();
            click_button.connect_clicked(move |_| search());
        }
        {
            let search = search.clone();
            artist_activate.connect_activate(move |_| search());
        }
        {
            let search = search.clone();
            album_activate.connect_activate(move |_| search());
        }
    }
    {
        let close_window = window.clone();
        close.connect_clicked(move |_| close_window.close());
    }
    window.present();
}

fn clear_box(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

fn render_results(
    app: &Rc<App>,
    container: &gtk::Box,
    status: &gtk::Label,
    results: Vec<ArtResult>,
) {
    if results.is_empty() {
        status.set_text("No artwork results.");
        return;
    }
    for result in results {
        let row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        row.set_margin_top(4);
        row.set_margin_bottom(4);
        row.set_margin_start(4);
        row.set_margin_end(4);
        let picture = gtk::Picture::new();
        picture.set_content_fit(gtk::ContentFit::Contain);
        picture.set_size_request(96, 96);
        picture.set_can_shrink(true);
        set_cover_picture(&picture, &result.cover);
        let labels = gtk::Box::new(gtk::Orientation::Vertical, 2);
        labels.set_hexpand(true);
        let title = gtk::Label::new(Some(if result.album.is_empty() {
            &result.artist
        } else {
            &result.album
        }));
        title.set_xalign(0.0);
        title.set_wrap(true);
        let artist = gtk::Label::new(Some(&result.artist));
        artist.set_xalign(0.0);
        artist.add_css_class("dim-label");
        let dimensions = gtk::Label::new(Some(&format!(
            "{} × {} px",
            result.cover.width, result.cover.height
        )));
        dimensions.set_xalign(0.0);
        dimensions.add_css_class("dim-label");
        labels.append(&title);
        labels.append(&artist);
        labels.append(&dimensions);
        let apply = gtk::Button::with_label("Apply");
        apply.set_sensitive(app.has_selection());
        {
            let app = app.clone();
            let status = status.clone();
            let cover = result.cover.clone();
            apply.connect_clicked(move |_| {
                app.apply_cover_to_selected(cover.clone());
                status.set_text("Artwork applied. Save to write it to the selected files.");
            });
        }
        row.append(&picture);
        row.append(&labels);
        row.append(&apply);
        container.append(&row);
    }
}

fn set_cover_picture(picture: &gtk::Picture, cover: &Arc<Cover>) {
    let bytes = glib::Bytes::from(&cover.data);
    if let Ok(texture) = gtk::gdk::Texture::from_bytes(&bytes) {
        picture.set_paintable(Some(&texture));
    }
}
