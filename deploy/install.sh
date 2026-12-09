#!/bin/sh
# Turn a Raspberry Pi OS Lite (64-bit, Debian 13 "Trixie") system into Ritititi.
#
# Run on the Pi as the normal login user, from a copy of this directory with the cross-compiled
# `ritititi` binary next to this script. `make install` on the Mac copies both and runs it.
#
# Safe to run again: every step checks first and changes only what is missing. Root steps use
# sudo and are skipped when already done. It never restarts a running Soloist.
#
# A new system needs two passes, because the speaker can only be paired once the audio stack runs:
#   1. install.sh  -> packages, settings, Soloist, API key; then `sudo reboot`
#   2. pair the speaker with bluetoothctl (the script prints how), then install.sh again
#      -> writes config.toml for the paired speaker and starts the daemon
#
# Optional LED panel: if a `ritititi-display` binary lies next to this script (`make install
# WITH_DISPLAY=1`), the cover display is installed as well. Without it that part is skipped.
#
# Environment: DEVICE_NAME (default "Ritititi"; used when soloist.env is created),
#              SPEAKER=AA:BB:CC:DD:EE:FF (choose among several paired speakers).
set -eu

HERE=$(cd "$(dirname "$0")" && pwd)
ME=$(id -un)
CONFIG_DIR=$HOME/.config/ritititi
SHARE_BIN=$HOME/.local/share/ritititi/bin
UNIT_DIR=$HOME/.config/systemd/user

step() { printf '\n== %s\n' "$*"; }
die() { echo "install.sh: $*" >&2; exit 1; }
# install_file MODE SOURCE DEST: copy if different; succeeds only if DEST changed.
install_file() {
    if cmp -s "$2" "$3"; then return 1; fi
    install -D -m "$1" "$2" "$3.new" && mv "$3.new" "$3"
    echo "installed $3"
}

[ "$(id -u)" -ne 0 ] || die "run as the normal login user, not as root"
reboot_needed=no

# ---------------------------------------------------------------- root steps
step "System packages and settings"

missing=""
for package in pipewire wireplumber libspa-0.2-bluetooth libatomic1 curl; do
    dpkg-query -W -f='${Status}' "$package" 2>/dev/null | grep -q "ok installed" || missing="$missing $package"
done
if [ -n "$missing" ]; then
    echo "installing:$missing"
    sudo apt-get update
    # shellcheck disable=SC2086
    sudo apt-get install -y $missing
    reboot_needed=yes
fi

# Realtime priority for PipeWire.
if ! id -nG "$ME" | tr ' ' '\n' | grep -qx pipewire; then
    sudo usermod -aG pipewire "$ME"
    reboot_needed=yes
fi

# User services must run with nobody logged in.
if [ "$(loginctl show-user "$ME" -p Linger --value 2>/dev/null)" != yes ]; then
    sudo loginctl enable-linger "$ME"
fi

# Wi-Fi power save off: Wi-Fi and Bluetooth share one 2.4 GHz radio.
wifi=$(nmcli -t -f NAME,TYPE connection show --active | sed -n 's/:802-11-wireless$//p' | head -n 1)
if [ -n "$wifi" ] && [ "$(nmcli -g 802-11-wireless.powersave connection show "$wifi")" != disable ]; then
    sudo nmcli connection modify "$wifi" 802-11-wireless.powersave 2
    reboot_needed=yes
fi

# The stock image soft-blocks Bluetooth.
for rfkill in /sys/class/rfkill/rfkill*; do
    if [ "$(cat "$rfkill/type")" = bluetooth ] && [ "$(cat "$rfkill/soft")" = 1 ]; then
        sudo rfkill unblock bluetooth
        break
    fi
done
echo "ok"

# ---------------------------------------------------------------- audio stack
step "WirePlumber configuration"
# Headless Bluetooth source, SBC only, safe first-play volume. Read at WirePlumber start.
if install_file 644 "$HERE/wireplumber/50-ritititi.conf" "$HOME/.config/wireplumber/wireplumber.conf.d/50-ritititi.conf"; then
    reboot_needed=yes
fi
# `disable` does not stick for this unit; `mask` does.
systemctl --user mask --now filter-chain.service >/dev/null 2>&1 || true
echo "ok"

# ---------------------------------------------------------------- Soloist
step "Spotify Soloist"
mkdir -p "$SHARE_BIN" "$CONFIG_DIR"
install_file 755 "$HERE/soloist-update.sh" "$SHARE_BIN/soloist-update.sh" || true
if [ ! -x "$SHARE_BIN/soloist" ]; then
    "$SHARE_BIN/soloist-update.sh"
fi
"$SHARE_BIN/soloist" --version

# Device name and API key. Soloist only takes the key on its command line; the unit reads it from here.
if [ ! -s "$CONFIG_DIR/soloist.env" ]; then
    [ -t 0 ] || die "no API key stored yet and no terminal to ask on; run this in an SSH session"
    echo "Generate a key at https://developer.spotify.com/dashboard/soloist (needs Spotify Premium)."
    printf 'Soloist API key (input is not shown): '
    trap 'stty echo' EXIT INT TERM
    stty -echo
    read -r key
    stty echo
    trap - EXIT INT TERM
    echo
    [ -n "$key" ] || die "empty key"
    (umask 077 && printf 'DEVICE_NAME=%s\nSOLOIST_API_KEY=%s\n' "${DEVICE_NAME:-Ritititi}" "$key" >"$CONFIG_DIR/soloist.env")
    unset key
    echo "wrote $CONFIG_DIR/soloist.env"
fi
chmod 600 "$CONFIG_DIR/soloist.env"

