use std::cell::RefCell;
use std::rc::Rc;

use gtk::prelude::*;
use gtk4 as gtk;

type ConfirmCallback = Rc<RefCell<Option<Box<dyn FnOnce()>>>>;

pub fn confirm(
    parent: &impl IsA<gtk::Window>,
    title: &str,
    message: &str,
    action: &str,
    destructive: bool,
    on_confirm: impl FnOnce() + 'static,
) {
    let window = gtk::Window::builder()
        .title(title)
        .modal(true)
        .default_width(420)
        .resizable(false)
        .build();
    window.set_transient_for(Some(parent));
    window.set_destroy_with_parent(true);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(18);
    content.set_margin_bottom(18);
    content.set_margin_start(18);
    content.set_margin_end(18);
    let label = gtk::Label::new(Some(message));
    label.set_wrap(true);
    label.set_xalign(0.0);
    let buttons = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    buttons.set_halign(gtk::Align::End);
    let cancel = gtk::Button::with_label("Cancel");
    let confirm = gtk::Button::with_label(action);
    if destructive {
        confirm.add_css_class("destructive-action");
    } else {
        confirm.add_css_class("suggested-action");
    }
    buttons.append(&cancel);
    buttons.append(&confirm);
    content.append(&label);
    content.append(&buttons);
    window.set_child(Some(&content));
    let close_window = window.clone();
    cancel.connect_clicked(move |_| close_window.close());
    let callback: ConfirmCallback = Rc::new(RefCell::new(Some(Box::new(on_confirm))));
    let close_confirm = window.clone();
    confirm.connect_clicked(move |_| {
        close_confirm.close();
        if let Some(callback) = callback.borrow_mut().take() {
            callback();
        }
    });
    window.present();
}

pub fn show_error(parent: &impl IsA<gtk::Window>, title: &str, message: &str) {
    let window = gtk::Window::builder()
        .title(title)
        .modal(true)
        .default_width(440)
        .resizable(false)
        .build();
    window.set_transient_for(Some(parent));
    window.set_destroy_with_parent(true);
    let content = gtk::Box::new(gtk::Orientation::Vertical, 12);
    content.set_margin_top(18);
    content.set_margin_bottom(18);
    content.set_margin_start(18);
    content.set_margin_end(18);
    let label = gtk::Label::new(Some(message));
    label.set_wrap(true);
    label.set_xalign(0.0);
    label.set_selectable(true);
    let close = gtk::Button::with_label("Close");
    close.set_halign(gtk::Align::End);
    let close_window = window.clone();
    close.connect_clicked(move |_| close_window.close());
    content.append(&label);
    content.append(&close);
    window.set_child(Some(&content));
    window.present();
}
