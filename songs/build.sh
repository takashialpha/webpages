#!/bin/sh
# Fetches the songs audium has to start with in the tty. `just songs` runs this,
# and the page plays what it leaves in public/songs/.
#
# Every one is in the public domain, which is what makes it all right to hand
# out. They are fetched and not kept in the repository because git would hold on
# to every song there has ever been. The checksums are what makes that the same.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
work=$root/target/songs
out=$root/public/songs
mkdir -p "$work"
rm -rf "$out"
mkdir -p "$out"

archive=https://archive.org/download
tab=$(printf '\t')

# song <sha256> <address> <seconds> <title> <artist> <album>
#
# Named after what is in it, like the programs in bin/, so a browser can keep it
# forever. `hash.txt` is how the server learns the names, and all else that
# audium wants to know before it has the song; see src/jukebox/shelf.rs.
song() {
    file=$work/$1.mp3
    if [ ! -f "$file" ]; then
        curl -sSfL --retry 5 --retry-all-errors -o "$file.part" "$2"
        mv "$file.part" "$file"
    fi
    echo "$1  $file" | sha256sum --check --quiet

    name=$(echo "$1" | cut -c1-16).mp3
    cp "$file" "$out/$name"
    printf '%s\n' "/songs/$name$tab$5 - $4.mp3$tab$4$tab$5$tab$6$tab$3" >> "$out/hash.txt"
    printf '%s\n' "$name" "  $4, by $5, from $6" "  $2" "" >> "$out/NOTICE.txt"
    echo "public/songs/$name"
}

cat > "$out/NOTICE.txt" <<'EOF'
The songs here come with audium at https://takashialpha.com/tty. Whoever made
them gave them to the public domain, under CC0 1.0:
https://creativecommons.org/publicdomain/zero/1.0/

EOF

goldberg=$archive/The_Open_Goldberg_Variations-11823
komiku=$archive/komiku-the-adventure-goes-on-vol.-1

song 6412a52127ef4c16b6cf7e4abc134ba3fbdb7419e542690135d5def80c09cfb4 \
    "$goldberg/Kimiko_Ishizaka_-_01_-_Aria.mp3" \
    299 "Aria" "Kimiko Ishizaka" "The Open Goldberg Variations"
song f2e75b1631a0cdc21bfe0220cf5ec994d46cccbcf1cbc7bc766229d39fcc82d7 \
    "$komiku/Komiku%20-%20The%20adventure%20goes%20on%2C%20vol.1%20-%2001%20The%20calling.mp3" \
    180 "The calling" "Komiku" "The adventure goes on, vol.1"
song bf19491a0c6b652bd4f709b420d8bc45dfe2632544ccfee23938474e40dc72f7 \
    "$komiku/Komiku%20-%20The%20adventure%20goes%20on%2C%20vol.1%20-%2004%20Tonight%2C%20we%20feast%20%21.mp3" \
    162 "Tonight, we feast !" "Komiku" "The adventure goes on, vol.1"
