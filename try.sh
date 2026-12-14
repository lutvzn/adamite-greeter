#!/bin/sh
# Builds the greeter and opens it in a window, with Cage and greetd in a container.
# Everyone's password is "password", except for "guest", who has none. The sessions aren't installed
# there, so after a login the greeter comes back with that user in the middle. Ctrl+C stops it.
# The battery and Wi-Fi are pretend: with the real system bus, the power button would be real too.
set -e
cd "$(dirname "$0")"
podman build -t adamite-greeter-dev -f Containerfile.dev .
# The security options only let GTK sandbox its image loaders inside the container.
podman run --rm --init --tz=local \
    --security-opt label=disable --security-opt seccomp=unconfined --security-opt unmask=ALL \
    -v "$PWD:/w" -w /w -v adamite-greeter-cargo:/root/.cargo \
    -v "$XDG_RUNTIME_DIR/$WAYLAND_DISPLAY:/run/desktop" \
    -v /usr/share/wayland-sessions:/usr/share/wayland-sessions:ro \
    adamite-greeter-dev sh -c '
        cargo build --release
        install -m755 target/release/adamite-greeter data/adamite-greeter-session /usr/bin/
        mkdir -p /run/dbus
        dbus-daemon --system --fork
        python3 pretend-status.py &
        exec greetd'
