#!/bin/bash
# Installs the helper that reads the trackpad's fingers for Moody. The .deb brings it; with the
# .tar.gz, or a Moody you built yourself, "Set up…" in Moody runs this, or you do, once:
#
#   sudo ./install.sh                 Moody asks for your password the first time you play the
#                                     trackpad, each time you start Moody
#   sudo ./install.sh --no-password   it never asks: any program you run can start the helper too
#   sudo ./install.sh --remove        takes both files away again
#
# It writes two files, and nothing else:
#   /usr/local/lib/moody/moody-trackpad                    the helper
#   /usr/share/polkit-1/actions/moody.trackpad.policy      who may start it
#
# The helper reads fingers only while it holds the trackpad from everything else, so the pointer
# stands still for as long: nothing can use it to watch you unnoticed.
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
helper=/usr/local/lib/moody/moody-trackpad
policy=/usr/share/polkit-1/actions/moody.trackpad.policy

allow=auth_self
remove=
play=
case "${1:-}" in
"") ;;
--no-password) allow=yes ;;
--remove) remove=1 ;;
# Moody runs it like this, through pkexec: it goes on as the helper, which Moody listens to, so
# that one password does for both. A choice of --no-password made before stays.
--then-play)
    play=1
    if grep -qs '<allow_active>yes<' "$policy"; then allow=yes; fi
    ;;
*) sed -n '2,15s/^# \{0,1\}//p' "${BASH_SOURCE[0]}" >&2; exit 2 ;;
esac

# Moody reads the reason from standard output, a line of the helper's.
fail() {
    if [ -n "$play" ]; then echo "trouble $1"; else echo "$1" >&2; fi
    exit 1
}

[ "$(id -u)" = 0 ] || fail "This writes to /usr: run it with sudo."

if [ -n "$remove" ]; then
    rm -f "$helper" "$policy"
    rmdir --ignore-fail-on-non-empty "$(dirname "$helper")" 2>/dev/null || true
    echo "Moody's trackpad helper is gone."
    exit
fi

# Beside this script in the .tar.gz; where cargo builds it in the source.
for built in "$here/moody-trackpad" "$here/../../../target/release/moody-trackpad"; do
    [ -f "$built" ] && break
done
[ -f "$built" ] || fail "there is no helper to install; in Moody's source, first: cargo build --release -p moody-trackpad"

install -Dm755 -o root -g root "$built" "$helper"
sed -e "s|@HELPER@|$helper|" -e "s|@ALLOW@|$allow|" "$here/moody.trackpad.policy" |
    install -Dm644 -o root -g root /dev/stdin "$policy"
if [ -n "$play" ]; then exec "$helper"; fi
echo "Installed. In Moody: the Editor's Trackpad button, on a MIDI item."
