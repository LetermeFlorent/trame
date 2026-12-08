use trame::geometry::Point;
use trame::ui::Hit;
use trame::ui::frame::tree_height;

use crate::{frame, text_system, workspace};

#[test]
fn the_file_tree_folds_out_under_the_instances() {
    let mut text = text_system();
    let mut workspace = workspace();
    let closed = frame(&mut text, &workspace);
    let files = closed
        .files
        .as_ref()
        .expect("the sidebar shows the tree toggle");
    let sidebar = closed.sidebar.as_ref().expect("the panel is open");
    assert_eq!(files.rect.height, 0.0);
    assert_eq!(sidebar.rect.bottom(), files.toggle.y);
    let toggle = files.toggle.center();
    assert_eq!(closed.hit(toggle, false), Some(Hit::FilesToggle));
    workspace.file_tree.open = true;
    let open = frame(&mut text, &workspace);
    let files = open.files.as_ref().expect("the tree is shown");
    let sidebar = open.sidebar.as_ref().expect("the panel is open");
    assert_eq!(sidebar.rect.bottom(), files.rect.y);
    assert_eq!(files.rect.bottom(), files.toggle.y);
    assert_eq!(files.toggle.bottom(), open.footer.rect.y);
    assert_eq!(files.toggle.width, sidebar.rect.width);
    assert_eq!(open.content, closed.content);
}

#[test]
fn the_tree_split_keeps_both_parts_visible() {
    assert_eq!(tree_height(None, 400.0), 200.0);
    assert_eq!(tree_height(Some(150.0), 400.0), 150.0);
    assert_eq!(tree_height(Some(10.0), 400.0), 60.0);
    assert_eq!(tree_height(Some(900.0), 400.0), 340.0);
    assert_eq!(tree_height(Some(900.0), 40.0), 40.0);
}

#[test]
fn the_tree_split_follows_the_stored_height_and_can_be_grabbed() {
    let mut text = text_system();
    let mut workspace = workspace();
    workspace.file_tree.open = true;
    workspace.file_tree.height = Some(120.0);
    let layout = frame(&mut text, &workspace);
    let files = layout.files.as_ref().expect("the tree is shown");
    assert_eq!(files.rect.height, 120.0);
    let edge = Point::new(files.rect.center().x, files.rect.y);
    assert_eq!(layout.hit(edge, false), Some(Hit::FilesSplit));
}
