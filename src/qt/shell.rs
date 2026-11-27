use core::pin::Pin;
use std::sync::Arc;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QColor, QString};
use trame::desk::{Closing, Desk, DeskSetup, Edit, Effects, Grids};
use trame::host::persist::Role;
use trame::session::{Notifier, SessionEvent, SessionId};
use trame::theme::Appearance;
use trame::ui::frame::EditTarget;
use trame::workspace::{InstanceId, PaneLayout};

use super::canvas::Canvas;
use super::keys::encode_qt;
use super::state;
use super::theme::{self, KdeColors, Rgb};

const DARK_BELOW: u32 = 128;

#[cxx_qt::bridge]
mod ffi {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qcolor.h");
        type QColor = cxx_qt_lib::QColor;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, snapshot)]
        #[qproperty(QString, menus)]
        #[qproperty(QColor, background)]
        #[qproperty(QColor, text)]
        #[qproperty(QColor, accent)]
        type Shell = super::ShellRust;

        #[qinvokable]
        fn start(self: Pin<&mut Shell>);

        #[qinvokable]
        fn run_command(self: Pin<&mut Shell>, index: i32);

        #[qinvokable]
        fn activate_instance(self: Pin<&mut Shell>, id: i32);

        #[qinvokable]
        fn activate_tab(self: Pin<&mut Shell>, id: i64);

        #[qinvokable]
        fn close_tab(self: Pin<&mut Shell>, id: i64);

        #[qinvokable]
        fn close_instance(self: Pin<&mut Shell>, id: i32);

        #[qinvokable]
        fn settle_closing(self: Pin<&mut Shell>, confirmed: bool);

        #[qinvokable]
        fn place_terminal(
            self: Pin<&mut Shell>,
            x: i32,
            y: i32,
            width: i32,
            height: i32,
            ratio: f64,
        );

        #[qinvokable]
        fn show_terminal(self: Pin<&mut Shell>, visible: bool);

        #[qinvokable]
        fn rename_instance(self: Pin<&mut Shell>, id: i32, name: &QString);

        #[qinvokable]
        fn set_preferences(
            self: Pin<&mut Shell>,
            font_size: f64,
            detect_links: bool,
            smooth_scroll: bool,
            confirm_close: bool,
        );

        #[qinvokable]
        fn key_pressed(self: Pin<&mut Shell>, key: i32, text: &QString, modifiers: i32);
    }

    impl cxx_qt::Threading for Shell {}
}

#[derive(Default)]
pub struct ShellRust {
    snapshot: QString,
    menus: QString,
    background: QColor,
    text: QColor,
    accent: QColor,
    desk: Option<Desk>,
    canvas: Option<Canvas>,
}

impl ffi::Shell {
    fn start(mut self: Pin<&mut Self>) {
        if self.rust().desk.is_some() {
            return;
        }
        let colors = theme::load();
        let thread = self.qt_thread();
        let notifier: Notifier = Arc::new(move |event| {
            let _ = thread.queue(move |shell| shell.session_event(event));
        });
        let mut desk = Desk::new(DeskSetup {
            preferences: Default::default(),
            slot: Role::Guest.slot(0),
            notifier,
            appearance: appearance(&colors),
            icon_dir: None,
        });
        let effects = desk.open(trame::desk::Placement::Instance);
        state::apply(&mut desk, effects, &Grids::default());
        self.as_mut().set_menus(QString::from(state::menus(desk.strings)));
        self.as_mut().set_background(color(colors.background));
        self.as_mut().set_text(color(colors.text));
        self.as_mut().set_accent(color(colors.accent));
        self.as_mut().rust_mut().get_mut().desk = Some(desk);
        self.refresh();
    }

    fn run_command(self: Pin<&mut Self>, index: i32) {
        let Some(command) = state::command_at(index) else {
            return;
        };
        self.drive(|desk| {
            desk.command(false, command, &PaneLayout::default())
                .unwrap_or_default()
        });
    }

    fn activate_instance(self: Pin<&mut Self>, id: i32) {
        self.drive(|desk| {
            desk.activate_instance(InstanceId(id as u32));
            trame::desk::Effect::StartShown.into()
        });
    }

    fn activate_tab(self: Pin<&mut Self>, id: i64) {
        self.drive(|desk| {
            desk.workspace.activate_tab(SessionId(id as u64));
            trame::desk::Effect::StartShown.into()
        });
    }

    fn close_tab(self: Pin<&mut Self>, id: i64) {
        self.drive(|desk| desk.close_tab(false, SessionId(id as u64)));
    }

