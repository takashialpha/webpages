#!/bin/sh
# Builds the machine the tty runs: a kernel, and the root filesystem with
# swagsh in it. `just vm` runs this; the page fetches what it leaves in
# public/vm/.
#
# The kernel is compiled here, from kernel.org's source and vm/kernel.config, and
# so is busybox, with vm/busybox.config and musl for a C library. swagsh is its release on crates.io, or
# a checkout named in $SWAGSH.
set -eu

# `just bump` is what moves this one.
swagsh=1.0.3
linux=6.18.71
linux_sha256=d11c81147c62c5e79497a5b21c53e157cc76ffca768b677f52d8433664896536
busybox=1.38.0
busybox_sha256=34f9ea6ff8636f2c9241153b9114eefa9e65674a45318ae1ef95bb5f31c53bb2
musl=1.2.6
musl_sha256=d585fd3b613c66151fc3249e8ed44f77020cb5e6c1e635a616d3f9f82460512a
ncurses=6.6
ncurses_sha256=355b4cbbed880b0381a04c46617b7656e362585d52e9cf84a67e2009b749ff11
nano=9.4
nano_sha256=f3b688f50d7458cd6cfcea1200a8dad7405fe92da7036200eb7ecf42480c99be
htop=3.5.3
htop_sha256=a8b164386494cb85bb255a415a3f5f80afe7a0c4491da5d113b3a0f951087e65
jq=1.8.2
jq_sha256=71b8d6e8f5fe81f6c6d0d110e3892251f6ce76ed095abd315e26e6e1193af3af
lua=5.5.1
lua_sha256=1c4b4068d67061f2a2231ad2b5422e77acea1487ea9890f6320af614f4373dce
v86=0.5.530
v86_sha256=5a917692a77f13b124fbad79099fa0f23537a005ac9ce2c91501ff7030c18f42
# The firmware is in v86's repository and not in its package.
bios=f72590259b336d7a952a97235f2d23629f431746
seabios_sha256=73e3f359102e3a9982c35fce98eb7cd08f18303ac7f1ba6ebfbe6cdc1c244d98
vgabios_sha256=a4bc0d80cc3ca028c73dafa8fee396b8d054ce87ebd8abfbd31b06b437607880

root=$(cd "$(dirname "$0")/.." && pwd)
work=$root/target/vm
out=$root/public/vm
# From where this was called, before going anywhere else.
[ -z "${SWAGSH:-}" ] || SWAGSH=$(cd "$SWAGSH" && pwd)
mkdir -p "$work/dl"
cd "$work"

# Fetches $1 to dl/ unless it is there, and refuses it unless it is the file
# with the checksum $2.
fetch() {
    file=dl/$(basename "$1")
    if [ ! -f "$file" ]; then
        curl -sSfL -o "$file.part" "$1"
        mv "$file.part" "$file"
    fi
    echo "$2  $file" | sha256sum --check --quiet
}

# Unpacks the kernel's source, once. Never what is there from another time: the
# cache CI has for Rust empties directories it does not know and leaves them.
unpacked=
linux_source() {
    [ -z "$unpacked" ] || return 0
    fetch "https://cdn.kernel.org/pub/linux/kernel/v6.x/linux-$linux.tar.xz" "$linux_sha256"
    rm -rf "linux-$linux"
    tar xf "dl/linux-$linux.tar.xz"
    unpacked=yes
}

# Whether the settings in $1 are all in $2. One whose requirements are missing is
# dropped without a word.
took() {
    for option in $(grep -o '^CONFIG_[A-Z0-9_]*=.*' "$1"); do
        grep -qxF "$option" "$2" || { echo "$1: $option did not take" >&2; exit 1; }
    done
    for option in $(sed -n 's/^# \(CONFIG_[A-Z0-9_]*\) is not set$/\1/p' "$1"); do
        ! grep -q "^$option=" "$2" || { echo "$1: $option is still on" >&2; exit 1; }
    done
}

kernel() {
    # Compiling takes minutes, so not again until something it is made of
    # changes.
    want=$(cat "$root/vm/kernel.config" - <<EOF | sha256sum
$linux
EOF
)
    if [ "$(cat kernel/built 2>/dev/null)" != "$want" ] || [ ! -s kernel/arch/x86/boot/bzImage ]; then
        linux_source
        rm -rf kernel
        set -- make -C "linux-$linux" "O=$work/kernel" ARCH=i386 -s
        "$@" KCONFIG_ALLCONFIG="$root/vm/kernel.config" allnoconfig
        took "$root/vm/kernel.config" kernel/.config
        "$@" "-j$(nproc)" bzImage
        echo "$want" > kernel/built
    fi
}

