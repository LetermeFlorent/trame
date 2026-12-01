const STATE_VARIABLE: &str = "XDG_STATE_HOME";
const STATE_FOLDER: &str = "trame-test-state";

extern "C" fn private_state() {
    let folder = std::env::temp_dir().join(STATE_FOLDER);
    unsafe { std::env::set_var(STATE_VARIABLE, folder) };
}

#[used]
#[cfg_attr(
    any(target_os = "linux", target_os = "android"),
    unsafe(link_section = ".init_array")
)]
#[cfg_attr(
    target_vendor = "apple",
    unsafe(link_section = "__DATA,__mod_init_func")
)]
static PRIVATE_STATE: extern "C" fn() = private_state;
