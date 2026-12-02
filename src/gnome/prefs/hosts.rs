mod saved;

use std::cell::RefCell;
use std::rc::Rc;

use adw::prelude::*;
use trame::desk::HostForm;
use trame::input::TextField;
use trame::locale::Strings;
use trame::preferences::{ConnectForm, FormField, SshHost};

use crate::gnome::window::WindowCtx;

pub use saved::{OnHost, OnSaved, fill_saved};

type OnMode = Box<dyn Fn(bool)>;

#[derive(Clone)]
pub struct HostFields(Rc<Fields>);

struct Fields {
    rows: [adw::EntryRow; 4],
    cancel: adw::ButtonRow,
    original: RefCell<Option<SshHost>>,
    mode: RefCell<Option<OnMode>>,
}

pub fn host_fields(strings: &Strings) -> HostFields {
    let entry = |title: &str| adw::EntryRow::builder().title(title).build();
    let secret = adw::PasswordEntryRow::builder()
        .title(strings.ssh_password)
        .build();
    let rows = [
        entry(strings.ssh_address),
        entry(strings.ssh_user),
        entry(strings.ssh_port),
        secret.upcast(),
    ];
    for row in &rows {
        row.connect_changed(|row| row.remove_css_class("error"));
    }
    let cancel = adw::ButtonRow::builder()
        .title(strings.cancel)
        .visible(false)
        .build();
    let fields = Rc::new(Fields {
        rows,
        cancel,
        original: RefCell::default(),
        mode: RefCell::default(),
    });
    let weak = Rc::downgrade(&fields);
    fields.cancel.connect_activated(move |_| {
        if let Some(fields) = weak.upgrade() {
            HostFields(fields).clear();
        }
    });
    HostFields(fields)
}

impl HostFields {
    pub fn rows(&self) -> &[adw::EntryRow; 4] {
        &self.0.rows
    }

    pub fn widgets(&self) -> Vec<gtk::Widget> {
        let rows = self.0.rows.iter().map(|row| row.clone().upcast());
        rows.chain([self.0.cancel.clone().upcast()]).collect()
    }

    pub fn on_mode(&self, show: impl Fn(bool) + 'static) {
        *self.0.mode.borrow_mut() = Some(Box::new(show));
    }

    pub fn edit(&self, host: SshHost) {
        let entry = HostForm::changing(host);
        for (row, text) in self.0.rows.iter().zip(texts_of(&entry.form)) {
            row.set_text(&text);
        }
        *self.0.original.borrow_mut() = entry.original;
        self.set_mode(true);
        self.0.rows[0].grab_focus();
    }

    pub fn clear(&self) {
        self.0.rows.iter().for_each(|row| row.set_text(""));
        self.0.original.take();
        self.set_mode(false);
    }

    pub fn forgotten(&self, host: &SshHost) {
        if self.0.original.borrow().as_ref() == Some(host) {
            self.clear();
        }
    }

    fn set_mode(&self, editing: bool) {
        self.0.cancel.set_visible(editing);
        if let Some(show) = self.0.mode.borrow().as_ref() {
            show(editing);
        }
    }

    pub fn store(&self, ctx: &WindowCtx) -> Option<SshHost> {
        let texts = self.0.rows.each_ref().map(|row| row.text());
        let mut entry = form_of(texts.each_ref().map(|t| t.as_str()));
        entry.original = self.0.original.borrow().clone();
        let stored = ctx.state.borrow_mut().store_host(&mut entry);
        match stored {
            Some(_) => self.clear(),
            None => self.mark(entry.form.focus()),
        }
        stored
    }

    fn mark(&self, field: FormField) {
        if let Some(row) = row_of(&self.0.rows, field) {
            row.add_css_class("error");
            row.grab_focus();
        }
    }
}

pub fn texts_of(form: &ConnectForm) -> [String; 4] {
    FormField::ALL.map(|field| form.field(field).text().to_owned())
}

pub fn form_of(texts: [&str; 4]) -> HostForm {
    let mut entry = HostForm::new();
    for (field, text) in FormField::ALL.into_iter().zip(texts) {
        entry.form.focus_on(field);
        *entry.form.focused_mut() = TextField::new(text);
    }
    entry
}

fn row_of(rows: &[adw::EntryRow; 4], field: FormField) -> Option<&adw::EntryRow> {
    let index = FormField::ALL.iter().position(|f| *f == field)?;
    rows.get(index)
}
