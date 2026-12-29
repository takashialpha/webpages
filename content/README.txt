SWAGSH, IN YOUR BROWSER

This is swagsh, a shell for Linux. A shell is the program that reads
what you type and runs it. Nothing here is pretending: a small Linux
is running in this tab, and you are its user, guest.

You cannot break anything. Only your home directory can be changed,
and /tmp, which is emptied when you leave.

swagsh runs what is written for sh, and most of what is written for
bash. Its settings are in ~/.config/swagsh/config.toml, each with a
note on what it does. After changing one, type: exec swagsh


ON THIS MACHINE

  busybox               common unix/linux command-line utilities:
                        ls, cp, grep and more; type it for a list
  lua                   a language, if you want to write something
  vi                    an editor; esc, then :wq saves, :q! does not
  doom                  the first episode; ctrl-c leaves
  tetris, snake         two more games; q leaves
  life, stars           two things to look at; q leaves
  free, top             the memory and processor of this machine,
                        the one in the tab and not your own


YOUR FILES

What you keep in your home directory, up to 16 MB, is here the next
time. Doom's saved games are there too, in ~/.local/share/doom.
Reset it all at: https://takashialpha.com/storage


THE NETWORK

It is your browser. This gets a page or a file with it:

  wget -qO- https://api.github.com/repos/takashialpha/swagsh

A browser only lets one site read another that agrees to it. GitHub's
API and raw files do, and most do not: that is what "502 Fetch Error"
means. ping asks for a web page too, since a browser has no other way:
its times are those of a visit, and only a web server answers.


WHO MADE THIS

I am takashialpha, and I wrote swagsh in Rust. It is free software,
under the GPL, version 3 or later. To have it on your own Linux:

  cargo install swagsh --locked

swagsh       https://github.com/takashialpha/swagsh
this site    https://github.com/takashialpha/webpages
me           https://takashialpha.com

The rest of the machine is other people's work, Linux and busybox
above all: https://takashialpha.com/vm/NOTICE.txt
