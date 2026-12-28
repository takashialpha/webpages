SWAGSH, IN YOUR BROWSER

This is swagsh, a shell for Linux. A shell is the program that reads
what you type and runs it. Nothing here is pretending: a small Linux
is running in this tab, and you are its user, guest.

You cannot break anything. Only your home directory can be changed,
and /tmp, which is emptied when you leave.


FIRST STEPS

Type a command and press enter.

  ls                    what is in this directory
  cat FILE              print a file
  cd DIRECTORY          go to a directory; cd alone goes home
  pwd                   where you are
  mkdir NAME            make a directory
  cp FROM TO            copy a file
  mv FROM TO            move or rename one
  rm FILE               delete one, for good
  nano FILE             edit one; the keys are at the bottom
  less FILE             read a long one; q closes it


swagsh runs what is written for sh, and most of what is written for
bash. Its settings are in ~/.config/swagsh/config.toml, each with a
note on what it does. After changing one, type: exec swagsh


ON THIS MACHINE

  vi  jq  lua  htop     another editor, a reader of JSON, a language,
                        and what is running
  audium                my music player, with a few songs in it
  doom                  the first episode; ctrl-c leaves
  tetris  snake         two more games; q leaves
  life  stars           two things to look at; q leaves
  free  top             the memory and processor of this machine,
                        which is a small one, not yours


YOUR FILES

What you keep in your home directory, up to 16 MB, is here the next
time. It stays in your browser and is never sent anywhere. To delete
it and start over: https://takashialpha.com/storage

audium's and doom's files are there too, where any Linux has them:

  ~/.config/audium      audium's settings, once you change one
  ~/.local/share        its playlists, and doom's saved games

The songs you add to audium are not, since they are too large.


THE NETWORK

It is your browser. This gets a page or a file with it:

  wget -qO- https://api.github.com/repos/takashialpha/swagsh | jq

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
