mod canvas;
mod keys;
mod shell;
mod state;
#[allow(dead_code)]
mod theme;

use std::env;
use std::error::Error;

use cxx_qt_lib::{QGuiApplication, QQmlApplicationEngine, QUrl};

const UI_VARIABLE: &str = "TRAME_UI";
const QT_UI: &str = "qt";
const MAIN_QML: &str = "qrc:/qt/qml/trame/ui/src/qt/main.qml";

pub fn wanted() -> bool {
    env::var(UI_VARIABLE).is_ok_and(|value| value == QT_UI)
}

pub fn run() -> Result<(), Box<dyn Error>> {
    cxx_qt::init_qml_module!("trame.ui");
    let mut app = QGuiApplication::new();
    let mut engine = QQmlApplicationEngine::new();
    if let Some(engine) = engine.as_mut() {
        engine.load(&QUrl::from(MAIN_QML));
    }
    if let Some(app) = app.as_mut() {
        app.exec();
    }
    Ok(())
}
