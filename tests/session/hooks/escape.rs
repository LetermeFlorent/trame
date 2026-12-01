use super::CWD;
use super::run::{Run, count};

pub(super) const ESCAPE_FOLDER: &str = "x\x1b]2;pwned\x07y";
const ENTER_ESCAPE_FOLDER: &[u8] = b"cd ~/x*y\r";
const ESCAPED_TAIL: &[u8] = b"pwned%07y";
const OSC_END: u8 = 0x07;
const ESC: u8 = 0x1b;
const ESCAPE_DIR: &[u8] = b"/x";
const HOOK_CWD: &[u8] = b"\x1b]133;A\x07\x1b]7;file://";

pub(super) fn check_escaped_folder(run: &mut Run) {
    let start = run.raw.len();
    run.send(ENTER_ESCAPE_FOLDER);
    assert!(
        run.pump_until(|_, raw| hook_cwd_ended(&raw[start..])),
        "no cwd after the cd"
    );
    assert!(
        count(&run.raw, ESCAPED_TAIL) > 0,
        "escaped folder not reported:\n{}",
        run.screen()
    );
    let injected = run
        .raw
        .split(|&byte| byte == OSC_END)
        .filter_map(|part| {
            let at = part.windows(CWD.len()).position(|window| window == CWD)?;
            Some(&part[at + CWD.len()..])
        })
        .any(|payload| payload.contains(&ESC));
    assert!(!injected, "a folder name escaped its OSC 7");
}

fn hook_cwd_ended(output: &[u8]) -> bool {
    (0..output.len())
        .filter(|&at| output[at..].starts_with(HOOK_CWD))
        .filter_map(|at| {
            let payload = &output[at + HOOK_CWD.len()..];
            Some(&payload[..payload.iter().position(|&byte| byte == OSC_END)?])
        })
        .any(|payload| {
            payload
                .windows(ESCAPE_DIR.len())
                .any(|window| window == ESCAPE_DIR)
        })
}
