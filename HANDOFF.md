# adamite-greeter: handoff

Status on 2026-12-13: requirements only. No code exists yet.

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
| **adamite-greeter** | **about 1.5 MB (estimate)** | Has to be written |

The main target without a keyboard is the 2023 ASUS ROG Ally. It must also work on an ordinary
laptop with a keyboard, including one with NVIDIA graphics.

## Decisions

- **greetd** starts sessions and talks to PAM. The greeter never runs as root and never checks a
  password itself.
- **Python with GTK 4 and libadwaita.** The image already has all three, so they add nothing
  (checked: GTK 4.24.2, libadwaita 1.10.0, python3-gobject-base 3.58.1). Reconsider Rust only if
  startup is measurably too slow on the Ally.
- **Cage** shows the window full screen (checked: 0.3.1 is in Fedora 45).
- **No Qt.** Adamite's experimental image fails to build if a Qt package gets in.
- **The touch keyboard is part of the window.** It only types into the greeter's own fields, so
  neither `ibus` nor a separate keyboard app is needed.
- **No dependencies beyond these** without a reason written down here.

## First version

### Must have

1. **Users:** list the people who can log in, and select the last one used. Leave out system accounts.
2. **Password:** a box with a show/hide button, submitted with Enter or a button.
3. **Sessions:** read `/usr/share/wayland-sessions/*.desktop`. Skip entries with `Hidden=true` or
   `NoDisplay=true`, or whose `TryExec` is missing. Remember the last choice for each user.
   Hyprland is the default.
4. **Touch keyboard:** letters, shift, digits and symbols, backspace and Enter. It must be able to
   type every printable ASCII character, with keys big enough for a 7-inch 1080p screen. It opens
   when a field is tapped, and can be opened and closed by hand.
5. **Power:** restart and shut down, with a confirmation. No extra rights beyond what logind and
   polkit already give the greeter's user.
6. **Messages:** show what PAM sends, including wrong password, expired password and locked account.
   After a failure, clear the password and let the user try again.
7. **Physical keyboard:** everything works with Tab, arrow keys, Enter and Escape.
8. **Look:** dark, with Adamite's turquoise. Readable at 1080p on 7 inches and on a 4K monitor.

### Should have

- The clock and the battery level.
- The current keyboard layout, and a way to change it.
- Names on every control, so a screen reader could use them.

### Second version

- Fingerprint login (see below).
- Moving around with a game controller.

### Left out on purpose

Themes, wallpaper syncing, plugins, X11 sessions, remote login and automatic login.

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
  expired password asks for the old one and then the new one twice.
- Answer `info` and `error` messages without a response, after showing them.
- After an `auth_error`, start a new session before trying again.
- Never block the window while waiting for greetd.
- Read exactly the announced number of bytes, since a reply can arrive in pieces. Refuse absurd lengths.
- Parse `Exec` as the Desktop Entry specification says and pass it as a list. Never run it through
  a shell with user input in it.
- Set `XDG_SESSION_TYPE=wayland`, plus `XDG_CURRENT_DESKTOP` and `XDG_SESSION_DESKTOP` based on the
  session file.

Sessions in the image today (checked):

| Name | Exec | DesktopNames |
|---|---|---|
| Hyprland | `/usr/bin/start-hyprland` | `Hyprland` |
| labwc | `labwc` | `labwc;wlroots` |
| Niri | `niri-session` | `niri` |

## Security

- Run as the unprivileged `greetd` user. Ship no setuid file, polkit rule or root helper.
- Never log, save or print a password or a PAM response, including in debug mode and crash reports.
- Clear the password field as soon as it's sent.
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
  `cage -s -- adamite-greeter`, as user `greetd` on virtual terminal 1. `-s` lets the user switch to
  a text login.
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

1. **Protocol:** automated tests against a fake greetd socket, covering split replies, several
   questions, an expired password, errors and a closed connection.
2. **Parsing:** automated tests for session files and for missing or damaged state files.
3. **By hand, no logout needed:** Fedora's `greetd-fakegreet` package.
4. **In a VM** installed from the Adamite ISO, with Secure Boot and SELinux enforcing:
   - log in to Hyprland, labwc and Niri
   - the last user and session are remembered after a restart
   - the keyring is unlocked after login
   - log in using only a simulated touchscreen
   - a wrong password, then the right one
   - no failed services and no new SELinux denials
   - if the greeter crashes, there's still a way to log in
5. **On real hardware:** the 2023 ROG Ally and a laptop with NVIDIA graphics. Measure the time from
   greetd starting to a usable window.

## Open questions

- **Recovery without a keyboard:** greetd can restart the greeter, and a text login is the fallback,
  but neither helps on an Ally if the window never opens. What should happen then?
- **Scaling:** how should the window pick its size on a 7-inch screen and on a 4K monitor under Cage?
- **Several monitors:** Cage stretches the window across all of them by default, and `-m last` uses
  only the last one connected. Is that enough?
- **Keyboard layouts:** where should the greeter read the system layout from, and should the touch
  keyboard follow it?
- **License:** not chosen yet.

Outside this project, but needed for the Ally: the disk passphrase and the one-time Secure Boot key
step both come before the login window, and will probably need a USB keyboard for now.