# ---------------------------------------------------------------- daemon
step "Ritititi daemon"
daemon_changed=no
if [ -f "$HERE/ritititi" ]; then
    if install_file 755 "$HERE/ritititi" "$HOME/.local/bin/ritititi"; then daemon_changed=yes; fi
elif [ ! -x "$HOME/.local/bin/ritititi" ]; then
    die "no ritititi binary next to install.sh; use 'make install' on the Mac"
fi

if [ ! -s "$CONFIG_DIR/config.toml" ]; then
    paired=$(bluetoothctl devices Paired 2>/dev/null | awk '$1 == "Device" { print $2 }')
    address=${SPEAKER:-$paired}
    if [ "$(echo "$address" | wc -w)" -eq 1 ]; then
        # The name goes into a sed replacement and a TOML string: keep it to harmless characters.
        name=$(bluetoothctl devices Paired | awk -v a="$address" '$2 == a { $1 = $2 = ""; sub(/^ +/, ""); print }' |
            tr -c 'A-Za-z0-9 ._+()\n-' '_')
        sed -e "s/AA:BB:CC:DD:EE:FF/$address/" -e "s/Kitchen speaker/${name:-Speaker}/" \
            "$HERE/config.example.toml" >"$CONFIG_DIR/config.toml"
        echo "wrote $CONFIG_DIR/config.toml for ${name:-speaker} ($address)"
        # Trusted, so a speaker that reconnects by itself on power-on is accepted.
        bluetoothctl trust "$address" >/dev/null 2>&1 || true
    elif [ -z "$address" ]; then
        echo "No paired speaker yet, so no config.toml and the daemon stays off for now."
    else
        echo "Several paired speakers; run again with SPEAKER=<address> set to one of:"
        bluetoothctl devices Paired
    fi
fi

# ---------------------------------------------------------------- units
step "systemd user units"
for unit in soloist.service ritititi.service soloist-update.service soloist-update.timer; do
    install_file 644 "$HERE/systemd/$unit" "$UNIT_DIR/$unit" || true
done
systemctl --user daemon-reload
# Starts what is not running; leaves a running Soloist (and the music) alone.
systemctl --user enable --now soloist.service soloist-update.timer
if [ -s "$CONFIG_DIR/config.toml" ]; then
    systemctl --user enable --now ritititi.service
    # Restarting the daemon does not interrupt playback.
    if [ "$daemon_changed" = yes ]; then systemctl --user try-restart ritititi.service; fi
fi
systemctl --user --no-pager --plain --no-legend list-units soloist.service ritititi.service soloist-update.timer

# ---------------------------------------------------------------- LED panel (optional)
# The cover display: a 64x64 HUB75 panel on an Adafruit RGB Matrix Bonnet with the GPIO4-GPIO18
# wire. A root-owned system service, because the panel driver maps /dev/mem.
if [ -f "$HERE/ritititi-display" ]; then
    step "Cover display on the LED panel"
    # root_install MODE SOURCE DEST: like install_file, for root-owned destinations.
    root_install() {
        if sudo cmp -s "$2" "$3"; then return 1; fi
        sudo install -D -m "$1" "$2" "$3"
        echo "installed $3"
    }
    # The driver's hardware pulses use the same peripheral as the Pi's on-board sound and it
    # refuses to start while that module is loaded. Bluetooth audio does not need the module.
    # The blacklist is what keeps it out; dtparam=audio=off alone does not.
    blacklist=$(mktemp)
    echo "blacklist snd_bcm2835" >"$blacklist"
    root_install 644 "$blacklist" /etc/modprobe.d/blacklist-rgb-matrix.conf || true
    rm -f "$blacklist"
    if grep -q '^dtparam=audio=on$' /boot/firmware/config.txt; then
        sudo sed -i 's/^dtparam=audio=on$/dtparam=audio=off/' /boot/firmware/config.txt
        echo "set dtparam=audio=off in /boot/firmware/config.txt"
    fi
    display_changed=no
    if root_install 755 "$HERE/ritititi-display" /usr/local/bin/ritititi-display; then display_changed=yes; fi
    if root_install 644 "$HERE/systemd/ritititi-display.service" /etc/systemd/system/ritititi-display.service; then
        sudo systemctl daemon-reload
        display_changed=yes
    fi
    if lsmod | grep -q '^snd_bcm2835 '; then
        # Starting now would only fail; it starts at the next boot.
        sudo systemctl enable ritititi-display.service
        echo "the on-board sound module is still loaded: the display starts after the reboot"
        reboot_needed=yes
    else
        sudo systemctl enable --now ritititi-display.service
        if [ "$display_changed" = yes ]; then sudo systemctl try-restart ritititi-display.service; fi
    fi
    systemctl --no-pager --plain --no-legend list-units ritititi-display.service
fi

# ---------------------------------------------------------------- what is left
step "Next"
if [ "$reboot_needed" = yes ]; then
    echo "Reboot now so the changes take effect:  sudo reboot"
fi
if [ ! -s "$CONFIG_DIR/config.toml" ]; then
    cat <<'EOF'
Pair the speaker (after the reboot, if one is asked for above). Put it in pairing mode, then:
    bluetoothctl
      agent KeyboardDisplay
      default-agent
      scan on                (wait until the speaker shows up, about 10 s)
      pair  AA:BB:CC:DD:EE:FF
      trust AA:BB:CC:DD:EE:FF
      quit
Then run install.sh again; it writes config.toml for the paired speaker and starts the daemon.
EOF
elif [ "$reboot_needed" = no ]; then
    echo "Done. Pick \"${DEVICE_NAME:-Ritititi}\" in the Spotify app on the same Wi-Fi."
    echo "The first time, this also pairs Soloist with your Spotify account."
fi
