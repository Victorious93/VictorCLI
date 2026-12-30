#!/bin/sh
# Build a Debian package from already-built static binaries.
# Usage: packaging/debian/build-deb.sh BIN_DIR OUT_DIR [ARCH]
# ARCH defaults to this machine's Debian architecture (amd64 or arm64).
set -eu

bin_dir=$1
out_dir=$2
arch=${3:-$(dpkg --print-architecture)}
root=$(cd "$(dirname "$0")/../.." && pwd)
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n 1)
[ -n "$version" ] || { echo "Cannot read the version from Cargo.toml" >&2; exit 1; }
for name in victor vl; do
    [ -x "$bin_dir/$name" ] || { echo "Missing $bin_dir/$name" >&2; exit 1; }
done

stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
pkg="$stage/victor-cli"
install -d -m 0755 "$pkg/DEBIAN" "$pkg/usr/bin" "$pkg/usr/share/doc/victor-cli"
install -m 0755 "$bin_dir/victor" "$bin_dir/vl" "$pkg/usr/bin/"
strip --strip-unneeded "$pkg/usr/bin/victor" "$pkg/usr/bin/vl"
install -m 0644 "$root/README.md" "$pkg/usr/share/doc/victor-cli/README.md"
install -m 0644 "$root/packaging/debian/copyright" "$pkg/usr/share/doc/victor-cli/copyright"
size=$(du -sk "$pkg/usr" | cut -f1)

cat > "$pkg/DEBIAN/control" <<CONTROL
Package: victor-cli
Version: $version
Architecture: $arch
Maintainer: Victorious <Victorious93@users.noreply.github.com>
Installed-Size: $size
Recommends: git
Section: devel
Priority: optional
Homepage: https://github.com/Victorious93/VictorCLI
Description: VictorCLI terminal coding assistant for local Ollama models
 Provides the victor and vl commands. Chat, plan, search and review code
 with a model served by Ollama on this machine. Talks only to 127.0.0.1,
 does not edit project files and never runs model suggestions. Static
 binaries with no library dependencies.
CONTROL

mkdir -p "$out_dir"
dpkg-deb --root-owner-group --build "$pkg" "$out_dir/victor-cli_${version}_${arch}.deb"