# The C library everything in C is built with, and what tells a compiler to use
# it, with the kernel's headers among its own: `$cc`, since musl's own takes the place of what asks the linker for 32 bits.
cc="$work/libc/bin/musl-gcc -m32 -Wl,-melf_i386"
export REALGCC=gcc
libc() {
    if [ "$(cat libc/built 2>/dev/null)" != "$musl $linux" ]; then
        linux_source
        fetch "https://musl.libc.org/releases/musl-$musl.tar.gz" "$musl_sha256"
        rm -rf libc "musl-$musl"
        mkdir libc
        tar xzf "dl/musl-$musl.tar.gz"
        (
            cd "musl-$musl"
            CC="gcc -m32" AR=ar RANLIB=ranlib CFLAGS=-Os ./configure --target=i386 --prefix="$work/libc" \
                --syslibdir="$work/libc/lib" --disable-shared --enable-wrapper=gcc
            make -s "-j$(nproc)" install
        ) > libc.log 2>&1 || { tail -n 20 libc.log >&2; exit 1; }
        cp "musl-$musl/COPYRIGHT" libc/COPYRIGHT
        make -C "linux-$linux" "O=$work/libc/linux" ARCH=i386 -s headers
        for headers in asm asm-generic linux mtd; do
            cp -r "libc/linux/usr/include/$headers" libc/include/
        done
        rm -r libc/linux
        echo "$musl $linux" > libc/built
    fi
}

# busybox, which is most of the commands.
tools() {
    want=$(cat "$root/vm/busybox.config" - <<EOF | sha256sum
$busybox $musl $linux
EOF
)
    if [ "$(cat tools/built 2>/dev/null)" != "$want" ] || [ ! -s tools/busybox ]; then
        fetch "https://busybox.net/downloads/busybox-$busybox.tar.bz2" "$busybox_sha256"
        libc
        rm -rf tools
        mkdir tools
        tar xjf "dl/busybox-$busybox.tar.bz2" -C tools

        (
            cd "tools/busybox-$busybox"
            # Without the time in it, or every build would be another file.
            export KCONFIG_NOTIMESTAMP=1
            make -s defconfig
            # Each option only once, or which one counts is anybody's guess: ours,
            # then those directories, then what it sets by itself.
            cp "$root/vm/busybox.config" wanted
            grep -rhoE '^//config:config [A-Z0-9_]+' \
                networking modutils mailutils printutils runit sysklogd \
                console-tools loginutils e2fsprogs klibc-utils |
                sed 's/.* \(.*\)/# CONFIG_\1 is not set/' > off
            for more in off .config; do
                grep -oE 'CONFIG_[A-Z0-9_]+' wanted > names
                grep -vwFf names "$more" >> wanted
            done
            mv wanted .config
            yes '' | make -s oldconfig
            make -s "-j$(nproc)" "CC=$cc" busybox
        ) > tools/busybox.log 2>&1 || { tail -n 20 tools/busybox.log >&2; exit 1; }
        took "$root/vm/busybox.config" "tools/busybox-$busybox/.config"
        cp "tools/busybox-$busybox/busybox" tools/busybox
        cp libc/COPYRIGHT tools/COPYRIGHT
        echo "$want" > tools/built
    fi
}

