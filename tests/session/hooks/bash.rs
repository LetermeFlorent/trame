use super::{BASH, open};

const STRICT_RC: &str = "set -e\n";
const SURVIVES: &[u8] = b"false && true\r";
const STILL_ALIVE: &[u8] = b"echo alive-$((6*7))\r";
const EXPORTED_RC: &str = "export PROMPT_COMMAND='PC_MARK=$?'\n";
const NESTED: &[u8] = b"bash --norc\r";
const NESTED_STATUS: &[u8] = b"(exit 4)\recho \"pc-$PC_MARK\"\r";

#[test]
fn bash_with_set_e_survives_a_failed_list() {
    let (_sandbox, mut run) = open(&BASH, "strict", STRICT_RC);
    run.send(SURVIVES);
    run.send(STILL_ALIVE);
    assert!(
        run.pump_until(|terminal, _| crate::pty::screen_text(terminal).contains("alive-42")),
        "the shell exited:\n{}",
        run.screen()
    );
}

#[test]
fn nested_bash_runs_an_exported_prompt_command() {
    let (_sandbox, mut run) = open(&BASH, "exported", EXPORTED_RC);
    run.send(NESTED);
    run.send(NESTED_STATUS);
    assert!(
        run.pump_until(|terminal, _| crate::pty::screen_text(terminal).contains("pc-4")),
        "exit status lost:\n{}",
        run.screen()
    );
    assert!(
        !run.screen().contains("__trame_prompt"),
        "missing hook in the nested shell:\n{}",
        run.screen()
    );
}
