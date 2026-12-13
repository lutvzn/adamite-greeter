# AGENTS.md

adamite-greeter is a graphical, touch-friendly login window for Adamite. It runs on greetd, inside the
phoc compositor, with Stevia as the touch keyboard for now. It is written in Rust with GTK 4 and
libadwaita (gtk4-rs bindings).

Read [HANDOFF.md](HANDOFF.md) before starting work. It holds the full requirements, the checked facts
and the open questions. This file is the short list of rules. If a decision changes, update both.

Adamite has no Rust, so build in the container: see "Building" in HANDOFF.md. Run `cargo fmt --check`,
`cargo clippy --all-targets -- -D warnings` and `cargo test` before calling a change done, and look at
interface changes with `./try.sh`.

## Screens

The same window has to work on every screen size in this range, always 16:9. These are the two ends:

| Screen | Resolution | Density | Input |
|---|---|---|---|
| 7-inch touchscreen (2023 ROG Ally) | 1920×1080 | about 315 PPI | Touch, no keyboard |
| 27-inch monitor | 3840×2160 | about 163 PPI | Keyboard and mouse |

- The small screen is the denser one. Never pick sizes from the resolution alone: something sized
  well in pixels on the monitor is about half as big on the 7-inch screen.
- Everything, including the open touch keyboard, must fit on the 7-inch screen without covering the
  focused field. Keys and buttons must be easy to hit with a finger.
- On the 27-inch monitor, keep the content at a sensible width instead of stretching it.
- Use layouts that adapt, not fixed positions or one layout per device.
- Make every control touch-friendly at every size. Nothing may depend on hover, right-click or a
  physical keyboard.
- Check every interface change at both ends of the range and at a laptop size in between, with touch
  only and with keyboard only.
- phoc picks the scale from the screen size: 2 at 7 inches, 1 at 27 inches. Don't hard-code a scale in
  the greeter.

## Scope

- Build the "Must have" list in HANDOFF.md first. Fingerprint login and controller navigation belong
  to the second version.
- Don't add themes, wallpaper syncing, plugins, X11 sessions, remote login or automatic login.
- No Qt. No new dependency, crates included, without a reason written in HANDOFF.md.
- Don't write a touch keyboard, and don't use `ibus` or Maliit. Stevia does this job for now.

## phoc and Stevia

- Use phoc. Stevia's keyboard doesn't appear under labwc, and Cage lacks the protocols it needs.
- Maximize the window, never make it full screen. Only a maximized window shrinks to make room for the
  keyboard.
- Stevia may be replaced later. Use normal GTK text fields, and keep anything specific to Stevia in
  one place.
- Below the top bar, no control may take the focus when pressed (`set_focus_on_click(false)`). It would
  close the keyboard and move the layout under the finger.
- The greeter must still work with a physical keyboard if Stevia is missing or crashes.
- phoc needs the `mutter-common` package, or it crashes.

## Security

- The greeter runs as the unprivileged `greetd` user and never checks passwords itself. Ship no
  setuid file, polkit rule or root helper.
- Never log, save or print a password or PAM response, including in debug output and crash reports.
  Clear the password field as soon as it's sent.
- Turn off Stevia's word completion, and never start it with debug logging.
- Nothing on the login screen may open a terminal or another program.
- Treat usernames, session files and the state file as untrusted. Damaged state means default
  settings, not a crash.
- Write the state file atomically, readable only by `greetd`.
- Don't reveal whether an account exists beyond what the user list shows.
- Don't ship an SELinux policy change without showing that it's needed.

## greetd and sessions

- Never block the GTK main loop while waiting for greetd.
- PAM can send any number of messages in any order. Never assume a single password question.
- Show `info` and `error` messages, then answer them without a response.
- After an `auth_error`, start a new session before trying again.
- Messages are a 32-bit native-endian length, then UTF-8 JSON. Replies can arrive in pieces, so read
  exactly the announced length, and refuse absurd lengths.
- Parse `Exec` as the Desktop Entry specification says and quote every argument, because greetd runs the
  command with `sh -c`.
- The session starts only after the greeter exits.

## Interface

- Everything must work with touch alone, and with Tab, arrow keys, Enter and Escape alone.
- Dark, with Adamite's turquoise.
- Give every control an accessible name.

## Tests

- Protocol changes need automated tests against a fake greetd socket: split replies, several
  questions, an expired password, errors and a closed connection.
- Parsing changes need tests for session files and for missing or damaged state files.
- To try the window without logging out, use `./try.sh`.
- VM and hardware tests are listed in HANDOFF.md. Say which ones you did not run.
