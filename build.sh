#!/bin/sh
# Builds build/conchiglia-3ds.3dsx. Needs devkitPro with the 3ds-dev group.
set -eu
cd "$(dirname "$0")"
export DEVKITPRO="${DEVKITPRO:-/opt/devkitpro}"
export DEVKITARM="${DEVKITARM:-$DEVKITPRO/devkitARM}"
tools="$DEVKITPRO/tools/bin"
export PATH="$DEVKITARM/bin:$tools:$PWD/build/tools:$PATH"
target=armv6k-nintendo-3ds
# For the parts in C of the library for HTTPS, as devkitPro builds its own.
export CC_armv6k_nintendo_3ds=arm-none-eabi-gcc
export AR_armv6k_nintendo_3ds=arm-none-eabi-ar
export CFLAGS_armv6k_nintendo_3ds="-march=armv6k -mtune=mpcore -mfloat-abi=hard -mtp=soft -fno-pic"

cargo build --release --target "$target" -Z build-std=std,panic_abort "$@"

mkdir -p build
# nds-bootstrap and open_agb_firm, which run the games.
set --
if command -v makerom >/dev/null; then
    assets/bootstrap.sh
    assets/openagb.sh
    # And the title in which the console runs GBA games by itself.
    assets/gba-title.sh "target/$target/release/conchiglia-3ds.elf"
    # What some games need. Apart from the program, since it is under the GPL.
    cp assets/gpl/compat.txt assets/gpl/COPYING build/romfs/
    # The names of the covers of GBA games.
    cp assets/gba-covers.txt build/romfs/
    set -- --romfs=build/romfs
fi

smdhtool --create "Conchiglia" "Launcher per giochi DS e GBA" "Conchiglia" \
    assets/icon.png build/conchiglia-3ds.smdh
3dsxtool "target/$target/release/conchiglia-3ds.elf" build/conchiglia-3ds.3dsx --smdh=build/conchiglia-3ds.smdh "$@"
ls -l build/conchiglia-3ds.3dsx

# The installable version, which appears in the HOME menu.
if command -v makerom >/dev/null; then
    set -- -icon build/conchiglia-3ds.smdh
    [ -f assets/banner.bnr ] && set -- "$@" -banner assets/banner.bnr
    # The HOME menu keeps the icon of a title until its number changes. makerom loses the middle
    # part of that number, so ours is in the first one, together with the major version.
    version=$(cargo pkgid | sed 's/.*[#@]//')
    IFS=. read -r major minor micro <<EOF
$version
EOF
    set -- "$@" -ver $(((major * 8 + minor) * 1024 + micro))
    makerom -f cia -target t -exefslogo -o build/conchiglia-3ds.cia \
        -elf "target/$target/release/conchiglia-3ds.elf" -rsf assets/conchiglia-3ds.rsf "$@"
    ls -l build/conchiglia-3ds.cia
fi
