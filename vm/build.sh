#!/bin/sh
# Builds the machine the tty runs: a kernel, and the root filesystem with
# swagsh in it. `just vm` runs this; the page fetches what it leaves in
# public/vm/.
#
# The kernel is compiled here, from kernel.org's source and vm/kernel.config.
# busybox and its C library are Alpine's. swagsh is its release on crates.io, or
# a checkout named in $SWAGSH.
set -eu

# `just bump` is what moves this one.
swagsh=1.0.3
linux=6.18.71
linux_sha256=d11c81147c62c5e79497a5b21c53e157cc76ffca768b677f52d8433664896536
alpine=3.25.1
alpine_sha256=791a9ba30055c227a16aa05a0a21fc8c5c25c148861b0ce238c6082ca892d17e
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

kernel() {
    # Compiling takes minutes, so not again until something it is made of
    # changes.
    want=$(cat "$root/vm/kernel.config" - <<EOF | sha256sum
$linux
EOF
)
    if [ "$(cat kernel/built 2>/dev/null)" != "$want" ]; then
        fetch "https://cdn.kernel.org/pub/linux/kernel/v6.x/linux-$linux.tar.xz" "$linux_sha256"
        [ -d "linux-$linux" ] || tar xf "dl/linux-$linux.tar.xz"
        set -- make -C "linux-$linux" "O=$work/kernel" ARCH=i386 -s
        "$@" KCONFIG_ALLCONFIG="$root/vm/kernel.config" allnoconfig
        # An option whose requirements are missing is dropped without a word.
        for option in $(grep -o '^CONFIG_[A-Z0-9_]*=.*' "$root/vm/kernel.config"); do
            grep -qxF "$option" kernel/.config || { echo "kernel: $option did not take" >&2; exit 1; }
        done
        for option in $(sed -n 's/^# \(CONFIG_[A-Z0-9_]*\) is not set$/\1/p' "$root/vm/kernel.config"); do
            ! grep -q "^$option=" kernel/.config || { echo "kernel: $option is still on" >&2; exit 1; }
        done
        "$@" "-j$(nproc)" bzImage
        echo "$want" > kernel/built
    fi
}

# v86 is a 32-bit machine, so swagsh is built for one, with nothing to link to.
shell() {
    target=i686-unknown-linux-musl
    export CARGO_TARGET_I686_UNKNOWN_LINUX_MUSL_LINKER=rust-lld
    if [ -n "${SWAGSH:-}" ]; then
        set -- --path "$SWAGSH"
    else
        set -- --version "=$swagsh"
    fi
    cargo install "$@" --locked --force --quiet --target "$target" \
        --target-dir "$work/swagsh-target" --root "$work/swagsh" swagsh
}

# The root filesystem, unpacked into memory when the kernel starts: busybox and
# the C library it wants, swagsh, and what is in vm/root.
filesystem() {
    fetch "https://dl-cdn.alpinelinux.org/alpine/v${alpine%.*}/releases/x86/alpine-minirootfs-$alpine-x86.tar.gz" "$alpine_sha256"
    rm -rf alpine
    mkdir alpine
    tar xzf "dl/alpine-minirootfs-$alpine-x86.tar.gz" -C alpine

    # The kernel's own tool, because it writes owners and device nodes without
    # having to be root.
    {
        for dir in dev proc sys sbin usr usr/bin usr/sbin lib bin etc home tmp; do
            echo "dir /$dir 755 0 0"
        done
        echo "nod /dev/console 600 0 0 c 5 1"
        echo "slink /init /bin/busybox 777 0 0"
        echo "file /bin/busybox $work/alpine/bin/busybox 755 0 0"
        echo "file /lib/ld-musl-i386.so.1 $work/alpine/lib/ld-musl-i386.so.1 755 0 0"
        echo "file /bin/swagsh $work/swagsh/bin/swagsh 755 0 0"
        # Alpine's links are busybox's list of its own commands.
        find alpine -type l -lname /bin/busybox -printf 'slink /%P /bin/busybox 777 0 0\n'
        # What the page is asked for: two things to read, and every program.
        for name in resume server $(ls "$root/bin"); do
            echo "slink /usr/bin/$name /bin/page 777 0 0"
        done

        cd "$root/vm/root"
        find etc bin -type f -printf '%m %p\n' | while read -r mode path; do
            echo "file /$path $root/vm/root/$path $mode 0 0"
        done
        find home -mindepth 1 -type d -printf 'dir /%p 755 1000 1000\n'
        find home -type f -printf "file /%p $root/vm/root/%p 644 1000 1000\n"
        echo "file /home/guest/README.md $root/content/README.md 644 1000 1000"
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
        -e "s/@bios@/$bios/g" -e "s/@alpine@/$alpine/g" -e "s/@branch@/${alpine%.*}/g" \
        "$root/vm/NOTICE.txt" > "$out/NOTICE.txt"
    cp package/LICENSE "$out/v86-LICENSE.txt"
    cat "$out/hash.txt"
}

# All of it, or the parts named.
for part in ${*:-kernel shell filesystem emulator publish}; do
    "$part"
done