# Programs that are worth more than their size: an editor that says how to leave
# it, something to read what an API answers, a better `top`, and a language.
programs() {
    # How they are built is only here, so this function is part of what they are.
    want=$({
        sed -n '/^programs() {/,/^}/p' "$root/vm/build.sh"
        echo "$linux $musl $ncurses $nano $htop $jq $lua"
    } | sha256sum)
    [ "$(cat programs/built 2>/dev/null)" != "$want" ] || return 0
    libc
    fetch "https://invisible-mirror.net/archives/ncurses/ncurses-$ncurses.tar.gz" "$ncurses_sha256"
    fetch "https://ftp.gnu.org/gnu/nano/nano-$nano.tar.xz" "$nano_sha256"
    fetch "https://github.com/htop-dev/htop/releases/download/$htop/htop-$htop.tar.xz" "$htop_sha256"
    fetch "https://github.com/jqlang/jq/releases/download/jq-$jq/jq-$jq.tar.gz" "$jq_sha256"
    fetch "https://www.lua.org/ftp/lua-$lua.tar.gz" "$lua_sha256"
    rm -rf programs sources
    mkdir programs sources
    for source in ncurses-$ncurses.tar.gz nano-$nano.tar.xz htop-$htop.tar.xz jq-$jq.tar.gz lua-$lua.tar.gz; do
        tar xf "dl/$source" -C sources
    done
    into=$work/programs
    # Without what nothing calls, and for another machine than this one.
    small="-Os -ffunction-sections -fdata-sections"
    set -- --host=i686-linux-musl --build=x86_64-linux-gnu "CC=$cc" "LDFLAGS=-static -Wl,--gc-sections"
    # Not with `||` after it, which would have it go on after a mistake.
    (
        exec 3>&2 >"$work/programs.log" 2>&1
        trap '[ $? = 0 ] || tail -n 30 "$work/programs.log" >&3' EXIT
        # What draws for two of them. The one terminal there is goes in the
        # library, so there is no database of them to look it up in.
        cd "sources/ncurses-$ncurses"
        ./configure "$@" "CFLAGS=$small" --prefix="$work/sources/ncurses" --with-build-cc=gcc \
            --enable-widec --disable-database --with-fallbacks=xterm-256color --without-ada \
            --without-cxx --without-cxx-binding --without-debug --without-manpages \
            --without-progs --without-shared --without-tests
        make -s "-j$(nproc)"
        make -s install
        curses=$work/sources/ncurses
        small="$small -I$curses/include -I$curses/include/ncursesw"
        cd ..
        (
            cd "nano-$nano"
            ./configure "$@" "CFLAGS=$small" "NCURSESW_CFLAGS=-I$curses/include/ncursesw" \
                "NCURSESW_LIBS=-L$curses/lib -lncursesw" --disable-libmagic --disable-nls --enable-utf8 \
                --prefix=/usr --sysconfdir=/etc
            make -s "-j$(nproc)"
            cp src/nano "$into/nano"
        )
        (
            cd "htop-$htop"
            ./configure "$@" "CFLAGS=$small" "CURSES_CFLAGS=-I$curses/include/ncursesw" \
                "CURSES_LIBS=-L$curses/lib -lncursesw" --enable-static --enable-unicode \
                --disable-capabilities --disable-delayacct --disable-sensors --disable-unwind
            make -s "-j$(nproc)"
            cp htop "$into/htop"
        )
        (
            cd "jq-$jq"
            ./configure "$@" "CFLAGS=$small" --disable-docs --disable-maintainer-mode --disable-shared \
                --enable-all-static --with-oniguruma=builtin
            make -s "-j$(nproc)"
            cp jq "$into/jq"
        )
        (
            cd "lua-$lua/src"
            make -s "-j$(nproc)" "CC=$cc" "CFLAGS=$small -DLUA_USE_POSIX" "LDFLAGS=-static -Wl,--gc-sections" \
                LIBS=-lm lua
            cp lua "$into/lua"
        )
    )
    strip programs/nano programs/htop programs/jq programs/lua
    # They all ask for this.
    {
        for from in ncurses-$ncurses/COPYING jq-$jq/COPYING; do
            echo "$from"
            echo
            cat "sources/$from"
            echo
        done
        echo "lua-$lua"
        echo
        sed -n '/^\* Copyright/,/^\*\*\*/p' "sources/lua-$lua/src/lua.h"
    } > programs/COPYING
    echo "$want" > programs/built
}

# v86 is a 32-bit machine, so what is built for it is too, with nothing to link
# to.
target=i686-unknown-linux-musl
export CARGO_TARGET_I686_UNKNOWN_LINUX_MUSL_LINKER=rust-lld

shell() {
    if [ -n "${SWAGSH:-}" ]; then
        set -- --path "$SWAGSH"
    else
        set -- --version "=$swagsh"
    fi
    cargo install "$@" --locked --force --quiet --target "$target" \
        --target-dir "$work/swagsh-target" --root "$work/swagsh" swagsh
}

# The machine's own commands, from vm/commands.
commands() {
    cargo build --manifest-path "$root/Cargo.toml" --target-dir "$root/target" --quiet \
        --profile guest --target "$target" --package commands
    cp "$root/target/$target/guest/commands" commands
    # It is every command it is called, and one is to say what those are.
    ln -sf commands links
}

# swagsh's settings, with every one of them there to be read and changed. It
# writes that file itself the first time it starts, so it is asked to, and what
# has to be otherwise on this machine is changed after. A 32-bit program runs on
# a 64-bit Linux as it is.
settings() {
    file=settings/swagsh/config.toml
    rm -rf settings
    mkdir settings
    HOME=$work/settings XDG_CONFIG_HOME=$work/settings swagsh/bin/swagsh -i </dev/null >/dev/null 2>&1 || true
    [ -s "$file" ] || { echo "settings: swagsh did not write any" >&2; exit 1; }

    setting banner '"logo"'
    setting run '["motd"]'
    setting man false
    sed -i '2s/.*/# Every value is the default, but for three: this machine greets with `motd`\
# (banner and run), and has no man pages to read options from (man). Change one,\
# or delete it to go back to the default. A new shell reads it: `exec swagsh`./' "$file"
}

