#!/bin/sh
# Install or update Spotify Soloist from Spotify's CDN. Soloist builds stop working 90 days after
# their build date (exit code 10), so this runs weekly and after boot (soloist-update.timer) and
# whenever soloist.service fails (OnFailure= in soloist.service). install.sh uses it for the first
# download. Decision D23 in docs/DECISIONS.md explains the choices.
#
#   soloist-update.sh [--force]    --force: download unconditionally and update even while music plays
#
# The binary must never be copied into the repository; it is only ever downloaded onto the Pi.
set -eu

URL=${SOLOIST_URL:-https://soloist-builds.spotifycdn.com/soloist_release_arm64.tar.gz}
DIR=${SOLOIST_DIR:-$HOME/.local/share/ritititi}
BIN=$DIR/bin/soloist
# Empty file whose modification time is the server's Last-Modified of the build we have.
STAMP=$DIR/soloist.stamp
UNIT=soloist.service

log() { echo "soloist-update: $*"; }
unit() { systemctl --user "$@" "$UNIT"; }
playing() { "$BIN" ctl now --json 2>/dev/null | grep -Eq '"status":"(playing|buffering)"'; }

was_active=no
was_failed=no
if unit is-active --quiet; then was_active=yes; fi
if unit is-failed --quiet; then was_failed=yes; fi

# No working Soloist (first install, or the unit failed, e.g. an expired build): there is no music
# to protect and the stamp says nothing about the binary on disk.
force=no
if [ "${1:-}" = "--force" ] || [ ! -x "$BIN" ] || [ "$was_failed" = yes ]; then force=yes; fi

if [ "$force" = no ] && playing; then
    log "music is playing, not checking now"
    exit 0
fi

# Work next to the target, not in /tmp: /tmp is RAM on the Pi, and a rename within one filesystem
# replaces the binary atomically.
mkdir -p "$DIR/bin"
tmp=$(mktemp -d "$DIR/update.XXXXXX")
trap 'rm -rf "$tmp"' EXIT

# Conditional request: with If-Modified-Since set to the date of the build we have, the server
# answers 304 and sends no body. (The CDN ignores If-None-Match, so the ETag is of no use.)
set -- --fail --location --silent --show-error --retry 5 --retry-delay 15 --retry-all-errors \
    --remote-time --output "$tmp/soloist.tar.gz"
if [ "$force" = no ] && [ -e "$STAMP" ]; then set -- "$@" --time-cond "$STAMP"; fi
curl "$@" "$URL"

if [ ! -s "$tmp/soloist.tar.gz" ]; then
    log "no new build on the server"
    exit 0
fi

# --remote-time gave the download the server's Last-Modified; remember it for the next check.
save_stamp() { : >"$STAMP" && touch -r "$tmp/soloist.tar.gz" "$STAMP"; }

tar -xzf "$tmp/soloist.tar.gz" -C "$tmp"
if ! new=$("$tmp/soloist" --version); then
    log "the downloaded build does not run; keeping the installed one"
    exit 1
fi
old=$("$BIN" --version 2>/dev/null || true)
if [ "$new" = "$old" ]; then
    log "already installed: $new"
    save_stamp
    exit 0
fi
if [ "$force" = no ] && playing; then
    log "music started during the download, installing next time"
    exit 0
fi

# Keep the previous binary as soloist.old (a hard link: no copy, survives the rename below).
if [ -e "$BIN" ]; then ln -f "$BIN" "$BIN.old"; fi
chmod 755 "$tmp/soloist"
mv "$tmp/soloist" "$BIN"
save_stamp
log "installed: $new"
log "previous: ${old:-none}"

# Restart only a service that was running or had failed; leave one that was stopped on purpose,
# and do nothing during the first install (install.sh starts the service afterwards).
if [ "$was_active" = no ] && [ "$was_failed" = no ]; then exit 0; fi
unit reset-failed 2>/dev/null || true
unit restart || true
sleep 15
if unit is-active --quiet; then
    log "$UNIT is running with the new build"
    exit 0
fi

log "$UNIT did not stay up with the new build"
if [ "$was_active" = yes ] && [ -e "$BIN.old" ]; then
    mv "$BIN.old" "$BIN"
    rm -f "$STAMP" # so the next run looks at the server's build again
    unit reset-failed 2>/dev/null || true
    unit restart || true
    log "rolled back to: $old"
fi
exit 1
