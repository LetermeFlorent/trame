use std::path::PathBuf;

use trame::host::door::Call;
use trame::host::update::UpdateStatus;
use trame::session::SessionEvent;
use trame::workspace::InstanceId;

use trame::desk::FolderTarget;

#[derive(Clone, Debug)]
pub enum UserEvent<K> {
    Session(K, SessionEvent),
    Update(UpdateStatus),
    Folder(K, FolderTarget, PathBuf),
    Icon(K, InstanceId, u64),
    Picture(K),
    Call(Call),
    #[cfg_attr(not(windows), allow(dead_code))]
    ShowTab(String),
}