    fn close_instance(self: Pin<&mut Self>, id: i32) {
        self.drive(|desk| desk.ask_close(Closing::Instance(InstanceId(id as u32)), false));
    }

    fn settle_closing(self: Pin<&mut Self>, confirmed: bool) {
        self.drive(|desk| desk.settle_closing(confirmed));
    }

    fn place_terminal(mut self: Pin<&mut Self>, x: i32, y: i32, width: i32, height: i32, ratio: f64) {
        if width <= 0 || height <= 0 {
            return;
        }
        let ratio = ratio as f32;
        let rust = self.as_mut().rust_mut().get_mut();
        let rect = (x, y, width, height);
        if let Some(canvas) = rust.canvas.as_mut() {
            canvas.place(rect, ratio);
        } else if let Some(desk) = rust.desk.as_ref() {
            let size = (width as u32, height as u32);
            match Canvas::open(desk.preferences.font_pixels(ratio), size) {
                Ok(mut canvas) => {
                    canvas.place(rect, ratio);
                    rust.canvas = Some(canvas);
                }
                Err(error) => return trame::log_error!("{error}"),
            }
        }
        self.drive(|_| trame::desk::Effect::StartShown.into());
    }

    fn show_terminal(self: Pin<&mut Self>, visible: bool) {
        if let Some(canvas) = self.rust().canvas.as_ref() {
            canvas.show(visible);
        }
    }

    fn rename_instance(self: Pin<&mut Self>, id: i32, name: &QString) {
        let text = name.to_string();
        self.drive(|desk| {
            let id = InstanceId(id as u32);
            let original = desk
                .workspace
                .instances
                .iter()
                .find(|instance| instance.id == id)
                .map(|instance| instance.name.clone())
                .unwrap_or_default();
            desk.commit(EditTarget::Instance(id), Edit::Name { text, original })
        });
    }

    fn set_preferences(
        self: Pin<&mut Self>,
        font_size: f64,
        detect_links: bool,
        smooth_scroll: bool,
        confirm_close: bool,
    ) {
        self.drive(|desk| {
            let next = desk.preferences.with(|prefs| {
                prefs.font_size = font_size as f32;
                prefs.detect_links = detect_links;
                prefs.smooth_scroll = smooth_scroll;
                prefs.confirm_close = confirm_close;
            });
            desk.store_preferences(next)
        });
    }

    fn key_pressed(self: Pin<&mut Self>, key: i32, text: &QString, modifiers: i32) {
        let text = text.to_string();
        self.drive(|desk| {
            if let Some(session) = desk.sessions.active(&desk.workspace) {
                let modes = session.terminal().screen().modes();
                if let Some(bytes) = encode_qt(key, &text, modifiers, modes) {
                    session.terminal().screen_mut().reset_display();
                    session.write(bytes);
                }
            }
            Effects::default()
        });
    }

    fn session_event(self: Pin<&mut Self>, event: SessionEvent) {
        self.drive(|desk| state::handle(desk, event));
    }

    fn drive(mut self: Pin<&mut Self>, act: impl FnOnce(&mut Desk) -> Effects) {
        let rust = self.as_mut().rust_mut().get_mut();
        if let Some(desk) = rust.desk.as_mut() {
            let effects = act(desk);
            let grids = rust.canvas.as_mut().map_or_else(Grids::default, |canvas| {
                canvas.sync(desk);
                canvas.grids(desk)
            });
            state::apply(desk, effects, &grids);
            desk.resize_shells(&grids);
        }
        self.refresh();
    }

    fn refresh(mut self: Pin<&mut Self>) {
        let rust = self.as_mut().rust_mut().get_mut();
        let Some(desk) = rust.desk.as_ref() else {
            return;
        };
        if let Some(canvas) = rust.canvas.as_mut() {
            canvas.paint(desk);
        }
        let json = state::snapshot(desk, desk.quitting());
        self.set_snapshot(QString::from(json));
    }
}

fn appearance(colors: &KdeColors) -> Appearance {
    let (r, g, b) = colors.background;
    let luma = (299 * u32::from(r) + 587 * u32::from(g) + 114 * u32::from(b)) / 1000;
    if luma < DARK_BELOW {
        Appearance::Dark
    } else {
        Appearance::Light
    }
}

fn color((r, g, b): Rgb) -> QColor {
    QColor::from_rgb(i32::from(r), i32::from(g), i32::from(b))
}
