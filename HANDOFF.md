# adamite-greeter: handoff

Status on 2026-12-13: the "Must have" list is built and works in a container with real greetd, PAM,
phoc and Stevia. It hasn't run in a VM or on real hardware yet. See "Tests it has to pass".

adamite-greeter is a graphical, touch-friendly login window for [Adamite](https://github.com/lutvzn/adamite).
It runs on [greetd](https://git.sr.ht/~kennylevinsen/greetd), which does the actual logging in.

Facts marked **(checked)** were confirmed on 2026-12-13 in Adamite's experimental image, which is
built on Fedora bootc 45. Everything else is a decision or still needs testing.

## Why build it

| Option | Added size | Problem |
|---|---|---|
| tuigreet | 4 MB | Text only, needs a keyboard |
| GDM, cut down | about 97 MB with `ibus` | Large, and needs packages removed by force |
| Noctalia Greeter | about 6 MB | No on-screen keyboard |
| phrog | 414 MiB (normal install) | Deprecated |
| **adamite-greeter** | **about 5 MiB for phoc and Stevia (checked), plus the greeter** | Has to be written |

The main target without a keyboard is the 2023 ASUS ROG Ally. It must also work on an ordinary
laptop with a keyboard, including one with NVIDIA graphics. Screens range from 7-inch 1080p
touchscreens to 27-inch 4K monitors, all 16:9.

## Decisions

- **greetd** starts sessions and talks to PAM. The greeter never runs as root and never checks a
  password itself.
- **Rust with GTK 4 and libadwaita**, through the gtk4-rs bindings. The image already has both
  libraries (checked: GTK 4.24.2, libadwaita 1.10.0), so only the compiled greeter adds size.
- **phoc** is the compositor (checked: 0.57.0 is in Fedora 45). Cage, labwc and GNOME Kiosk were
  ruled out because Stevia can't show its keyboard on them. See "phoc and Stevia" below.
- **No Qt.** Adamite's experimental image fails to build if a Qt package gets in.
- **Stevia is the touch keyboard for now** (checked: 0.57.0 is in Fedora 45), until there's a better
  alternative. It's a separate program, so keep the greeter independent of it: use normal GTK text
  fields, and keep anything specific to Stevia in one place. `ibus` isn't needed.
- **No dependencies beyond these** without a reason written down here. The only other crate is
  `serde_json`, because greetd's messages are JSON. The state file uses it too.

## First version

### Must have

1. **Users:** a carousel of the people who can log in, with the last one used in the middle and faint
   neighbours on both sides. Swipe, tap or use the arrow keys to change user. Everyone has a round
   picture with the first letter of their username. Leave out system accounts.
2. **Password:** a box with the question and a show/hide button inside it, submitted with Enter or a
   button. PAM accepts a user without a password before anything is asked. They still have to press
   "Log in", or choosing them would log them in.
3. **Sessions:** read `/usr/share/wayland-sessions/*.desktop`. Skip entries with `Hidden=true` or
   `NoDisplay=true`, or whose `TryExec` is missing. Remember the last choice for each user.
   Hyprland is the default. The list is in the top left and shows each desktop's logo. Session files
   don't name one, so the logos are built in, chosen by `DesktopNames`. Others get a plain screen icon.
4. **Touch keyboard:** provided by Stevia. It opens when a field is tapped, and can be opened and
   closed by hand. It must be able to type every printable ASCII character, with keys big enough for
   a 7-inch 1080p screen. The window must stay usable in the space left above it.
5. **Power:** one button opens an overlay with power off, restart, sleep and cancel. Choosing one acts
   at once, so cancel has the focus first. No extra rights beyond what logind and polkit already give
   the greeter's user.
6. **Messages:** show what PAM sends, including wrong password, expired password and locked account.
   After a failure, clear the password and let the user try again.
7. **Physical keyboard:** everything works with Tab, arrow keys, Enter and Escape.
8. **Look:** dark, with Adamite's turquoise. Readable and touch-friendly at every size from a 7-inch
   1080p screen to a 27-inch 4K monitor.
9. **Clock:** the time, large, in the top center, with the date below it. 24 hours, in the system's
   time zone.

### Should have

- The battery level.
- The current keyboard layout, and a way to change it.
- Names on every control, so a screen reader could use them.

### Second version

- Fingerprint login (see below).
- Moving around with a game controller.

### Left out on purpose

Themes, wallpaper syncing, plugins, X11 sessions, remote login and automatic login.

## phoc and Stevia

Tested on 2026-12-13 with a GTK 4 password field on a simulated 1080p screen at scale 2, in a container:

- Under phoc, the keyboard opens by itself when the field has focus (checked).
- Under labwc, Stevia runs but its keyboard never appears (checked). labwc doesn't offer phoc's own
  `zphoc_device_state_v1` protocol, which is the likely reason.
- **Maximize the window, don't make it full screen.** A maximized window shrinks to make room for the
  keyboard. A full-screen one doesn't, so the keyboard covers its lower part (checked).
- **Install `mutter-common` as well** (35 KB). phoc crashes without its settings schema, and Fedora's
  package doesn't pull it in (checked).
- Stevia needs a session D-Bus. It can be opened and closed through `sm.puri.OSK0` on that bus.
- Stevia only opens by itself with `screen-keyboard-enabled` turned on in
  `org.gnome.desktop.a11y.applications` (checked in its source). The launcher does that.
- **With a physical keyboard attached, Stevia doesn't open by itself.** Any input device with A, Enter
  and Space counts as one (checked in phoc's source), and a handheld's extra buttons may be such a
  device. So the greeter asks for the keyboard when a finger touches the password box, and the button
  in the top right opens it too. From Stevia's source both work with a keyboard attached, but neither
  has been tried that way yet.
- Stevia's US layout contains every printable ASCII character (checked in its layout file).
- phoc picks the scale from the screen size unless `phoc.ini` sets one. Its formula gives 2 for a
  7-inch 1080p screen and 1 for a 27-inch 4K monitor (checked in its source), if the screen reports
  its real size. The layout and the keyboard work at both.
- If a text field gets the focus within 2 seconds of Stevia starting, its keyboard may never slide in,
  though it says it's visible (checked). Its first hide isn't finished yet, so it takes itself for
  fully open. The launcher therefore waits 2 seconds before opening the greeter. Closing and
  opening it with the button also gets it back.
- Don't use `adw::Breakpoint` for layouts that change when the keyboard opens. It drops the focus, which
  closes the keyboard again (checked).
- Pressing something that takes the focus from the password box closes the keyboard, and the layout
  moves before the finger is lifted. Controls below the top bar must not take the focus when pressed.
- Typing on the keyboard by clicking works, with capitals, digits and symbols (checked).

Not tested yet: real touch input and real graphics hardware.

## Talking to greetd

From greetd-ipc(7) (checked):

- The socket path is in `GREETD_SOCK`.
- Each message is a 32-bit length in native byte order, then UTF-8 JSON.
- Requests: `create_session` (username), `post_auth_message_response` (optional response),
  `start_session` (cmd, env), `cancel_session`.
- Responses: `success`, `error` (`auth_error` or `error`) and `auth_message` (`visible`, `secret`,
  `info` or `error`).
- The session starts only after the greeter exits.

Rules for the code:

- **Don't assume one password question.** PAM can send any number of messages, in any order. An
  expired password can ask for the old one and then the new one twice. greetd 0.10.3 doesn't get that
  far, though: it never calls PAM's password change, so the login just fails with `NEW_AUTHTOK_REQD`
  (checked). The greeter tells the user to change the password from a text login.
- Answer `info` and `error` messages without a response, after showing them.
- After an `auth_error`, start a new session before trying again. greetd keeps the failed one until
  `cancel_session`, and refuses a new one until then (checked in its source).
- Never block the window while waiting for greetd.
- Read exactly the announced number of bytes, since a reply can arrive in pieces. Refuse absurd lengths.
- Parse `Exec` as the Desktop Entry specification says and pass it as a list. greetd joins that list
  with spaces and runs it with `sh -c` (checked in its source), so quote every argument.
- Set `XDG_SESSION_TYPE=wayland`, plus `XDG_CURRENT_DESKTOP` and `XDG_SESSION_DESKTOP` based on the
  session file.

Sessions in the image today (checked):

| Name | Exec | DesktopNames |
|---|---|---|
| Hyprland | `/usr/bin/start-hyprland` | `Hyprland` |
| labwc | `labwc` | `labwc;wlroots` |
| Niri | `niri-session` | `niri` |

## Building

Adamite has no Rust, so everything runs in a container described by `Containerfile.dev`.

- `./try.sh` builds the greeter and opens it in a window with phoc, Stevia and greetd, all in a
  container. Its users are in `Containerfile.dev`. Everyone's password is `password`, except for
  `guest`, who has none. It doesn't use `greetd-fakegreet`, which only accepts one user.
- To check a change:

```sh
podman build -t adamite-greeter-dev -f Containerfile.dev .
podman run --rm --security-opt label=disable -v "$PWD:/w" -w /w \
    -v adamite-greeter-cargo:/root/.cargo adamite-greeter-dev \
    sh -c 'cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test'
```

To install: `target/release/adamite-greeter` and `data/adamite-greeter-session` go in `/usr/bin`.

| File | Job |
|---|---|
| `src/ui.rs` | The window, and the conversation with greetd |
| `src/greetd.rs` | greetd's protocol |
| `src/sessions.rs`, `src/users.rs` | What can be chosen |
| `src/state.rs` | The last choices, in `~greetd/.local/share/adamite-greeter/state.json` |
| `data/adamite-greeter-session` | Starts Stevia, then the greeter |
| `data/desktops/` | Desktop logos, built into the program. `SOURCES.md` has their licenses |

## Security

- Run as the unprivileged `greetd` user. Ship no setuid file, polkit rule or root helper.
- Never log, save or print a password or a PAM response, including in debug mode and crash reports.
- Clear the password field as soon as it's sent.
- Passwords pass through Stevia, which is a separate process. Turn off its word completion, and never
  start it with debug logging.
- Nobody may reach a terminal, another program or phoc's window shortcuts from the login screen.
  Switching to a text login is the only exception. Run phoc with `--no-xwayland`.
- Treat usernames, session files and the saved state as untrusted. A damaged state file must mean
  default settings, not a crash.
- Write the state file atomically, readable only by the `greetd` user.
- Don't reveal whether an account exists beyond what the user list shows.
- SELinux stays enforcing. Don't ship a policy change without showing that it's needed.

## Fitting into Adamite

- greetd's account on Fedora is `greetd`, with its home in `/var/lib/greetd` (checked).
- The image empties `/var` as its last build step, so the state folder needs a `tmpfiles.d` entry.
  tuigreet used `d /var/lib/greetd 0750 greetd greetd -`.
- greetd's configuration is `/etc/greetd/config.toml`. The command will be roughly
  `phoc --no-xwayland -E adamite-greeter-session`, as user `greetd` on virtual terminal 1. That
  script starts Stevia, then the greeter, and ends when the greeter does. phoc exits along with the
  program given to `-E` (checked).
- Switching to a text login with Ctrl+Alt+F2 has to be tested under phoc.
- `/etc/pam.d/greetd` on Fedora already calls `pam_oo7`, which unlocks the keyring with the login
  password (checked). greetd with tuigreet worked in the VM with the keyring, SELinux and all three
  desktops.
- `greetd-selinux` has to be installed along with greetd.
- Packaging comes later: a signed RPM from [adamite-pkgs](https://github.com/lutvzn/adamite-pkgs),
  built from a pinned release.
- The image isn't switched to this greeter until it passes the tests below.

## Fingerprint login (second version)

- It needs `fprintd`, `fprintd-pam` and a PAM setup, about 2 MB.
- greetd has one PAM setup and handles one attempt at a time, so a fingerprint and a password can't
  be checked side by side the way GDM does it.
- Idea to test: start with the fingerprint, and when the user taps the password box, cancel and
  start a password login. This needs a PAM setup where the greeter can choose the method, and a
  quick cancel while `pam_fprintd` is waiting. Neither has been tried.
- A fingerprint carries no password, so the keyring stays locked after such a login.
- The 2023 ROG Ally ships with one of two sensors:

| Sensor | USB ID | State with libfprint 1.94.100 |
|---|---|---|
| EgisTec | `1c7a:0588` | Supported, but reports differ. [One owner](https://gitlab.freedesktop.org/libfprint/libfprint/-/merge_requests/545) has it working, [another](https://gitlab.freedesktop.org/libfprint/libfprint/-/issues/909) can enroll but nothing is saved |
| FocalTech | `2808:a753` | Not supported |

To find out which one a device has: `lsusb | grep -iE '1c7a|2808'`.

## Tests it has to pass

1 and 2 pass. 3 works. In a container with real greetd and PAM these also worked: a wrong password and
then the right one, an expired password, picking another user, logging in with only the touch keyboard
(by clicking), logging in with Stevia killed, and remembering the last user and session. 4 and 5 are
still to do.

1. **Protocol:** automated tests against a fake greetd socket, covering split replies, several
   questions, an expired password, errors and a closed connection.
2. **Parsing:** automated tests for session files and for missing or damaged state files.
3. **By hand, no logout needed:** `./try.sh`.
4. **In a VM** installed from the Adamite ISO, with Secure Boot and SELinux enforcing:
   - log in to Hyprland, labwc and Niri
   - the last user and session are remembered after a restart
   - the keyring is unlocked after login
   - log in using only a simulated touchscreen, with a password that has capitals, digits and symbols
   - if Stevia crashes or doesn't start, a physical keyboard still works
   - no shortcut opens a terminal or another program, and switching to a text login works
   - a wrong password, then the right one
   - no failed services and no new SELinux denials
   - if the greeter crashes, there's still a way to log in
5. **On real hardware:** the 2023 ROG Ally and a laptop with NVIDIA graphics. Measure the time from
   greetd starting to a usable window.

## Open questions

- **Recovery without a keyboard:** greetd can restart the greeter, and a text login is the fallback,
  but neither helps on an Ally if the window never opens. What should happen then?
- **Keyboard on the Ally:** do its buttons count as a physical keyboard? Then the touch keyboard only
  opens after a tap on the password box, not at startup.
- **Scaling:** does the Ally's screen report its real size, so that phoc picks scale 2?
- **Several monitors:** which one do phoc and Stevia use, and is that the right one?
- **Keyboard layouts:** where should the greeter read the system layout from, and how does
  Stevia get the same one?
- **Long-term keyboard:** what replaces Stevia, if anything?
- **License:** not chosen yet.

Outside this project, but needed for the Ally: the disk passphrase and the one-time Secure Boot key
step both come before the login window, and will probably need a USB keyboard for now.
