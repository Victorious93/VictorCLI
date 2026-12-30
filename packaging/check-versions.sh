#!/bin/sh
# Fail when a package recipe's version drifts from Cargo.toml.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cargo=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -n 1)
arch=$(sed -n 's/^pkgver=//p' "$root/packaging/arch/PKGBUILD")
if [ "$cargo" != "$arch" ]; then
    echo "Cargo.toml is $cargo but packaging/arch/PKGBUILD is $arch" >&2
    exit 1
fi
echo "Package versions match $cargo"
