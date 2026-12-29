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
swagsh=1.1.0
linux=6.18.71
linux_sha256=d11c81147c62c5e79497a5b21c53e157cc76ffca768b677f52d8433664896536
busybox=1.38.0
busybox_sha256=34f9ea6ff8636f2c9241153b9114eefa9e65674a45318ae1ef95bb5f31c53bb2
musl=1.2.6
musl_sha256=d585fd3b613c66151fc3249e8ed44f77020cb5e6c1e635a616d3f9f82460512a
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
# it, with the kernel's headers among its own: `$cc`, since musl's own takes the
# place of what asks the linker for 32 bits.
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

# Lua, a language to write something in that is not the shell's.
language() {
    # How it is built is only here, so this function is part of what it is.
    want=$({
        sed -n '/^language() {/,/^}/p' "$root/vm/build.sh"
        echo "$linux $musl $lua"
    } | sha256sum)
    [ "$(cat lua/built 2>/dev/null)" != "$want" ] || return 0
    libc
    fetch "https://www.lua.org/ftp/lua-$lua.tar.gz" "$lua_sha256"
    rm -rf lua
    mkdir lua
    tar xzf "dl/lua-$lua.tar.gz" -C lua
    make -C "lua/lua-$lua/src" -s "-j$(nproc)" "CC=$cc" "LDFLAGS=-static -Wl,--gc-sections" LIBS=-lm \
        "CFLAGS=-Os -ffunction-sections -fdata-sections -DLUA_USE_POSIX" lua \
        > lua/lua.log 2>&1 || { tail -n 20 lua/lua.log >&2; exit 1; }
    strip -o lua/lua "lua/lua-$lua/src/lua"
    sed -n '/^\* Copyright/,/^\*\*\*/p' "lua/lua-$lua/src/lua.h" > lua/COPYRIGHT
    echo "$want" > lua/built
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
        echo "file /usr/bin/lua $work/lua/lua 755 0 0"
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
        -e "s/@lua@/$lua/g" \
        "$root/vm/NOTICE.txt" > "$out/NOTICE.txt"
    cp package/LICENSE "$out/v86-LICENSE.txt"
    cp tools/COPYRIGHT "$out/musl-COPYRIGHT.txt"
    cp lua/COPYRIGHT "$out/lua-COPYRIGHT.txt"
    cat "$out/hash.txt"
}

# All of it, or the parts named.
for part in ${*:-kernel tools language shell commands filesystem emulator publish}; do
    "$part"
done
