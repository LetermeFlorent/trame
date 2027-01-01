mod alerts;
mod closing;
mod commands;
mod edit;
mod effect;
mod grids;
pub mod hosts;
mod paste;
mod quit;
mod restarts;
mod saved;
mod search;
pub mod sessions;
mod settings;
mod setup;
mod tabs;
mod transfer;
mod update;
mod write;

use crate::files::IconStore;
use crate::host::persist::Saver;
use crate::host::power::Power;
use crate::host::quit::Quit;
use crate::locale::Strings;
use crate::preferences::Preferences;
use crate::session::Transcripts;
use crate::theme::Theme;
use crate::workspace::Workspace;

pub use alerts::Alert;
use alerts::Alerts;
pub use closing::{Closing, Confirm, Question};
pub use edit::Edit;
pub use effect::{Effect, Effects, Outcome};
pub use grids::{FALLBACK_GRID, Grids};
pub use hosts::{HostForm, written_by_hand};
pub use paste::PendingPaste;
pub use restarts::Restarts;
pub use search::Finder;
pub use sessions::{Leaving, Sessions, ShellStart, Waiting};
pub use setup::DeskSetup;
use tabs::{ClosedTabs, Starting};
pub use tabs::{FolderTarget, Placement};
pub use transfer::{MovedInstance, TornTab};
pub use update::UpdateState;

pub struct Desk {
    pub workspace: Workspace,
    pub sessions: Sessions,
    pub preferences: Preferences,
    pub saver: Saver,
    pub transcripts: Transcripts,
    pub icons: IconStore,
    pub power: Power,
    pub theme: Theme,
    pub strings: &'static Strings,
    pub update: UpdateState,
    pub restarts: Restarts,
    pub closing: Option<Closing>,
    pub finder: Finder,
    alerts: Alerts,
    closed: ClosedTabs,
    quit: Option<Quit>,
    starting: Vec<Starting>,
}
