#!/bin/sh
# Fetches Doom into public/bin/, beside the programs built here. `just guests`
# runs this. It is somebody's build of the real one, with the shareware episode
# in it, and src/doom.rs is what it runs on. Whose it is: doom/NOTICE.txt.
set -eu

version=0.1.0
sha256=8edfe49a7583fd975199969302d8e9adcf8e714d0af72bf3e672f991fd810faa

root=$(cd "$(dirname "$0")/.." && pwd)
file=$root/target/doom/doom-v$version.wasm
if [ ! -f "$file" ]; then
    mkdir -p "$root/target/doom"
    curl -sSfL --retry 5 --retry-all-errors -o "$file.part" \
        "https://github.com/jacobenget/doom.wasm/releases/download/v$version/doom-v$version.wasm"
    mv "$file.part" "$file"
fi
echo "$sha256  $file" | sha256sum --check --quiet

# Named the way the programs are, for the same reason.
hash=$(echo "$sha256" | cut -c1-16)
cp "$file" "$root/public/bin/doom.$hash.wasm"
echo "doom: $hash" >> "$root/public/bin/hash.txt"
sed "s/@version@/$version/g" "$root/doom/NOTICE.txt" >> "$root/public/bin/NOTICE.txt"
echo "public/bin/doom.$hash.wasm"
