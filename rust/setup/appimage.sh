#!/bin/bash
# Makes the AppImage. Usage: setup/appimage.sh <program> <folder with Licences.txt, also for the result>
# With APPIMAGE_TOOLS=<folder> it uses tools that are already there instead of downloading them.
set -eu
app=$(realpath "$1"); out=$(realpath "$2"); cd "$(dirname "$0")/.."
name=cricket-island-rust
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT

# mksquashfs and the small program that starts an AppImage, as electron-builder uses them.
# The checksum is the one in its npm package (app-builder-lib 26.18.0, out/toolsets/linux.js).
tools=${APPIMAGE_TOOLS:-}
if [ -z "$tools" ]; then
  tools=$work/tools; mkdir "$tools"
  curl -fsSL --retry 3 -o "$work/tools.tar.gz" \
    https://github.com/electron-userland/electron-builder-binaries/releases/download/appimage@1.0.3/appimage-tools-runtime-20251108.tar.gz
  echo "84021a78ee214ae6fd33a2d62a92ba25542dd10bc86bf117a9b2d0bba44e7665  $work/tools.tar.gz" | sha256sum -c --quiet
  tar -xzf "$work/tools.tar.gz" -C "$tools"
fi
squash=$(find "$tools" -name mksquashfs | head -1); runtime=$(find "$tools" -name runtime-x64 | head -1)
[ -n "$squash" ] && [ -s "$runtime" ] || { echo 'The AppImage tools are not complete'; exit 1; }

# Nothing is bundled: every desktop has the few libraries that the program needs
dir=$work/dir
install -Dm755 "$app" "$dir/usr/bin/$name"
install -Dm644 setup/$name.desktop "$dir/$name.desktop"
install -Dm644 ../build/icons/256x256.png "$dir/$name.png"
ln -s $name.png "$dir/.DirIcon"
ln -s usr/bin/$name "$dir/AppRun"
{ cat "$out/Licences.txt"; printf '\r\n%s\r\n' 'This file starts with the AppImage runtime (MIT, https://github.com/AppImage/type2-runtime), which contains libfuse (LGPL-2.1), squashfuse (BSD-2-Clause), zstd, zlib and musl. Their source code and licences are linked there.'; } > "$dir/Licences.txt"

# An AppImage is the runtime with a packed folder right behind it
file=$out/Cricket-Island-Rust-Linux.AppImage
rm -f "$file"
"$squash" "$dir" "$file" -offset "$(stat -Lc %s "$runtime")" -comp zstd -Xcompression-level 22 -all-root -noappend -no-xattrs -no-progress -quiet
dd if="$runtime" of="$file" conv=notrunc status=none
chmod 755 "$file"
