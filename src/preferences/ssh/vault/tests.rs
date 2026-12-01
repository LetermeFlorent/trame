use super::{SshHost, Vault};

const TEST: Vault = Vault::with_prefix("trame-test/ssh/");

fn host() -> SshHost {
    SshHost::parse("tester@vault.example:2222").expect("a valid host")
}

#[test]
#[ignore = "needs a private Secret Service: dbus-run-session with an unlocked gnome-keyring-daemon"]
fn secret_service_round_trip() {
    let host = host();
    TEST.store(&host, "first pässword").expect("stored");
    assert_eq!(TEST.load(&host).as_deref(), Some("first pässword"));
    TEST.store(&host, "second").expect("replaced");
    assert_eq!(TEST.load(&host).as_deref(), Some("second"));
    TEST.forget(&host);
    assert_eq!(TEST.load(&host), None);
    TEST.forget(&host);
}

#[test]
#[ignore = "needs a private session bus with no Secret Service or a locked keyring"]
fn unavailable_keyring_fails_cleanly() {
    let host = host();
    assert!(TEST.store(&host, "secret").is_err());
    assert_eq!(TEST.load(&host), None);
    TEST.forget(&host);
}
