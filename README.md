# my webpages

[![live at takashialpha.com](https://img.shields.io/badge/live-takashialpha.com-a6e3a1?style=flat-square&labelColor=11111b)](https://takashialpha.com)
[![Leptos](https://img.shields.io/badge/Leptos-ef3939?style=flat-square&labelColor=11111b)](https://github.com/leptos-rs/leptos)
[![Axum](https://img.shields.io/badge/Axum-cba6f7?style=flat-square&labelColor=11111b)](https://github.com/tokio-rs/axum)

My personal site, live at **[takashialpha.com](https://takashialpha.com)**. It opens on a front page, and from there into a tty at `/tty`: a login banner, and everything after that is typed. Rust on [Leptos](https://github.com/leptos-rs/leptos) and [Axum](https://github.com/tokio-rs/axum), rendered on the server and hydrated in the browser.

The pages are listed once, in the app's route table. The server serves exactly those and the sitemap lists exactly those. They are built as Leptos islands: every page is the server's markup, and only the terminal runs in the browser, so it is the whole wasm bundle and `/tty` is the only page that loads it. `exit` in the tty goes back to the front page.

Why any of it works the way it does is in the code, next to the thing it explains. This file is what the site does and how to run it.

## What it does

**A shell.** `help` lists the commands, generated from the registry rather than written out, so it cannot fall behind. Each command declares the options and operands it takes, and that one declaration is what gets enforced, what `help <command>` prints, and what Tab offers. Every command takes `-h`.

The line editor answers the readline bindings you would expect: `ctrl-c` abandons the line, `ctrl-l` clears the screen and keeps what you were typing, `ctrl-d` leaves the terminal on an empty line, `ctrl-a`, `ctrl-e`, `ctrl-u` and `ctrl-k` move to the ends and cut to them. `ctrl-w` and `ctrl-n` are missing because browsers keep those for themselves. Tab completes command names, paths and options, and offers only what would actually work: `cd` is given directories, a command that takes no operands is given nothing. On a touch device a row of tab, up and down keys sits under the screen, since a phone keyboard has none of them.

`date` and `server` answer with the server's clock rather than the browser's, so a skewed laptop still shows the right time. `server` lists what runs at takashialpha.com and how long each has been up, from the list in `src/status.rs`, where each service also says how it is checked; the status page reads the same list.

The login banner ends the way ssh's does, with the time and your public address. The address is the one Cloudflare passes along in `CF-Connecting-IP`; it is put on your page and kept nowhere, and without that header, as in a local run, the line is left out.

**A home directory.** Everything the site says lives in `content/` as plain text.

```
~
├── bin/         programs
└── README.md    the GitHub profile's README
```

`README.md` is the [profile README](https://github.com/takashialpha/takashialpha) trimmed down for a console: no HTML, images or emoji, one paragraph to a line so it wraps to the screen, and bare URLs, which the terminal makes clickable. `content/intro.txt` is the paragraph the front page opens on and its meta description. `src/fs.rs` maps the files into the tree that `ls`, `cat`, `cd` and completion all walk, so adding a section is a new file and one line in `ROOT`, never a new command. There is no root directory: paths are relative, or start at `~`.

**Programs.** `~/bin` holds `life`, `snake`, `tetris` and `stars`. Run one by its path, `bin/tetris` or `./bin/tetris`; a bare `tetris` will not do, because there is no `PATH` to find it on. A program takes the whole terminal, draws into a grid of cells, and hands the scrollback back untouched when it exits. `q` or `ctrl-c` leaves, and the terminal answers both itself, so nothing that draws can trap you. Every key a program answers is named in its own status bar.

Typing something that is not a command gets a shell's answer rather than one catch-all message: `Is a directory`, `Is a file`, `No such file or directory` for a path that is not there, `command not found` for a bare word, each with the command that would have worked under it.

**Themes.** `theme` lists the palettes, `theme <name>` switches. Programs draw in the sixteen colours a console has and the stylesheet resolves them, so they follow the palette without knowing palettes exist.

**A feed on the front page.** Read off things rather than posted. The GitHub card has the past year's commit count and the stars on the pinned repositories, which the server asks GitHub for every six hours and keeps in memory; the pinned repositories are listed in `src/server/github.rs`, since pins are only in GitHub's GraphQL API, which wants a token. The art card is some ASCII art of mine, read off the server's disk from `ART_PATH` on every render, so editing the file is how it changes. An item with nothing to show is left out rather than shown empty.

**A status page.** `/status` lists the services, how long each has been up and what it runs, then what the server finds when it checks itself: the site root, the hash file, GitHub. It is also the health check: it answers 503 when a check finds the site broken, it is never cached, and the deploy script's last check is that it answers 200. It asks search engines to leave it out, and the sitemap does.

**A resume.** `/resume` lays it out for a screen and, through the print styles, for paper: its "download pdf" button is the browser's own print dialog, so the PDF is made by the visitor's browser and never by the server. `resume` in the tty prints the same words. Both read `src/resume.rs`, so they cannot disagree.

**A 404 that says so.** Any path that is not a page answers 404 with a page naming what was asked for and a way back.

## Running it

The tools:

```sh
cargo install cargo-leptos cargo-shear just
```

Build with the latest stable Rust: webpages tracks the stable channel rather than supporting a minimum version, and uses new language features as they land. `rust-toolchain.toml` pins the channel to `stable` and lists the two wasm targets, and rustup fetches whatever is missing on first use. If cargo reports your toolchain is too old, run `rustup update stable`. `rust-version` in `Cargo.toml` is the stable of the day, not a support floor, and is raised to the new stable whenever the channel moves.

Then:

```sh
just serve   # build the programs, then serve on [::1]:3000
just build   # release build into target/release and target/site
just check   # what CI runs: fmt, clippy for ssr, hydrate and the programs, unused deps, build
```

`just --list` has the rest. The address comes from `site-addr` in `Cargo.toml`, or `LEPTOS_SITE_ADDR`.

One site takes two builds, because the programs compile for a different target. `just guests` builds them, hashes their filenames and writes `public/bin/hash.txt`, and cargo-leptos copies that into the site. Build with `just build` rather than `cargo leptos build` on its own, or `bin/` ships empty and every program 404s when it is run.

## Deploying

Every push to `main` publishes a rolling [`build`](https://github.com/takashialpha/webpages/releases/tag/build) release with `webpages-x86_64-linux.tar.gz` and its `.sha256`. There are no version tags; the latest build is whatever is in `main`.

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

`deploy-webpages` then fetches the latest build, swaps it in, and rolls back if the new release does not serve its own assets. The proxy config is in `deploy/` too.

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

A workspace: the site at the root, the programs under `bin/`, one crate each, and what they share under `lib/`.

```
.
├── bin/         the programs
├── lib/guest/   what they need from the terminal
├── content/     everything the site says
├── deploy/      unit, deploy script, proxy config
├── design/      what the icons and the share image are drawn from
└── src/         the site
```

Every member takes `[workspace.lints]`, so the programs are held to the same rules as the site. `unsafe_code` is denied rather than forbidden there, because a guest has to declare and call its wasm imports; the site forbids it outright at its crate roots. `default-members` is the site alone, so a plain `cargo build` never tries to link a program for the host.

Inside `src/`, a module with enough going on has the rest beside it: `pages.rs` has one module per page, `resume.rs` the resume's words and its print button, `server.rs` the routes, logging and shutdown, `terminal.rs` the login banner, the line editor, the alternate screen and the rendering, `wasi.rs` the host state and the import object, `commands.rs` the registry with the functions grouped by what they touch.

## Writing a program

A program is a `wasm32-wasip1` binary, fetched when it is run, so none of it is in the bundle until someone asks for it. The browser's own engine runs it against an import object standing in for an operating system: seven WASI calls, which is all a terminal program reaches for, and a `tty` module for what WASI has no concept of.

```
tty::cols() -> u32          tty::rows() -> u32
tty::put(x, y, ch, fg, bg)  tty::clear()
tty::key() -> i32           // -1 when nothing is waiting
```

Export `frame(elapsed: f32) -> i32` to draw one frame at a time, returning non zero to quit. The terminal owns the loop and calls in, because WebAssembly cannot suspend a synchronous call and a program running its own loop would hold the page still. Export only `_start` and it runs to the end when opened, with whatever it printed going into the scrollback.

Keys arrive as the bytes a terminal would send, escape sequences included, so an arrow is `esc [ A`. `lib/guest` wraps all of this: the imports, a keyboard that puts those sequences back together, and the chrome the programs draw the same way.

To add one, make a directory under `bin/`; the workspace and `just guests` both glob it. The filenames it builds carry a content hash, so a changed program gets a new URL and can be cached forever; the server reads `hash.txt` at startup and stamps the names onto the document for the browser to read back.

## Fonts

The page is set in the IBM VGA 8x16 ROM font, what a text mode console actually draws. It comes from the [Ultimate Oldschool PC Font Pack](https://int10h.org/oldschool-pc-fonts/), about 6 KB of woff2 in `public/fonts/`, licensed [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/) by VileR with the license text beside it.

The cell is 8 wide by 16 tall, so the font is only crisp at multiples of 16px and the type scale is pinned to them: 16px on a phone, 32px from 720px up. On a 1280x800 screen that comes out at exactly 80 columns by 25 rows. There is no bold face, because the ROM font has none; a console fakes bold with a bright colour and so does the stylesheet. The favicons and the share image are drawn from the same font. What the colours and the type are for is [DESIGN.md](DESIGN.md).

## License

Licensed under the [GNU Affero General Public License v3.0 or later](LICENSE).
