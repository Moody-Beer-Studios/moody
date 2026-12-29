#!/bin/bash
# Installs the helper that reads the trackpad's fingers for Moody. The .deb brings it; with the
# .tar.gz, or a Moody you built yourself, run this once:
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
case "${1:-}" in
"") ;;
--no-password) allow=yes ;;
--remove) remove=1 ;;
*) sed -n '2,15s/^# \{0,1\}//p' "${BASH_SOURCE[0]}" >&2; exit 2 ;;
esac

if [ "$(id -u)" != 0 ]; then
    echo "This writes to /usr: run it with sudo." >&2
    exit 1
fi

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
if [ ! -f "$built" ]; then
    echo "There is no helper to install. In Moody's source, build it first (without sudo):" >&2
    echo "  cargo build --release -p moody-trackpad" >&2
    exit 1
fi

install -Dm755 -o root -g root "$built" "$helper"
sed -e "s|@HELPER@|$helper|" -e "s|@ALLOW@|$allow|" "$here/moody.trackpad.policy" |
    install -Dm644 -o root -g root /dev/stdin "$policy"
echo "Installed. In Moody: the Editor's Trackpad button, on a MIDI item."
