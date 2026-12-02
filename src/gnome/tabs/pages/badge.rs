use adw::prelude::*;
use trame::workspace::{Pane, Workspace};

const HOST_ICON: &str = "web-browser-symbolic";
const HOST_CHARS: i32 = 24;

pub struct HostBadge {
    pub widget: gtk::Box,
    label: gtk::Label,
}

impl HostBadge {
    pub fn new() -> Self {
        let widget = gtk::Box::new(gtk::Orientation::Horizontal, 4);
        widget.set_margin_end(6);
        widget.set_visible(false);
        widget.add_css_class("dim-label");
        let label = gtk::Label::builder()
            .ellipsize(gtk::pango::EllipsizeMode::End)
            .max_width_chars(HOST_CHARS)
            .build();
        widget.append(&gtk::Image::from_icon_name(HOST_ICON));
        widget.append(&label);
        Self { widget, label }
    }

    pub fn set(&self, host: Option<String>) {
        self.widget.set_visible(host.is_some());
        if let Some(text) = host.filter(|text| self.label.text() != *text) {
            self.label.set_text(&text);
        }
    }
}

pub fn host_label(workspace: &Workspace, pane: &Pane) -> Option<String> {
    let host = workspace.tab_host(pane.active_tab()?)?;
    Some(host.label())
}
