mod listing;
mod live;
mod menu;
mod wire;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use trame::files::{home_dir, short_path};
use trame::locale::Strings;
use trame::workspace::FileTree;

pub use menu::wire_menu;
pub use wire::wire;

const PICK_ICON: &str = "folder-open-symbolic";
const FILES_ICON: &str = "folder-symbolic";
const SHOWN_ICON: &str = "pan-down-symbolic";
const HIDDEN_ICON: &str = "pan-up-symbolic";
const EMPTY: &str = "empty";
const LISTED: &str = "listed";
const GAP: i32 = 6;

type Opener = Rc<RefCell<Option<Box<dyn Fn(PathBuf)>>>>;

pub struct FilePanel {
    pub section: gtk::Box,
    pub bar: gtk::Box,
    pub toggle: gtk::ToggleButton,
    pub open: gtk::Button,
    pub pick: gtk::Button,
    title: gtk::Label,
    chevron: gtk::Image,
    stack: gtk::Stack,
    pub list: gtk::ListView,
    root: RefCell<Option<PathBuf>>,
    listed: live::Listed,
    opener: Opener,
}

impl FilePanel {
    pub fn new() -> Self {
        let (bar, toggle, pick, title, chevron) = bottom_bar();
        let opener = Opener::default();
        let list = listing::list_view(&opener);
        let (section, stack, open) = tree_section(&list);
        Self {
            section,
            bar,
            toggle,
            open,
            pick,
            title,
            chevron,
            stack,
            list,
            root: RefCell::new(None),
            listed: live::Listed::default(),
            opener,
        }
    }

    pub fn label(&self, strings: &Strings) {
        self.open.set_label(strings.open_folder);
        self.pick.set_tooltip_text(Some(strings.pick_folder));
        self.toggle.set_tooltip_text(Some(strings.file_tree));
        self.title.set_label(strings.file_tree);
    }

    pub fn on_open(&self, run: impl Fn(PathBuf) + 'static) {
        *self.opener.borrow_mut() = Some(Box::new(run));
    }

    pub fn root(&self) -> Option<PathBuf> {
        self.root.borrow().clone()
    }

    pub fn set_rail(&self, rail: bool) {
        self.title.set_visible(!rail);
        self.chevron.set_visible(!rail);
    }

    pub fn sync(&self, tree: &FileTree, strings: &Strings) {
        self.section.set_visible(tree.open);
        self.toggle.set_active(tree.open);
        self.chevron
            .set_icon_name(Some(if tree.open { SHOWN_ICON } else { HIDDEN_ICON }));
        let shown = tree.root.as_deref().filter(|path| path.is_dir());
        self.pick.set_visible(tree.open && shown.is_some());
        self.title.set_label(&match shown {
            Some(path) if tree.open => folder_name(path),
            _ => strings.file_tree.to_owned(),
        });
        if *self.root.borrow() == tree.root {
            return;
        }
        self.root.replace(tree.root.clone());
        self.show(shown);
    }

    pub fn reload(&self) {
        live::refresh_all(&self.listed);
    }

    fn show(&self, shown: Option<&Path>) {
        match shown {
            Some(path) => {
                self.list
                    .set_model(Some(&listing::model(path, &self.listed)));
                self.stack.set_visible_child_name(LISTED);
            }
            None => {
                self.list.set_model(None::<&gtk::SingleSelection>);
                self.stack.set_visible_child_name(EMPTY);
            }
        }
    }
}

fn folder_name(path: &Path) -> String {
    short_path(path, home_dir().as_deref())
}

fn bottom_bar() -> (
    gtk::Box,
    gtk::ToggleButton,
    gtk::Button,
    gtk::Label,
    gtk::Image,
) {
    let pick = gtk::Button::builder()
        .icon_name(PICK_ICON)
        .css_classes(["flat"])
        .build();
    let title = gtk::Label::builder()
        .xalign(0.0)
        .hexpand(true)
        .ellipsize(gtk::pango::EllipsizeMode::Middle)
        .build();
    let chevron = gtk::Image::from_icon_name(HIDDEN_ICON);
    let inner = gtk::Box::new(gtk::Orientation::Horizontal, GAP);
    inner.append(&gtk::Image::from_icon_name(FILES_ICON));
    inner.append(&title);
    inner.append(&chevron);
    let toggle = gtk::ToggleButton::builder()
        .child(&inner)
        .hexpand(true)
        .css_classes(["flat"])
        .build();
    let row = gtk::Box::builder()
        .spacing(GAP / 2)
        .margin_start(GAP)
        .margin_end(GAP)
        .margin_top(GAP)
        .margin_bottom(GAP)
        .build();
    row.append(&toggle);
    row.append(&pick);
    let bar = gtk::Box::new(gtk::Orientation::Vertical, 0);
    bar.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    bar.append(&row);
    (bar, toggle, pick, title, chevron)
}

fn tree_section(list: &gtk::ListView) -> (gtk::Box, gtk::Stack, gtk::Button) {
    let open = gtk::Button::builder()
        .halign(gtk::Align::Center)
        .valign(gtk::Align::Center)
        .css_classes(["suggested-action"])
        .build();
    let scroll = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .vexpand(true)
        .child(list)
        .build();
    let stack = gtk::Stack::builder().vexpand(true).build();
    stack.add_named(&open, Some(EMPTY));
    stack.add_named(&scroll, Some(LISTED));
    stack.set_visible_child_name(EMPTY);
    let section = gtk::Box::new(gtk::Orientation::Vertical, 0);
    section.append(&stack);
    section.set_visible(false);
    (section, stack, open)
}
