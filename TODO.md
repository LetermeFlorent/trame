# Linux and Windows parity: what is left

The GNOME UI (branch `gtk`) and the classic UI now cover the same features. Everything below is
still open.

## Next steps

In this order:

1. Speed pass on the new code: GNOME paint, sidebar rail, tab drag and drop, pane sync, mouse
   encoding, classic preedit. Measure before and after, keep only real gains.
2. Clippy errors to fix:
   - `chunks_exact`: `src/app/running/frame/system_tests.rs:66`, `:67`
   - `too_many_lines`: `src/app/running/pointer/selection/mod.rs:91`, `src/gnome/dialogs/ssh.rs:22`,
     `src/gnome/prefs/connections.rs:12`, `src/gnome/prefs/display.rs:14`,
     `src/gnome/sidebar/drag.rs:17`, `src/gnome/sidebar/moves.rs:50`,
     `src/gnome/tabs/adding.rs:17`, `src/gnome/tabs/dnd.rs:16`
   - `field_reassign_with_default`: `src/gnome/state/tests.rs:122`
3. Bring the shared commits (everything outside `src/gnome`) onto branch `windows`, then run
   `cargo check --target x86_64-pc-windows-gnu --no-default-features` and
   `cargo test --locked -j2 --no-default-features` there.
4. Publish a first Linux release asset (the `linux-gnome` release job exists but has not run yet).

## Known gaps

These were found during the headless test runs and left as they are for now:

- Curly underline still differs slightly from Ptyxis. Emoji are drawn smaller than in Ptyxis.
- Tab drag between two GNOME windows is not tested. Nothing is tested on Wayland.
- Escape over the sidebar add button does not cancel a drag under Xvfb.
- Shift+F10 is always taken by trame.
- macOS bash and bash older than 4.4 get no prompt marks.
- Popover paddings do not follow the display scale.
- Test runs on Windows and macOS still write to the real state folders.
- Pre-existing test failures: `language_write_relabels_the_desk`,
  `unc_paths_skip_filesystem_stat_calls`.
