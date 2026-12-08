use trame::ui::Hit;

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
