use std::ffi::{OsStr, OsString};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::host::persist::app_dir;
use crate::log_error;

use super::super::ShellCommand;

const HOOK_DIR: &str = "shell";
const BASH_FILE: &str = "trame.bash";
const ZSH_DIR: &str = "zsh";
const ZSH_FILE: &str = ".zshenv";
const ZDOTDIR: &str = "ZDOTDIR";
const SAVED_ZDOTDIR: &str = "TRAME_ZDOTDIR";
const FISH_INIT_FLAG: &str = "--init-command";
const BASH_RC_FLAG: &str = "--rcfile";

const BASH_LOGIN_FLAG: &str = "-l";
const BASH_LOGIN: &str = "TRAME_BASH_LOGIN";

const BASH_HOOK: &str = r#"if [ -n "${TRAME_BASH_LOGIN+x}" ]; then
    unset TRAME_BASH_LOGIN
    if [ -r /etc/profile ]; then . /etc/profile; fi
    for __trame_file in ~/.bash_profile ~/.bash_login ~/.profile; do
        if [ -r "$__trame_file" ]; then . "$__trame_file"; break; fi
    done
    unset __trame_file
elif [ -r ~/.bashrc ]; then . ~/.bashrc; fi
__trame_prompt() {
    local code=$__trame_code dir= char index
    for (( index = 0; index < ${#PWD}; index++ )); do
        char=${PWD:index:1}
        case $char in
            [[:cntrl:]%\;]) printf -v char '%%%02X' "'$char" ;;
        esac
        dir+=$char
    done
    printf '\e]133;D;%s\a\e]133;A\a\e]7;file://%s%s\a' "$code" "$HOSTNAME" "$dir"
    if [[ $- != *e* ]]; then return "$code"; fi
}
__trame_call='__trame_code=$?; if declare -F __trame_prompt >/dev/null; then __trame_prompt; elif [[ $- != *e* ]] && (( __trame_code )); then (exit "$__trame_code"); fi'
if [[ "$(declare -p PROMPT_COMMAND 2>/dev/null)" == "declare -a"* ]]; then
    PROMPT_COMMAND=("$__trame_call" "${PROMPT_COMMAND[@]}")
else
    PROMPT_COMMAND="$__trame_call${PROMPT_COMMAND:+;$PROMPT_COMMAND}"
fi
unset __trame_call
PS0="${PS0-}"'\e]133;C\a'
if (( BASH_VERSINFO[0] * 100 + BASH_VERSINFO[1] < 404 )); then
    PROMPT_COMMAND="$PROMPT_COMMAND;__trame_ready=1"
    trap 'if [[ $BASH_COMMAND == "__trame_code=\$?" ]]; then __trame_ready=; elif [[ -n $__trame_ready ]]; then __trame_ready=; printf "\e]133;C\a"; fi' DEBUG
fi
"#;

const ZSH_HOOK: &str = r#"if [[ -n ${TRAME_ZDOTDIR+x} ]]; then
    export ZDOTDIR=$TRAME_ZDOTDIR
    unset TRAME_ZDOTDIR
else
    unset ZDOTDIR
fi
if [[ -r ${ZDOTDIR:-$HOME}/.zshenv ]]; then
    source ${ZDOTDIR:-$HOME}/.zshenv
fi
if [[ -o interactive ]]; then
    __trame_precmd() {
        local code=$?
        emulate -L zsh
        local dir= char
        for char in ${(s::)PWD}; do
            [[ $char == [[:cntrl:]%\;] ]] && printf -v char '%%%02X' "'$char"
            dir+=$char
        done
        printf '\e]133;D;%s\a\e]133;A\a\e]7;file://%s%s\a' "$code" "$HOST" "$dir"
    }
    __trame_preexec() {
        emulate -L zsh
        printf '\e]133;C\a'
    }
    precmd_functions=(__trame_precmd $precmd_functions)
    preexec_functions+=(__trame_preexec)
fi
"#;

const FISH_HOOK: &str = r"function __trame_preexec --on-event fish_preexec
    printf '\e]133;C\a'
end
function __trame_postexec --on-event fish_postexec
    printf '\e]133;D;%s\a' $status
end
function __trame_prompt --on-event fish_prompt
    printf '\e]133;A\a\e]7;file://%s%s\a' $hostname (string escape --style=url -- $PWD)
end";

pub(in crate::session::pty) fn with_prompt_hook(shell: ShellCommand) -> ShellCommand {
    let name = shell.program.file_name().and_then(OsStr::to_str);
    let hooked = match name {
        Some("bash") => hook_files().map(|dir| bash(shell.clone(), dir)),
        Some("zsh") => hook_files().map(|dir| zsh(shell.clone(), dir)),
        Some("fish") => Some(fish(shell.clone())),
        _ => None,
    };
    hooked.unwrap_or(shell)
}

fn bash(mut shell: ShellCommand, dir: &Path) -> ShellCommand {
    let asked = shell.args.len();
    shell.args.retain(|arg| arg != BASH_LOGIN_FLAG);
    if shell.args.len() < asked {
        shell.env.push((BASH_LOGIN.into(), "1".into()));
    }
    let rc = [OsString::from(BASH_RC_FLAG), dir.join(BASH_FILE).into()];
    shell.args.splice(0..0, rc);
    shell
}

fn zsh(mut shell: ShellCommand, dir: &Path) -> ShellCommand {
    if let Some(saved) = std::env::var_os(ZDOTDIR) {
        shell.env.push((SAVED_ZDOTDIR.into(), saved));
    }
    shell
        .env
        .push((ZDOTDIR.into(), dir.join(ZSH_DIR).into_os_string()));
    shell
}

fn fish(mut shell: ShellCommand) -> ShellCommand {
    shell
        .args
        .extend([FISH_INIT_FLAG, FISH_HOOK].map(OsString::from));
    shell
}

fn hook_files() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    let dir = DIR
        .get_or_init(|| app_dir().map(|dir| dir.join(HOOK_DIR)))
        .as_deref()?;
    write_hooks(dir)
        .inspect_err(|error| log_error!("the shell prompt hook could not be written: {error}"))
        .ok()?;
    Some(dir)
}

fn write_hooks(dir: &Path) -> io::Result<()> {
    write_if_changed(&dir.join(BASH_FILE), BASH_HOOK)?;
    write_if_changed(&dir.join(ZSH_DIR).join(ZSH_FILE), ZSH_HOOK)
}

fn write_if_changed(path: &Path, text: &str) -> io::Result<()> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    if fs::read(path).is_ok_and(|old| old == text.as_bytes()) {
        return Ok(());
    }
    let folder = path.parent().unwrap_or(path);
    fs::create_dir_all(folder)?;
    let unique = NEXT.fetch_add(1, Ordering::Relaxed);
    let temp = folder.join(format!(".tmp-{}-{unique}", std::process::id()));
    fs::write(&temp, text)?;
    fs::rename(&temp, path).inspect_err(|_| {
        let _ = fs::remove_file(&temp);
    })
}
