# Linux and Windows parity: what is left

The GNOME UI (branch `gtk`) and the classic UI now cover the same features. Everything below is
still open.

## Next steps

In this order:

1. Speed pass done, nothing kept. Under Xvfb with a steady colored flood, GNOME paint takes about
   1.4 ms of CPU per frame, 86% of it in pango and GSK calls of `text::draw_row`. Reusing one
   cell text buffer (-0.7%) and caching the layout baseline (within noise) gave no measurable
   gain. Pane sync takes 37 to 64 µs per update. Sidebar rail, tab drag and drop, mouse encoding
   and classic preedit run once per user action, with no per-frame work to cut. Next lead if
   paint matters: one pango layout per row with color attributes instead of one per style run.
2. Shared commits are on branch `windows`: 10 cherry-picks from `gtk`, 8 whole and the non-GNOME
   part of the clippy commit, and the TODO.md update. `cargo check --target x86_64-pc-windows-gnu
   --no-default-features` passes. `cargo test --locked -j2 --no-default-features` gives 132 passed,
   1 failed (`unc_paths_skip_filesystem_stat_calls`, also failing on `gtk`).
3. Publish a first Linux release asset. The `linux-gnome` release job exists but has not run yet:
   `publish` only runs on a version tag, needs the `TRAME_SIGNING_KEY` secret and every job green.
4. Small clean-ups found on the way:
   - `src/gnome/prefs/display.rs:81` and `:115` repeat the interface and font size steps that
     `src/preferences/sizes.rs:8-9` keeps private. Make them public and reuse them.
   - Clippy: `or_insert_with` at `src/gnome/panes/mod.rs:128` (use `or_default()`), and
     `package.homepage` in `Cargo.toml:10` repeats `package.repository`.
   - `src/gnome/prefs` and `src/gnome/sidebar` hold 11 code files each; split them into
     sub-folders.

## Known gaps

These were found during the headless test runs and left as they are for now:

- Curly underline still differs slightly from Ptyxis. Emoji are drawn smaller than in Ptyxis.
- Tab drag between two GNOME windows, and dragging a tab out to a new window, are not tested
  (Xvfb has no window manager). Nothing is tested on Wayland.
- Escape over the sidebar add button does not cancel a drag under Xvfb.
- Shift+F10 is always taken by trame.
- macOS bash and bash older than 4.4 get no prompt marks.
- Popover paddings do not follow the display scale.
- Test runs on Windows and macOS still write to the real state folders.
- Pre-existing test failures: `language_write_relabels_the_desk`,
  `unc_paths_skip_filesystem_stat_calls`.
