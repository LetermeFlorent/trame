mod bash;
mod escape;
mod run;

use std::fs;
use std::path::{Path, PathBuf};

use trame::session::pty::shell_with_prompt_hook;

use crate::pty::{open_shell, screen_text};
use crate::sandbox::Sandbox;
use escape::{ESCAPE_FOLDER, check_escaped_folder};
use run::{Run, count, find_program};

const PROMPT: &[u8] = b"\x1b]133;A";
const STARTED: &[u8] = b"\x1b]133;C";
const FAILED: &[u8] = b"\x1b]133;D;7";
const CWD: &[u8] = b"\x1b]7;file://";
const SHOW_MARKS: &[u8] = b"echo \"[$RC_MARK-$PC_MARK]\"\r";
const MARKS: &str = "[loaded-ran]";
const FOLDER: &str = "a b;c%d";
const FAILED_CODE: i32 = 7;
const LAST: &[u8] = b"\x1b]133;D;3";
const LAST_CODE: i32 = 3;

struct Shell {
    name: &'static str,
    rc: &'static str,
    rc_text: &'static str,
}

const BASH: Shell = Shell {
    name: "bash",
    rc: if cfg!(target_os = "macos") {
        ".bash_profile"
    } else {
        ".bashrc"
    },
    rc_text: "RC_MARK=loaded\nPROMPT_COMMAND='PC_MARK=ran'\n",
};

const ZSH: Shell = Shell {
    name: "zsh",
    rc: ".zshrc",
    rc_text: "RC_MARK=loaded\nprecmd() { PC_MARK=ran }\n",
};

const FISH: Shell = Shell {
    name: "fish",
    rc: ".config/fish/config.fish",
    rc_text: "set -g RC_MARK loaded\nfunction user_prompt --on-event fish_prompt\n    set -g PC_MARK ran\nend\n",
};

fn open(shell: &Shell, case: &str, rc_text: &str) -> (Sandbox, Run) {
    let program =
        find_program(shell.name).unwrap_or_else(|| panic!("{} is not on PATH", shell.name));
    let sandbox = Sandbox::new(&format!("hook-{}-{case}", shell.name));
    let rc = sandbox.root.join(shell.rc);
    fs::create_dir_all(rc.parent().unwrap()).unwrap();
    fs::write(&rc, rc_text).unwrap();
    let run = start(program, &sandbox.root);
    (sandbox, run)
}

fn check_hook(shell: &Shell) {
    let (sandbox, mut run) = open(shell, "marks", shell.rc_text);
    let folder = sandbox.root.join(FOLDER);
    fs::create_dir(&folder).unwrap();
    fs::create_dir(sandbox.root.join(ESCAPE_FOLDER)).unwrap();
    check_user_rc(&mut run);
    check_failed_command(&mut run, &folder);

    run.send(format!("\rsh -c 'exit {LAST_CODE}'\r").as_bytes());
    assert!(
        run.pump_until(|_, raw| count(raw, LAST) > 0),
        "last exit not reported"
    );
    assert_eq!(run.exits, [0, FAILED_CODE, LAST_CODE]);
    check_escaped_folder(&mut run);
    let rc = fs::read_to_string(sandbox.root.join(shell.rc)).unwrap();
    assert_eq!(rc, shell.rc_text);
}

fn start(program: PathBuf, home: &Path) -> Run {
    let mut command = shell_with_prompt_hook(program);
    command.env.push(("HOME".into(), home.into()));
    command
        .env
        .push(("XDG_CONFIG_HOME".into(), home.join(".config").into()));
    Run {
        opened: open_shell(&command, Path::new(env!("CARGO_MANIFEST_DIR"))),
        raw: Vec::new(),
        exits: Vec::new(),
    }
}

fn check_user_rc(run: &mut Run) {
    assert!(
        run.pump_until(|_, raw| count(raw, PROMPT) > 0),
        "no prompt mark:\n{}",
        run.screen()
    );
    let prompts = count(&run.raw, PROMPT);
    run.send(SHOW_MARKS);
    assert!(
        run.pump_until(|terminal, raw| {
            screen_text(terminal).contains(MARKS) && count(raw, PROMPT) > prompts
        }),
        "user rc or prompt hook lost:\n{}",
        run.screen()
    );
}

fn check_failed_command(run: &mut Run, folder: &Path) {
    let quoted = folder.to_str().unwrap();
    let started = count(&run.raw, STARTED);
    run.send(format!("cd '{quoted}'; sh -c 'sleep 1; exit {FAILED_CODE}'\r").as_bytes());
    assert!(
        run.pump_until(|terminal, raw| {
            count(raw, STARTED) > started && terminal.screen().program_working()
        }),
        "command start not seen:\n{}",
        run.screen()
    );
    assert!(
        run.pump_until(|terminal, raw| {
            count(raw, FAILED) > 0 && terminal.screen().cwd() == Some(quoted)
        }),
        "exit or cwd not reported: {:?}",
        run.opened.terminal.screen().cwd()
    );
    assert!(count(&run.raw, CWD) > 0, "cwd mark missing");
    assert!(
        !run.opened.terminal.screen().program_working(),
        "still running at the prompt"
    );
}

#[test]
fn bash_marks_prompts_and_keeps_the_user_rc() {
    check_hook(&BASH);
}

#[test]
#[ignore = "needs zsh on PATH"]
fn zsh_marks_prompts_and_keeps_the_user_rc() {
    check_hook(&ZSH);
}

#[test]
#[ignore = "needs fish on PATH"]
fn fish_marks_prompts_and_keeps_the_user_rc() {
    check_hook(&FISH);
}
