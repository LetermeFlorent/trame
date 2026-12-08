mod editor;
mod files;
pub mod hit;
mod label;
mod marks;
mod panes;
mod sidebar;
mod titlebar;

pub use editor::{
    ColorsView, EditAnchor, EditKind, EditTarget, EditorFrame, EditorRequest, EmblemSlot,
    EmblemView, FieldFrame, FormAction, FormButton, FormFrame, FormRow, MenuEntry, MenuFrame,
    MenuRequest, PickerFrame, PickerPart, PickerView, SECRET_MASK, SwatchSlot,
};
pub use files::{FileRowFrame, FilesFrame, FilesListing, file_rows_shown, tree_height};
pub use label::{fit_label, fit_label_start, fit_text_start};
pub use panes::{HostBadge, PaneFrame, TabFrame};
pub use sidebar::{
    BarPart, Chip, ChoiceRow, ConnectionsPage, FooterButton, FooterFrame, FormPage, HostList,
    HostRow, HostsView, InstancesPage, KeyControl, KeyNotice, ListControl, MessageFrame,
    MessageRequest, PopupFrame, RailFrame, RailSlot, ScrollBar, SettingControl, SettingLine,
    SettingsFrame, SettingsPage, SettingsRequest, SettingsTab, ShortcutsPage, ShortcutsView,
    SidebarFrame, SidebarItem, SidebarRow, Stepper, ToggleRow, dragged_width, key_label,
    shown_width,
};
pub use titlebar::{TitleBarFrame, WindowControls};

use std::path::Path;

use crate::display::PanelSide;
use crate::geometry::Rect;
use crate::locale::Strings;
use crate::session::SessionId;
use crate::text::TextSystem;
use crate::ui::metrics::UiMetrics;
use crate::ui::motion::Motion;
use crate::workspace::{Divider, PaneId, Workspace};

pub struct FrameInput<'a> {
    pub workspace: &'a Workspace,
    pub width: f32,
    pub height: f32,
    pub metrics: UiMetrics,
    pub maximized: bool,
    pub fullscreen: bool,
    pub title: &'a dyn Fn(SessionId) -> String,
    pub folder: Option<&'a Path>,
    pub update: Option<&'a str>,
    pub unsaved: bool,
    pub update_failed: bool,
    pub strings: &'static Strings,
    pub peek: bool,
}

#[derive(Clone, Debug)]
pub struct FrameLayout {
    pub bounds: Rect,
    pub metrics: UiMetrics,
    pub title_bar: TitleBarFrame,
    pub side: Rect,
    pub reveal: f32,
    pub sidebar: Option<SidebarFrame>,
    pub rail: Option<RailFrame>,
    pub files: Option<FilesFrame>,
    pub footer: FooterFrame,
    pub content: Rect,
    pub panes: Vec<PaneFrame>,
    pub dividers: Vec<Divider>,
    pub editor: Option<EditorFrame>,
    pub menu: Option<MenuFrame>,
    pub settings: Option<SettingsFrame>,
    pub message: Option<MessageFrame>,
    pub blocked: bool,
}

impl FrameLayout {
    pub fn compute(text: &mut TextSystem, input: &FrameInput) -> Self {
        Self::compute_with(text, input, &mut Motion::default())
    }

    pub fn compute_with(text: &mut TextSystem, input: &FrameInput, motion: &mut Motion) -> Self {
        let bounds = Rect::new(0.0, 0.0, input.width, input.height);
        let (bar, rest) = bounds.split_top(input.metrics.px(UiMetrics::TITLE_BAR));
        let title_bar = titlebar::layout_title_bar(text, input, bar);
        let columns = sidebar::Columns::split(input, rest, motion);
        let content = columns.content;
        let footer = sidebar::layout_footer(text, input, columns.side);
        let (mut sidebar, files) = side_parts(text, input, &columns, footer.above(columns.sidebar));
        let rail = columns
            .has_rail()
            .then(|| sidebar::layout_rail(input, footer.above(columns.side)));
        let mut context = panes::PaneContext {
            text,
            metrics: input.metrics,
            title: input.title,
            workspace: input.workspace,
            motion,
        };
        let active = input.workspace.active_instance();
        let (mut panes, dividers) = panes::layout_panes(&mut context, content, active);
        marks::apply(input.workspace, sidebar.as_mut(), &mut panes);
        Self {
            bounds,
            metrics: input.metrics,
            title_bar,
            side: columns.side,
            reveal: columns.reveal,
            sidebar,
            rail,
            files,
            footer,
            content,
            panes,
            dividers,
            editor: None,
            menu: None,
            settings: None,
            message: None,
            blocked: false,
        }
    }

    pub fn sidebar_edge(&self) -> Rect {
        let line = self.metrics.line();
        let grab = self.metrics.px(UiMetrics::DIVIDER_GRAB);
        let x = match self.metrics.panel {
            PanelSide::Left => self.side.right() - line,
            PanelSide::Right => self.side.x,
        };
        Rect::new(x, self.side.y, line, self.side.height).inset_by(-grab, 0.0)
    }

    pub fn pane(&self, id: PaneId) -> Option<&PaneFrame> {
        self.panes.iter().find(|pane| pane.id == id)
    }
}

fn side_parts(
    text: &mut TextSystem,
    input: &FrameInput,
    columns: &sidebar::Columns,
    area: Rect,
) -> (Option<SidebarFrame>, Option<FilesFrame>) {
    if columns.reveal <= 0.0 {
        return (None, None);
    }
    let (list, files) = files::carve(input, area);
    (
        Some(sidebar::layout_sidebar(text, input, list)),
        Some(files),
    )
}

fn stack_from_right<I: Copy, T>(
    items: &[I],
    mut right: f32,
    gap: f32,
    mut place: impl FnMut(I, f32) -> (T, f32),
) -> Vec<T> {
    let mut placed = Vec::with_capacity(items.len());
    for &item in items.iter().rev() {
        let (value, left) = place(item, right);
        right = left - gap;
        placed.push(value);
    }
    placed.reverse();
    placed
}
