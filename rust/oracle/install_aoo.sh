#!/bin/sh
# Downloads Apache OpenOffice 4.1.17 for Linux x86-64 from Apache's own servers, checks it against
# the SHA-512 that Apache publishes, and unpacks it into $1 (default ./aoo) without installing
# anything system-wide. The program ends up in $1/opt/openoffice4/program.
#
#     sh rust/oracle/install_aoo.sh /opt/aoo
#
# Needs curl, tar, sha512sum and dpkg-deb.
set -eu

dest=${1:-aoo}
version=4.1.17
file=Apache_OpenOffice_${version}_Linux_x86-64_install-deb_en-US.tar.gz
# Apache's published checksum for $file, pinned so a changed download is refused.
sha512=a58a3d99ad19b60b204b194e5663116809df6da24615dec68399612485e7dfa570df67f6a33a11a19a6a709efda310f381c5c57060009759f6e9303ed3b679c7

work=$(mktemp -d)
cleanup() { rm -rf "$work"; }
trap cleanup EXIT

for base in https://downloads.apache.org/openoffice https://archive.apache.org/dist/openoffice; do
    if curl -fsSL -o "$work/$file" "$base/$version/binaries/en-US/$file"; then
        break
    fi
done
echo "$sha512  $work/$file" | sha512sum -c -

tar -xzf "$work/$file" -C "$work"
mkdir -p "$dest"
for deb in "$work"/en-US/DEBS/*.deb; do
    dpkg-deb -x "$deb" "$dest"
done
echo "Apache OpenOffice $version is in $dest/opt/openoffice4/program"
