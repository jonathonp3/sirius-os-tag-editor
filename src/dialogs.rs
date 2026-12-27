use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk4 as gtk;
use libadwaita as adw;
use adw::prelude::*;

type ConfirmCallback = Rc<RefCell<Option<Box<dyn FnOnce()>>>>;

pub fn confirm(
    parent: &impl IsA<gtk::Window>,
    title: &str,
    message: &str,
    action: &str,
    destructive: bool,
    on_confirm: impl FnOnce() + 'static,
) {
    let dialog = adw::MessageDialog::new(Some(parent), Some(title), Some(message));
    dialog.set_modal(true);
    dialog.add_response("cancel", "Cancel");
    dialog.add_response("confirm", action);
    dialog.set_response_appearance(
        "confirm",
        if destructive {
            adw::ResponseAppearance::Destructive
        } else {
            adw::ResponseAppearance::Suggested
        },
    );
    dialog.set_default_response(Some("confirm"));
    dialog.set_close_response("cancel");
    let callback: ConfirmCallback = Rc::new(RefCell::new(Some(Box::new(on_confirm))));
    dialog.connect_response(None, move |_, response| {
        if response == "confirm" {
            if let Some(callback) = callback.borrow_mut().take() {
                callback();
            }
        }
    });
    dialog.present();
}

pub fn show_error(parent: &impl IsA<gtk::Window>, title: &str, message: &str) {
    let dialog = adw::MessageDialog::new(Some(parent), Some(title), Some(message));
    dialog.set_modal(true);
    dialog.add_response("close", "Close");
    dialog.set_default_response(Some("close"));
    dialog.set_close_response("close");
    dialog.present();
}

pub fn window(
    parent: &impl IsA<gtk::Window>,
    title: &str,
    width: i32,
    height: i32,
) -> (adw::Window, gtk::Box) {
    let window = adw::Window::builder()
        .title(title)
        .transient_for(parent)
        .modal(true)
        .default_width(width)
        .default_height(height)
        .build();
    window.set_destroy_with_parent(true);
    let header = adw::HeaderBar::new();
    header.set_title_widget(Some(&adw::WindowTitle::new(title, "")));
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let toolbar = adw::ToolbarView::new();
    toolbar.add_top_bar(&header);
    toolbar.set_content(Some(&content));
    window.set_content(Some(&toolbar));
    (window, content)
}
