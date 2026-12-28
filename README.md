# my webpages

[![live at takashialpha.com](https://img.shields.io/badge/live-takashialpha.com-a6e3a1?style=flat-square&labelColor=11111b)](https://takashialpha.com)
[![Leptos](https://img.shields.io/badge/Leptos-ef3939?style=flat-square&labelColor=11111b)](https://github.com/leptos-rs/leptos)
[![Axum](https://img.shields.io/badge/Axum-cba6f7?style=flat-square&labelColor=11111b)](https://github.com/tokio-rs/axum)

My personal site, live at **[takashialpha.com](https://takashialpha.com)**. It opens on a front page, and from there into two things to try in the browser: `/tty`, which is [swagsh](https://github.com/takashialpha/swagsh), my Linux shell, running for real, and `/audium`, which is [audium](https://github.com/takashialpha/audium), my music player. Rust on [Leptos](https://github.com/leptos-rs/leptos) and [Axum](https://github.com/tokio-rs/axum), rendered on the server and hydrated in the browser.

The pages are listed once, in the app's route table. The server serves exactly those and the sitemap lists exactly those. They are built as Leptos islands: every page is the server's markup, and only the terminal runs in the browser, so it is the whole wasm bundle and only the two pages with one load it.

Why any of it works the way it does is in the code, next to the thing it explains. This file is what the site does and how to run it.

## What it does

**swagsh, on a machine of its own.** `/tty` is not a shell written for the page. It is swagsh as anybody would install it, on a small Linux, on a pc emulated by [v86](https://github.com/copy/v86), all in the visitor's browser: about 5 MB, a couple of seconds, then kept by the browser. The server only sends the files, and nothing typed leaves the page unless it is typed to `wget`. While it loads the page says what it is and how far along it is, and if it cannot start it says why. There is no second shell to fall back to.

The visitor is `guest`, with a home directory, the part of busybox that is of use to an ordinary user for the usual commands, and `nano`, `htop`, `jq` and `lua`: pipes, jobs, completion, history and `vi` all work, because nothing is pretending. The terminal is drawn in the site's own font and colours. It scrolls back, links are links, `ctrl-c` copies if something is selected, and paste is a paste. On a touch device a row of keys sits under the screen for the keys a phone keyboard does not have. `exit` goes back to the front page, and leaving the page is the end of the machine and everything on it.

**What the site adds to it.** `/tty` is about swagsh, so the greeting is short and the rest is in `README.txt`, in the home directory: a first look at a shell for whoever has not used one, what there is on the machine, and whose it is. It is `content/README.txt`. `audium` is the music player, below. `tetris`, `snake`, `life` and `stars` are the programs in `bin/`, and `doom` is Doom, below. All of them are one program, `vm/commands`, which is linked to under each name and has clap for its arguments. audium's are its own: the build takes the command line, and the version, out of the crate `bin/audium` pins. Those and the login line are answered by the page: it sends a word down a serial line and `src/requests.rs` answers it, so the games are still wasm programs the browser runs itself. A program takes the whole terminal and the shell waits; in a game `q` or `ctrl-c` leaves (only `ctrl-c` in Doom), and the terminal answers both itself, so nothing that draws can trap you.

**A network, of a sort.** The machine has a network card, and what it is plugged into is v86 in the page. Names are looked up at Cloudflare, over HTTPS. A page cannot send a ping, so `ping` asks the host for its front page, without reading it, and the reply comes when that does: the times are a little longer than a real one's, the first most of all, and a host with no web server does not answer. `wget` is real: `/etc/profile` names the page as its proxy, and the visitor's browser fetches the address, https included, so it only gets what a site lets other sites read (GitHub's API and raw files, not most pages) and says `502 Fetch Error` for the rest. Nothing goes through the server, which a real network would need it to, for anybody and to anywhere. The machine's end is `vm/root/etc/rc`, and the page's is `src/network.rs`.

The login banner ends the way ssh's does, with the time and your public address. The address is the one Cloudflare passes along in `CF-Connecting-IP`; it is put on your page and kept nowhere, and without that header, as in a local run, the line is left out.

**Files that stay.** The home directory on the machine is there again on the next visit, kept in the visitor's own browser. `keep` watches it and hands the page each file that changes, if it differs from `/etc/skel`, as an archive of its own. The page puts them in the browser's database and gives them all to the next machine after the first initramfs, so Linux has unpacked them before anything starts. Nothing else on the machine can be written to but `/tmp`, which goes with the visit, so there is nothing else to keep. There is room for 16 MB. With two tabs open, the last one to change a file wins. swagsh writes its history when it ends, so leaving with `exit` keeps that and closing the tab does not. audium's settings and playlists and Doom's saved games are files in there too, where they would be on any Linux, though both run in the page: the shell's command hands the page the latest before it starts one and takes back what changed after, and `/audium`, with no machine, reads and writes the same files. Only the songs are apart, in a database of their own, since the machine would have to hold them in memory. `/storage` has a button to reset each, and works even if a kept file stops the shell from starting. The two ends are `vm/commands/src/keep.rs` and `src/kept.rs`, and what they share is `lib/home`.

**audium, with something to play.** `/audium` opens it straight away, about 1 MB and no Linux to wait for, and `audium` in the tty is the same thing. It is the same crate its own command is built from, with the browser for a sound card and a disk. It comes with three songs, all in the public domain, and `f` imports the visitor's own. Those are kept in their browser, playlists and edits included, and never sent anywhere. It goes on playing in a tab nobody is looking at. `bin/audium` is the program, `src/jukebox.rs` is what plays and keeps, and `songs/build.sh` is where the three come from.

**Doom.** The shareware episode, in [somebody's build](https://github.com/jacobenget/doom.wasm) of the real one for WebAssembly, which `doom/build.sh` fetches at a pinned version and checksum. It is about 2 MB and only whoever runs `doom` downloads it. It is not a program like the ones in `bin/`: it draws pixels on a canvas and needs to know when a key is let go, and `src/doom.rs` is all of what it runs on. Saved games stay in the browser. It has no sound.

**A front page that is a feed.** The two things to try, the resume, and how the site is doing, with a card each, and then what is read off things rather than posted. First the last release of each project, then the past year's commit count and the stars on the pinned repositories, all of which the server asks GitHub for every six hours and keeps in memory; both lists of repositories are in `src/server/github.rs`, since pins are only in GitHub's GraphQL API, which wants a token. Between them is where to donate. The art card, last, is some ASCII art of mine, read off the server's disk from `ART_PATH` on every render, so editing the file is how it changes. An item with nothing to show is left out rather than shown empty.

**A status page.** `/status` lists the services, how long each has been up and what it runs, then what the server finds when it checks itself: the site root, the hash file, GitHub. It is also the health check: it answers 503 when a check finds the site broken, it is never cached, and the deploy script's last check is that it answers 200. It asks search engines to leave it out, and the sitemap does.

**A resume.** `/resume` lays it out for a screen and, through the print styles, for paper. Its "download pdf" button is `public/resume.pdf`, which is that page printed once by `just pdf`, because browsers do not agree on how to print one. The words are in `src/resume.rs`; run `just pdf` after changing them.

**A 404 that says so.** Any path that is not a page answers 404 with a page naming what was asked for and a way back.

## Running it

The tools:

```sh
cargo install cargo-leptos cargo-shear just
```

Build with the latest stable Rust: webpages tracks the stable channel rather than supporting a minimum version, and uses new language features as they land. `rust-toolchain.toml` pins the channel to `stable` and lists the two wasm targets, and rustup fetches whatever is missing on first use. If cargo reports your toolchain is too old, run `rustup update stable`. `rust-version` in `Cargo.toml` is the stable of the day, not a support floor, and is raised to the new stable whenever the channel moves.

Then:

```sh
just serve   # build the programs and the machine, then serve on [::1]:3000
just build   # release build into target/release and target/site
just check   # what CI runs: fmt, clippy for ssr, hydrate, the programs and the machine's commands, unused deps, build
```

`just --list` has the rest. The address comes from `site-addr` in `Cargo.toml`, or `LEPTOS_SITE_ADDR`.

One site takes a few builds. `just guests` builds the programs, which compile for a different target, `just songs` fetches the songs audium has to start with, and `just vm` builds the machine; each hashes its filenames and leaves a `hash.txt` in `public/`, and cargo-leptos copies that into the site. Build with `just build` rather than `cargo leptos build` on its own, or `/tty` has nothing to start.

`just vm` compiles a kernel and everything in C that runs on it, so it wants a C compiler that also does 32-bit (`gcc-multilib` on Debian and Ubuntu, `lib32-gcc-libs` on Arch), `make`, `flex`, `bison`, `bc` and ncurses' `tic`, and takes a few minutes the first time; after that only what changed. `just vm filesystem publish` is the quick one after editing `vm/root`. swagsh comes from crates.io, so there is nothing else to clone. To try changes of your own to it, say where your checkout is:

```sh
SWAGSH=/path/to/swagsh just serve
```

swagsh and audium are each pinned to one release, swagsh in `vm/build.sh` and audium in `bin/audium/Cargo.toml`, so a build of a commit is always the same two. `just bump` moves both to their latest release on crates.io, and what it changed is there to look at and commit.

## Deploying

Every push to `main` that passes CI publishes a rolling [`build`](https://github.com/takashialpha/webpages/releases/tag/build) release with `webpages-x86_64-linux.tar.gz` and its `.sha256`. There are no version tags; the latest build is whatever is in `main`.

Extract the archive whole. The binary, `hash.txt` and the `site` directory are one build and move together, and `hash.txt` has to stay **beside the binary**, not under the site root. Leave it behind and the process starts, then panics on the first render and serves nothing, which a proxy reports as a 502. `LEPTOS_HASH_FILE_NAME` can point at it if your layout cannot keep the two adjacent.

Install the deploy script and the unit by fetching them, never by pasting into an editor. A paste that loses line breaks still looks right and does not parse.

```sh
sudo curl -fsSL -o /usr/local/bin/deploy-webpages \
  https://raw.githubusercontent.com/takashialpha/webpages/main/deploy/deploy-webpages
sudo chmod +x /usr/local/bin/deploy-webpages
sudo curl -fsSL -o /etc/systemd/system/webpages.service \
  https://raw.githubusercontent.com/takashialpha/webpages/main/deploy/webpages.service
sudo systemctl daemon-reload
```

`deploy-webpages` then fetches the latest build, swaps it in, and rolls back if the new release does not serve its own assets.

The proxy is [Caddy](https://caddyserver.com), and its config is fetched the same way, checked before it replaces the old one, and loaded without dropping a connection. This is the whole of `/etc/caddy/Caddyfile`: on a machine with other sites, save it under another name and `import` it from there.

```sh
sudo curl -fsSL -o /etc/caddy/Caddyfile.new \
  https://raw.githubusercontent.com/takashialpha/webpages/main/deploy/Caddyfile
sudo caddy validate --adapter caddyfile --config /etc/caddy/Caddyfile.new &&
  sudo mv /etc/caddy/Caddyfile.new /etc/caddy/Caddyfile &&
  sudo systemctl reload caddy
```

The script updates the site and nothing else. When this machine's copy of the script, the unit or the proxy's config is not the one the release came with, it says so at the end, with the command that replaces it. The release's own copies are in `/opt/webpages/deploy`.

How long anything may be cached is the server's to say and not the proxy's: a year for what is named after its contents, a month for the fonts and the icons, and not at all for the pages or for something that is not there. `src/server/cache.rs` is all of it.

To do it by hand, copy the binary, `target/release/hash.txt` and `target/site` to the host, keep `hash.txt` next to the binary, and set:

```sh
export LEPTOS_OUTPUT_NAME="webpages"
export LEPTOS_SITE_ROOT="site"
export LEPTOS_SITE_ADDR="[::1]:3000"
export LEPTOS_HASH_FILES="true"
```

The server keeps no state and writes nothing, so a release directory is all it needs, and the unit gives it nothing else. It does reach out, to `api.github.com` for the GitHub numbers; if it cannot, they are left off the page. It reads one file outside its release, the art at `/opt/webpages/art.txt`, where `ART_PATH` in the unit points.

The server shuts down on SIGINT or SIGTERM, waiting for the requests in flight, and exits non zero if it fails to start. `/status` is the health check.

## Logging

Plain text to stdout, coloured only when stdout is a terminal, and with no timestamp under journald, which stamps its own. `RUST_LOG` defaults to `warn,webpages=info`, which is startup, shutdown, warnings and errors.

```sh
export RUST_LOG="webpages=debug"
```

adds a line per request with its method, path, status and duration.

## Layout

A workspace: the site at the root, the programs under `bin/`, one crate each, and what they share under `lib/`. The machine is `vm/build.sh`, what the kernel and busybox are configured with, one crate for its own commands in `vm/commands`, and in `vm/root` the files that are on it.

```
.
├── bin/         the programs
├── lib/guest/   what they need from the terminal
├── lib/home/    the files the machine and the page hand each other
├── doom/        where Doom is fetched from
├── content/     everything the site says
├── deploy/      unit, deploy script, proxy config
├── design/      what the icons, the share image and the font's extra characters are drawn from
├── songs/       the songs audium has to start with
├── vm/          the machine swagsh runs on
└── src/         the site
```

Every member takes `[workspace.lints]`, so the programs are held to the same rules as the site. `unsafe_code` is denied rather than forbidden there, because a guest has to declare and call its wasm imports; the site forbids it outright at its crate roots. `default-members` is the site alone, so a plain `cargo build` never tries to link a program for the host.

Inside `src/`, a module with enough going on has the rest beside it: `pages.rs` has one module per page, or two for the two terminals, `resume.rs` the resume's words and its print button, `server.rs` the routes, logging and shutdown, `terminal.rs` the visit and the screen a program takes, `requests.rs` what the machine asks of the page, `wasi.rs` the host state and the import object, `jukebox.rs` the player and the shelf audium has in the page. `machine.rs` puts the emulator together, `console.rs` turns what the shell prints into something to draw, and `keys.rs` turns keys into what a shell reads.

## Writing a program

A program is a `wasm32-wasip1` binary, fetched when it is run, so none of it is in the bundle until someone asks for it. The browser's own engine runs it against an import object standing in for an operating system: eight WASI calls, which is all a terminal program reaches for, and a `tty` module for what WASI has no concept of.

```
tty::cols() -> u32          tty::rows() -> u32
tty::put(x, y, ch, fg, bg)  tty::clear()
tty::key() -> i32           // -1 when nothing is waiting
```

Export `frame` to draw one frame at a time, given the milliseconds since the last and returning 0 to carry on, 1 to quit, and anything else when something went wrong, which the shell then prints. The terminal owns the loop and calls in, because WebAssembly cannot suspend a synchronous call and a program running its own loop would hold the page still. Export only `_start` and it runs to the end when opened, and what it printed is printed.

Keys arrive as the bytes a terminal would send, escape sequences included, so an arrow is `esc [ A`. `lib/guest` wraps all of this: the imports, a keyboard that puts those sequences back together, and the chrome the programs draw the same way.

To add one, make a directory under `bin/`, which the workspace and `just guests` both glob, and add it to `PROGRAMS` in `src/program.rs`, as a picture or as an app, and to the commands in `vm/commands/src/main.rs`; `just vm commands filesystem publish` puts that on the machine. The filenames carry a content hash, so a changed program gets a new URL and can be cached forever; the server reads `hash.txt` once and hands the names to the terminal.

## Fonts

The terminal is set in the IBM VGA 8x16 ROM font, what a text mode console actually draws. It comes from the [Ultimate Oldschool PC Font Pack](https://int10h.org/oldschool-pc-fonts/), about 6 KB of woff2 in `public/fonts/`, licensed [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) by VileR with the license text beside it. This copy has a few characters the ROM never had, for swagsh's logo and prompt: `design/vga.py` draws them and `just font` adds them. The fonts are cached for a month by address, so a changed one gets a new name.

The cell is 8 wide by 16 tall, so the font is only perfectly crisp at multiples of 16px: that is the shell on a phone, and from 720px up the games, at 32px. The shell there is 18px, which trades a little sharpness for being easier to read, and it follows a larger or smaller text size set in the browser. Block characters, the logo among them, are drawn as backgrounds and not as type, so they have no seams at any size. There is no bold face, because the ROM font has none; a console fakes bold with a bright colour and so does the stylesheet. The favicons and the share image are drawn from the same font. What the colours and the type are for is [DESIGN.md](DESIGN.md).

## License

Licensed under the [GNU Affero General Public License v3.0 or later](LICENSE). audium, as it is served, is under the GPL, and Doom under the GPL's version 2, but for its shareware episode, which is id Software's; `/bin/NOTICE.txt` says so and where the source of those very versions is. The machine is other people's work under their own licenses, which `/vm/NOTICE.txt` lists. The songs are in the public domain, and `/songs/NOTICE.txt` says whose they were. `/NOTICE.txt`, linked from the front page, is the way to all of them.
