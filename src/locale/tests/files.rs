use super::texts::differ;
use crate::locale::Strings;

#[test]
fn each_language_has_its_own_file_tree_texts() {
    let picks: [fn(&Strings) -> &'static str; 6] = [
        |s| s.open_folder,
        |s| s.file_tree,
        |s| s.new_file,
        |s| s.new_folder,
        |s| s.edit_preview,
        |s| s.file_partial,
    ];
    picks.into_iter().for_each(differ);
}
