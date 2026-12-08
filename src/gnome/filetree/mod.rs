mod listing;
mod wire;

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use adw::prelude::*;
use trame::files::{home_dir, short_path};
use trame::locale::Strings;
use trame::workspace::FileTree;

pub use wire::wire;

const PICK_ICON: &str = "folder-open-symbolic";
const EMPTY: &str = "empty";
const LISTED: &str = "listed";

type Opener = Rc<RefCell<Option<Box<dyn Fn(PathBuf)>>>>;

pub struct FilePanel {
    pub view: adw::ToolbarView,
    pub open: gtk::Button,
    pub pick: gtk::Button,
    title: adw::WindowTitle,
    stack: gtk::Stack,
    list: gtk::ListView,
    root: RefCell<Option<PathBuf>>,
    opener: Opener,
}

impl FilePanel {
    pub fn new() -> Self {
        let title = adw::WindowTitle::new("", "");
        let pick = gtk::Button::from_icon_name(PICK_ICON);
        let header = adw::HeaderBar::new();
        header.set_title_widget(Some(&title));
        header.pack_end(&pick);
        let open = gtk::Button::builder()
            .halign(gtk::Align::Center)
            .valign(gtk::Align::Center)
            .css_classes(["pill", "suggested-action"])
            .build();
        let opener = Opener::default();
        let list = listing::list_view(&opener);
        let scroll = gtk::ScrolledWindow::builder()
            .hscrollbar_policy(gtk::PolicyType::Never)
            .vexpand(true)
            .child(&list)
            .build();
        let stack = gtk::Stack::new();
        stack.add_named(&open, Some(EMPTY));
        stack.add_named(&scroll, Some(LISTED));
        stack.set_visible_child_name(EMPTY);
        let view = adw::ToolbarView::builder().vexpand(true).build();
        view.add_top_bar(&header);
        view.set_content(Some(&stack));
        Self {
            view,
            open,
            pick,
            title,
            stack,
            list,
            root: RefCell::new(None),
            opener,
        }
    }

    pub fn label(&self, strings: &Strings) {
        self.open.set_label(strings.open_folder);
        self.pick.set_tooltip_text(Some(strings.pick_folder));
        self.title.set_title(strings.file_tree);
    }

    pub fn on_open(&self, run: impl Fn(PathBuf) + 'static) {
        *self.opener.borrow_mut() = Some(Box::new(run));
    }

    pub fn root(&self) -> Option<PathBuf> {
        self.root.borrow().clone()
    }

    pub fn sync(&self, tree: &FileTree) {
        if *self.root.borrow() == tree.root {
            return;
        }
        self.root.replace(tree.root.clone());
        let shown = tree.root.as_deref().filter(|path| path.is_dir());
        self.pick.set_visible(shown.is_some());
        self.title
            .set_subtitle(&shown.map(folder_name).unwrap_or_default());
        match shown {
            Some(path) => {
                self.list.set_model(Some(&listing::model(path)));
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
