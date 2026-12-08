use gtk::gdk;
use trame::desk::{Closing, Confirm, Edit};
use trame::host::pending::Offer;
use trame::preferences::FormField;
use trame::session::SessionId;
use trame::theme::{Emblem, Swatch};
use trame::ui::frame::EditTarget;

use super::color::rgb_of;
use super::confirm::confirm_label;
use super::heading;
use super::icon::letters_edit;
use crate::gnome::actions::tests::test_state;
use crate::gnome::prefs::hosts::form_of;

#[test]
fn dialog_edits_commit_through_desk() {
    let mut state = test_state();
    let id = state.desk.workspace.add_instance(None, SessionId(1));
    let target = EditTarget::Instance(id);
    let original = state.name_of(target);
    let text = "Build".to_owned();
    state.edit(target, Edit::Name { text, original });
    assert_eq!(state.name_of(target), "Build");
    state.edit(target, Edit::Color(Some(Swatch::Teal)));
    assert_eq!(state.desk.color_of(target), Some(Swatch::Teal));
    let color = Swatch::custom(0x12_34_56);
    state.edit(target, Edit::CustomColor { slot: None, color });
    let custom = &state.desk.preferences.custom_colors;
    assert_eq!(custom.last(), Some(&color));
    assert_eq!(state.desk.color_of(target), Some(color));
    state.edit(target, letters_edit("ab").unwrap());
    let shown = state.desk.emblem_of(target);
    assert!(matches!(shown, Some(Emblem::Letters(_))));
    assert!(letters_edit("abc").is_none());
}

#[test]
fn chosen_rgba_and_group_headings() {
    let rgba = gdk::RGBA::new(1.0, 0.5, 0.0, 1.0);
    assert_eq!(rgb_of(&rgba), 0xff_80_00);
    assert_eq!(heading("MY COLOURS"), "My colours");
}

#[test]
fn confirm_question_settles_through_desk() {
    let mut state = test_state();
    let version = "9.9".to_owned();
    state.desk.update.offer = Some(Offer { version });
    state.ask_close(Closing::Update);
    let question = state.desk.question().unwrap();
    assert_eq!(question.confirm, Confirm::Restart);
    let (label, look) = confirm_label(state.desk.strings, question.confirm);
    assert_eq!(label, state.desk.strings.restart);
    assert_eq!(look, adw::ResponseAppearance::Suggested);
    let effects = state.desk.settle_closing(false);
    state.apply(effects);
    assert!(state.desk.question().is_none());
    let (_, look) = confirm_label(state.desk.strings, Confirm::Remove);
    assert_eq!(look, adw::ResponseAppearance::Destructive);
}

#[test]
fn ssh_rows_fill_the_host_form() {
    let entry = form_of(["box", "me", "2222", ""]);
    let host = entry.form.host().unwrap();
    assert_eq!(host.target, "me@box");
    assert_eq!(host.port, Some(2222));
    assert_eq!(entry.form.secret(), None);
    let wrong = form_of(["box", "me", "port", "pw"]);
    assert_eq!(wrong.form.first_invalid(), Some(FormField::Port));
}

#[test]
fn a_new_file_name_stays_inside_the_tree() {
    use super::create::target;
    use std::path::{Path, PathBuf};
    let root = Path::new("/r");
    assert_eq!(target(root, " a.md "), Some(PathBuf::from("/r/a.md")));
    assert_eq!(target(root, "notes/"), Some(PathBuf::from("/r/notes")));
    assert_eq!(target(root, "d/b.txt"), Some(PathBuf::from("/r/d/b.txt")));
    for bad in ["", "/", "../x", "/etc/x", "a/../b", "./a"] {
        assert_eq!(target(root, bad), None, "{bad}");
    }
}
