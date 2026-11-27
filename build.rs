const ICON_PATH: &str = "assets/trame.ico";

fn main() {
    println!("cargo:rerun-if-changed={ICON_PATH}");
    println!("cargo::rustc-check-cfg=cfg(gnome_ui)");
    if gnome_ui() {
        println!("cargo::rustc-cfg=gnome_ui");
    }
    println!("cargo::rustc-check-cfg=cfg(qt_ui)");
    if qt_ui() {
        println!("cargo::rustc-cfg=qt_ui");
    }
    embed_icon();
    build_qt();
}

#[cfg(all(feature = "qt", target_os = "linux"))]
fn build_qt() {
    use cxx_qt_build::{CxxQtBuilder, QmlModule};
    let module = QmlModule::new("trame.ui").qml_files([
        "src/qt/main.qml",
        "src/qt/Sidebar.qml",
        "src/qt/TabStrip.qml",
        "src/qt/PreferencesDialog.qml",
        "src/qt/RenameDialog.qml",
    ]);
    println!("cargo::rerun-if-changed=src/qt/embed.cpp");
    let builder = CxxQtBuilder::new_qml_module(module).files(["src/qt/shell.rs"]);
    unsafe {
        builder.cc_builder(|cc| {
            cc.file("src/qt/embed.cpp");
        })
    }
    .build();
}

#[cfg(not(all(feature = "qt", target_os = "linux")))]
fn build_qt() {}

fn qt_ui() -> bool {
    let linux = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux");
    linux && std::env::var_os("CARGO_FEATURE_QT").is_some()
}

fn gnome_ui() -> bool {
    let linux = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("linux");
    linux && std::env::var_os("CARGO_FEATURE_GNOME").is_some()
}

#[cfg(windows)]
fn embed_icon() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon(ICON_PATH);
    resource
        .compile()
        .expect("failed to embed the executable icon");
}

#[cfg(not(windows))]
fn embed_icon() {}
