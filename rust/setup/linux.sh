#!/bin/bash
# Makes the .deb and a portable .tar.gz. Usage: setup/linux.sh <program> <folder with Licences.txt, also for the results>
set -eu
app=$(realpath "$1"); mkdir -p "$2"; out=$(realpath "$2"); cd "$(dirname "$0")/.."
name=cricket-island
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
work=$(mktemp -d); trap 'rm -rf "$work"' EXIT
root=$work/debian/$name

# Version 1 had a link in /usr/bin that Debian's "alternatives" manage. An update would mix that up with a program in the
# same place, so the program lives in its own folder and `postinst` makes the link.
install -Dm755 "$app" "$root/usr/lib/$name/$name"
install -Dm644 setup/$name.desktop "$root/usr/share/applications/$name.desktop"
install -Dm644 "$out/Licences.txt" "$root/usr/share/doc/$name/copyright"
for icon in ../build/icons/*.png; do
  install -Dm644 "$icon" "$root/usr/share/icons/hicolor/$(basename "$icon" .png)/apps/$name.png"
done

# Let Debian's own tool find the libraries that are needed
printf 'Source: %s\n\nPackage: %s\nArchitecture: amd64\n' $name $name > "$work/debian/control"
needs=$(cd "$work" && dpkg-shlibdeps -O "debian/$name/usr/lib/$name/$name" 2>/dev/null | sed -n 's/^shlibs:Depends=//p')
mkdir "$root/DEBIAN"
cat > "$root/DEBIAN/control" <<C
Package: $name
Version: ${version/-/\~}
Architecture: amd64
Maintainer: ChintanBhadaraka1 <142715421+ChintanBhadaraka1@users.noreply.github.com>
Depends: $needs, xdg-utils
Installed-Size: $(du -sk "$root/usr" | cut -f1)
Section: utils
Priority: optional
Homepage: https://github.com/ChintanBhadaraka1/cricket-island
Description: Live cricket score in a small island on your screen
 Pick a match and the score stays on top of your other windows.
C
cat > "$root/DEBIAN/postinst" <<P
#!/bin/sh
set -e
update-alternatives --remove-all $name >/dev/null 2>&1 || true
ln -sf ../lib/$name/$name /usr/bin/$name
P
cat > "$root/DEBIAN/postrm" <<P
#!/bin/sh
set -e
if [ "\$1" = remove ] || [ "\$1" = purge ]; then rm -f /usr/bin/$name; fi
P
chmod 755 "$root/DEBIAN/postinst" "$root/DEBIAN/postrm"
dpkg-deb --root-owner-group -Zxz --build "$root" "$out/Cricket-Island-Linux.deb" >/dev/null
cp "$out/Licences.txt" "$root/usr/lib/$name/"
tar -C "$root/usr/lib/$name" -czf "$out/Cricket-Island-Linux.tar.gz" $name Licences.txt
