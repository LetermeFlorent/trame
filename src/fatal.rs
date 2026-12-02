const APP_NAME: &str = env!("CARGO_PKG_NAME");

#[cfg(windows)]
pub fn report(message: &str) {
    use std::ptr;
    use trame::utf16::wide;
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

    let text = wide(message.as_ref());
    let caption = wide(APP_NAME.as_ref());
    unsafe {
        MessageBoxW(
            ptr::null_mut(),
            text.as_ptr(),
            caption.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
pub fn report(message: &str) {
    eprintln!("{message}");
    #[cfg(gnome_ui)]
    if gtk_dialog(message) {
        return;
    }
    tell(message, |program, args| {
        std::process::Command::new(program)
            .args(args)
            .status()
            .ok()
            .and_then(|status| status.code())
    });
}

#[cfg(gnome_ui)]
fn gtk_dialog(message: &str) -> bool {
    use gtk::{gio, glib};

    if gtk::init().is_err() {
        return false;
    }
    let main = glib::MainLoop::new(None, false);
    let done = main.clone();
    gtk::AlertDialog::builder()
        .message(APP_NAME)
        .detail(message)
        .modal(true)
        .build()
        .choose(None::<&gtk::Window>, None::<&gio::Cancellable>, move |_| {
            done.quit()
        });
    main.run();
    true
}

#[cfg(not(windows))]
fn tell(message: &str, run: impl Fn(&str, &[&str]) -> Option<i32>) -> bool {
    const CLOSED: i32 = 1;
    let text = format!("--text={message}");
    let title = format!("--title={APP_NAME}");
    let dialog = ["--error", "--no-markup", title.as_str(), text.as_str()];
    let body = message
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let sender = format!("--app-name={APP_NAME}");
    let notice = [
        "--urgency=critical",
        sender.as_str(),
        "--",
        APP_NAME,
        body.as_str(),
    ];
    matches!(run("zenity", &dialog), Some(0 | CLOSED)) || run("notify-send", &notice) == Some(0)
}

#[cfg(all(test, not(windows)))]
mod tests {
    use std::cell::RefCell;

    use super::tell;

    #[test]
    fn fatal_message_tries_a_dialog_then_a_notification() {
        let tried = RefCell::new(Vec::new());
        let none = tell("a <b> & c", |program, args| {
            tried
                .borrow_mut()
                .push((program.to_owned(), args.join(" ")));
            None
        });
        assert!(!none);
        assert_eq!(
            tried.take(),
            [
                (
                    "zenity".into(),
                    "--error --no-markup --title=trame --text=a <b> & c".into()
                ),
                (
                    "notify-send".into(),
                    "--urgency=critical --app-name=trame -- trame a &lt;b&gt; &amp; c".into()
                ),
            ]
        );
        for (closed, shown) in [(Some(0), true), (Some(1), true), (Some(5), false)] {
            let told = tell("boom", |program, _| {
                tried.borrow_mut().push((program.to_owned(), String::new()));
                if program == "zenity" { closed } else { None }
            });
            assert_eq!(told, shown);
        }
        assert_eq!(tried.take().len(), 4);
    }
}