# Gives a setting another value, and leaves the comment after it where it was.
setting() {
    grep -q "^$1 = .*#" "$file" || { echo "settings: swagsh has no $1" >&2; exit 1; }
    awk -v name="$1" -v value="$2" '
        index($0, name " = ") == 1 && !done {
            at = index($0, "#")
            printf "%-" (at - 1) "s%s\n", name " = " value, substr($0, at)
            done = 1
            next
        }
        { print }' "$file" > "$file.new"
    mv "$file.new" "$file"
}

# The root filesystem, unpacked into memory when the kernel starts: busybox,
# swagsh, the site's own commands, and what is in vm/root.
filesystem() {
    settings

    # The kernel's own tool, because it writes owners and device nodes without
    # having to be root.
    {
        for dir in dev proc sys sbin usr usr/bin usr/sbin bin etc home tmp; do
            echo "dir /$dir 755 0 0"
        done
        echo "nod /dev/console 600 0 0 c 5 1"
        echo "slink /init /bin/busybox 777 0 0"
        # As root, for ping. busybox stops being it before it is anything else.
        echo "file /bin/busybox $work/tools/busybox 4755 0 0"
        tools/busybox --list-full | while read -r path; do
            echo "slink /$path /bin/busybox 777 0 0"
        done
        # For whatever wants one by that name: a script, or `!` in vi.
        echo "slink /bin/sh /bin/swagsh 777 0 0"
        echo "file /bin/swagsh $work/swagsh/bin/swagsh 755 0 0"
        echo "file /bin/commands $work/commands 755 0 0"
        for program in nano htop jq lua; do
            echo "file /usr/bin/$program $work/programs/$program 755 0 0"
        done
        ./links | while read -r link; do
            echo "slink $link /bin/commands 777 0 0"
        done

        cd "$root/vm/root"
        find etc bin -type f -printf '%m %p\n' | while read -r mode path; do
            echo "file /$path $root/vm/root/$path $mode 0 0"
        done
        # The home directory, and what it was, to tell what changed. See
        # vm/commands/src/keep.rs.
        for place in "/etc/skel 0 0" "/home/guest 1000 1000"; do
            home=${place%% *} owner=${place#* }
            for dir in "" /.config /.config/swagsh; do
                echo "dir $home$dir 755 $owner"
            done
            echo "file $home/.config/swagsh/config.toml $work/settings/swagsh/config.toml 644 $owner"
            echo "file $home/README.txt $root/content/README.txt 644 $owner"
        done
        cd "$work"
    } > root.list
    kernel/usr/gen_init_cpio -t 0 root.list | gzip -9n > root.gz
}

emulator() {
    fetch "https://registry.npmjs.org/v86/-/v86-$v86.tgz" "$v86_sha256"
    raw=https://raw.githubusercontent.com/copy/v86/$bios/bios
    fetch "$raw/seabios.bin" "$seabios_sha256"
    fetch "$raw/vgabios.bin" "$vgabios_sha256"
    rm -rf package
    tar xzf "dl/v86-$v86.tgz" package/build/libv86.js package/build/v86.wasm package/LICENSE
}

# Named after what is in them, like the programs in bin/, so a browser can keep
# one forever. `hash.txt` is how the server learns the names; see src/machine.rs.
publish() {
    rm -rf "$out"
    mkdir -p "$out"
    while read -r name file; do
        hash=$(sha256sum "$file" | cut -c1-16)
        cp "$file" "$out/${name%.*}.$hash.${name##*.}"
        echo "$name: ${name%.*}.$hash.${name##*.} $(wc -c < "$file")"
    done > "$out/hash.txt" <<EOF
v86.js package/build/libv86.js
v86.wasm package/build/v86.wasm
seabios.bin dl/seabios.bin
vgabios.bin dl/vgabios.bin
kernel.bin kernel/arch/x86/boot/bzImage
root.gz root.gz
EOF
    # Whose it all is, and where its source is. The licenses ask for that. The
    # versions are the ones above, so it cannot name another.
    sed -e "s/@swagsh@/$swagsh/g" -e "s/@linux@/$linux/g" -e "s/@v86@/$v86/g" \
        -e "s/@bios@/$bios/g" -e "s/@busybox@/$busybox/g" -e "s/@musl@/$musl/g" \
        -e "s/@ncurses@/$ncurses/g" -e "s/@nano@/$nano/g" -e "s/@htop@/$htop/g" \
        -e "s/@jq@/$jq/g" -e "s/@lua@/$lua/g" \
        "$root/vm/NOTICE.txt" > "$out/NOTICE.txt"
    cp package/LICENSE "$out/v86-LICENSE.txt"
    cp tools/COPYRIGHT "$out/musl-COPYRIGHT.txt"
    cp programs/COPYING "$out/programs-COPYING.txt"
    cat "$out/hash.txt"
}

# All of it, or the parts named.
for part in ${*:-kernel tools programs shell commands filesystem emulator publish}; do
    "$part"
done
