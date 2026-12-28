# The site is three builds. The guests are separate crates for a different target
# and the machine in vm/ is a kernel and a filesystem, so cargo cannot do them at
# once and cargo-leptos has no hook to run one first.
#
# A command runner, not a build system: cargo already knows what is stale, and a
# second layer of timestamps would only be another thing that can be wrong.

# list what there is to run
default:
    @just --list --unsorted

# build the guests, the songs and the machine and then the site
build: guests songs vm
    cargo leptos build --release

# build the guest programs and fetch doom into public/, which cargo-leptos copies into the site
guests:
    #!/bin/sh
    set -eu
    # Whatever is in bin/, the same list the workspace globs.
    names=$(ls bin)
    cargo build --profile guest --target wasm32-wasip1 --workspace --exclude webpages --exclude commands
    # Content-hashed, the way cargo-leptos names the bundle, so a program can
    # be cached forever and a changed one gets a new URL. `hash.txt` is how the
    # server learns the names; see program.rs. Emptied first, or yesterday's
    # hashes pile up in there.
    rm -rf public/bin
    mkdir -p public/bin
    : > public/bin/hash.txt
    for name in $names; do
        built="target/wasm32-wasip1/guest/$name.wasm"
        hash=$(sha256sum "$built" | cut -c1-16)
        cp "$built" "public/bin/$name.$hash.wasm"
        echo "$name: $hash" >> public/bin/hash.txt
        echo "public/bin/$name.$hash.wasm"
    done
    # Whose audium is, and where the source of this very build is.
    audium=$(sed -n 's/^audium = "=\(.*\)"$/\1/p' bin/audium/Cargo.toml)
    sed "s/@audium@/${audium:-main}/g" bin/audium/NOTICE.txt > public/bin/NOTICE.txt
    # And one that is not built here.
    ./doom/build.sh

# fetch the songs audium has to start with into public/
songs:
    ./songs/build.sh

# build the machine swagsh runs on into public/, with $SWAGSH or its release
vm *parts:
    ./vm/build.sh {{ parts }}

# build the guests, the songs and the machine and serve the site
serve: guests songs vm
    #!/bin/sh
    # Ctrl-C is how a server is stopped, not a failure. It reaches the whole
    # foreground group, so catch it and end quietly rather than let the shell
    # report a signalled child.
    trap 'exit 0' INT TERM
    cargo leptos serve --release

# everything CI runs
check: fmt (lint "ssr") (lint "hydrate") (lint "guests") (lint "machine") deps build

# check formatting
fmt:
    cargo fmt --all -- --check

# lint one target: ssr, hydrate, guests, or machine
lint target:
    #!/bin/sh
    set -eu
    case "{{ target }}" in
      ssr)     args="--no-default-features --features ssr --all-targets" ;;
      hydrate) args="--no-default-features --features hydrate --target wasm32-unknown-unknown" ;;
      guests)  args="--workspace --exclude webpages --exclude commands --target wasm32-wasip1" ;;
      machine) args="--package commands --target i686-unknown-linux-musl" ;;
      *) echo "no such target: {{ target }}" >&2; exit 1 ;;
    esac
    cargo clippy $args -- -D warnings

# check for unused dependencies
deps:
    cargo shear

# redraw the icons in the accent colour, needs python
icons:
    python3 design/icons.py

# add swagsh's characters to the console font, needs python with fonttools and brotli
font:
    python3 design/vga.py

# redraw the share image from design/og.html, needs chromium
og:
    chromium --headless --hide-scrollbars --allow-file-access-from-files \
        --force-device-scale-factor=1 --window-size=1200,630 \
        --screenshot=public/og.png design/og.html

# print the resume into public/resume.pdf from a running `just serve`, needs chromium
pdf address="http://[::1]:3000":
    chromium --headless --no-pdf-header-footer --virtual-time-budget=5000 \
        --print-to-pdf=public/resume.pdf "{{ address }}/resume"

# move swagsh and audium to their latest releases on crates.io
bump:
    #!/bin/sh
    set -eu
    # From the index and not `cargo search`, which may answer with a prerelease
    # or one that was withdrawn.
    latest() {
        found=$(curl -sSfL "https://index.crates.io/$(echo "$1" | cut -c1-2)/$(echo "$1" | cut -c3-4)/$1" |
            grep '"yanked":false' | sed -nE 's/.*"vers":"([0-9.]+)".*/\1/p' | sort -V | tail -n 1)
        [ -n "$found" ] || { echo "$1: no release found" >&2; exit 1; }
        echo "$found"
    }
    swagsh=$(latest swagsh)
    audium=$(latest audium)
    sed -i "s/^swagsh=.*/swagsh=$swagsh/" vm/build.sh
    sed -i "s/^audium = .*/audium = \"=$audium\"/" bin/audium/Cargo.toml
    # All of it, and not audium alone: asked for one, cargo settles for whatever
    # versions of its dependencies are in the lockfile already.
    cargo update --quiet
    echo "swagsh $swagsh, audium $audium"

# throw away everything built
clean:
    cargo clean
    rm -rf public/bin public/songs public/vm
