use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use ed25519_compact::{KeyPair, Seed};

use trame::host::update::installer::home::{self, Build};
use trame::host::update::replace::check::SMALLEST_RELEASE;
use trame::host::update::replace::signed::{SignedList, digest};
use trame::host::update::replace::swap::{self, OLD_SUFFIX};
use trame::host::update::route::Route;
use trame::host::update::version::Version;

const WORKFLOW: &str = include_str!("../../../../.github/workflows/release.yml");

struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("trame-home-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).expect("scratch folder");
        Self(folder)
    }

    fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).expect("scratch file");
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn program(fill: u8) -> Vec<u8> {
    let mut bytes = b"\x7fELF".to_vec();
    bytes.resize(SMALLEST_RELEASE as usize, fill);
    bytes
}

#[cfg(unix)]
fn mode(path: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt;
    fs::metadata(path).expect("metadata").permissions().mode() & 0o777
}

#[test]
fn a_home_install_keeps_its_own_kind_of_build() {
    assert_eq!(
        Route::Home(Build::Classic).asset("0.4.0"),
        "trame-0.4.0-x86_64-linux"
    );
    assert_eq!(
        Route::Home(Build::Gnome).asset("0.4.0"),
        "trame-0.4.0-x86_64-linux-gnome"
    );
    let expected = match cfg!(feature = "gnome") {
        true => Build::Gnome,
        false => Build::Classic,
    };
    assert_eq!(Build::current(), expected);
    assert!(!Route::Home(Build::Gnome).replaces());
    assert!(WORKFLOW.contains("\"dist/trame-$version-x86_64-linux\""));
    assert!(WORKFLOW.contains("\"dist/trame-$version-x86_64-linux-gnome\""));
}

#[test]
fn a_release_without_the_matching_build_is_not_offered() {
    let version = Version::parse("1.2.3").expect("a version");
    let keys = KeyPair::from_seed(Seed::new([3; 32]));
    let hash = digest(&program(1)[..]).expect("a digest");
    let list = format!("# trame v1.2.3\n{hash}  trame-1.2.3-x86_64-linux\n").into_bytes();
    let signature = keys.sk.sign(&list, None).to_vec();
    let signed = || SignedList::checked(list.clone(), signature.clone(), &keys.pk, version);
    assert!(home::offers(signed(), Build::Classic, version));
    assert!(!home::offers(signed(), Build::Gnome, version));
    let unreachable = || Err(io::Error::other("offline"));
    assert!(home::offers(unreachable(), Build::Gnome, version));
}

#[test]
fn a_verified_build_replaces_the_program_and_keeps_its_mode() {
    let scratch = Scratch::new("place");
    let exe = scratch.file("trame", &program(1));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o755)).expect("mode");
    }
    let fresh = program(2);
    let download = scratch.file("download", &fresh);
    let expected = digest(&fresh[..]).expect("a digest");
    let fixed = scratch.file("trame.new", b"another instance");
    home::place(&download, &expected, &exe, &|_| Ok(())).expect("placed");
    assert_eq!(fs::read(&fixed).expect("untouched"), b"another instance");
    assert_eq!(listing(&scratch).len(), 4);
    assert_eq!(fs::read(&exe).expect("program"), fresh);
    assert_eq!(
        fs::read(swap::sibling(&exe, OLD_SUFFIX)).expect("old"),
        program(1)
    );
    #[cfg(unix)]
    assert_eq!(mode(&exe), 0o755);
}

#[test]
fn a_build_that_fails_its_checksum_leaves_the_program_alone() {
    let scratch = Scratch::new("refused");
    let exe = scratch.file("trame", &program(1));
    let download = scratch.file("download", &program(2));
    let expected = digest(&program(3)[..]).expect("a digest");
    assert!(home::place(&download, &expected, &exe, &|_| Ok(())).is_err());
    assert_eq!(fs::read(&exe).expect("program"), program(1));
    assert_eq!(listing(&scratch).len(), 2);
}

#[test]
fn a_build_that_cannot_start_leaves_the_program_alone() {
    let scratch = Scratch::new("dead");
    let exe = scratch.file("trame", &program(1));
    let fresh = program(2);
    let download = scratch.file("download", &fresh);
    let expected = digest(&fresh[..]).expect("a digest");
    let refused = |_: &Path| Err(io::Error::other("missing libraries"));
    assert!(home::place(&download, &expected, &exe, &refused).is_err());
    assert_eq!(fs::read(&exe).expect("program"), program(1));
    assert_eq!(listing(&scratch).len(), 2);
}

#[cfg(unix)]
#[test]
fn the_start_probe_follows_the_exit_status() {
    assert!(home::starts(Path::new("/bin/true")).is_ok());
    assert!(home::starts(Path::new("/bin/false")).is_err());
    assert!(home::starts(Path::new("/nonexistent/trame")).is_err());
}

fn listing(scratch: &Scratch) -> Vec<std::ffi::OsString> {
    fs::read_dir(&scratch.0)
        .expect("listing")
        .flatten()
        .map(|entry| entry.file_name())
        .collect()
}
