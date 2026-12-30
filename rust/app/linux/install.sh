#!/bin/sh
# Installs GreenAnt for you only. No admin rights needed. To remove it: ./install.sh --remove
set -eu
here=$(cd "$(dirname "$0")" && pwd)
bin="$HOME/.local/bin"; apps="$HOME/.local/share/applications"; icons="$HOME/.local/share/icons/hicolor/256x256/apps"
if [ "${1:-}" = "--remove" ]; then
  rm -f "$bin/greenant" "$apps/greenant.desktop" "$icons/greenant.png" "$HOME/.config/autostart/greenant.desktop"
  echo "Removed. Your settings are still in ~/.config/GreenAnt"; exit 0
fi
mkdir -p "$bin" "$apps" "$icons"
install -m 755 "$here/greenant" "$bin/greenant"; install -m 644 "$here/ant.png" "$icons/greenant.png"
printf '[Desktop Entry]\nType=Application\nName=GreenAnt Control Centre\nComment=Battery, performance and lights\nExec="%s/greenant"\nIcon=greenant\nTerminal=false\nCategories=System;Settings;\nStartupWMClass=greenant\n' "$bin" > "$apps/greenant.desktop"
echo "Installed. Open GreenAnt Control Centre from your apps."
