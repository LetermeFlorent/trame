use crate::workspace::Edge;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Command {
    NewTab,
    CloseTab,
    ReopenTab,
    NewInstance,
    SplitRight,
    SplitDown,
    ToggleSidebar,
    Copy,
    Paste,
    Find,
    NextTab,
    PreviousTab,
    NextInstance,
    PreviousInstance,
    FocusPane(Edge),
    FontBigger,
    FontSmaller,
    FontReset,
    ScrollPageUp,
    ScrollPageDown,
    ScrollTop,
    ScrollBottom,
}
