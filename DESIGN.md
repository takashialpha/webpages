# Design

The rules the site is drawn by. The values are in `style/main.css`; this says what they are for. A page, a card or an image that needs a colour takes one from here, by its name, and one that seems to need a new colour is probably using the wrong name.

## Colour

A colour means one thing everywhere. There is one palette, and paper gives its own values for the printed resume.

| name | means | which is |
| --- | --- | --- |
| `--bg` | the background | black |
| `--fg` | text | light grey |
| `--bright` | headings, names, what was typed | white |
| `--dim` | text that matters less: labels, notes, timestamps | grey |
| `--line` | borders and rules, never text | dark grey |
| `--accent` | the site's own colour: section headings, swagsh, buttons, "ok", the icon | soft green |
| `--link` | a link in running text | cyan |
| `--audium` | audium, on its card: the accent of its own default theme | light blue |
| `--dir` | a directory in `ls`, blue in the shell | blue |
| `--err` | errors, "failing" | red |
| `--c0` to `--c15` | the sixteen a program draws with | the VGA hardware colours |

The numbered colours belong to the programs in `bin/`. The shell picks from the same sixteen, and there they are the names above, by what a shell means with them: its green is `--accent`, its red `--err`, its cyan `--link`, its blue `--dir`, its greys `--fg` and `--dim`. Its yellow and magenta are the bright ones. A page borrows two: `--c11` for "degraded", and `--c12` for the big numbers on the front page.

The icon and the share image are drawn from these too: the mark is `--accent` on `--bg`. There is no colour that is only theirs.

The accent is on every page, so it has to be easy to look at: a soft colour, never a fully saturated one. That is why it is not the console's own green.

## Contrast

- Text is at least 4.5:1 against the background, on paper too. `--dim` is the one to check, since it is the darkest.
- Large text, 24px and up, may go down to 3:1.
- `--line` is free of this because it never holds words.
- Colour is never the only sign of anything. A state has a word beside its dot.

## Type

- Pages are set in Fira Sans, 400 and 600.
- The tty, the numbers and the mark are set in the VGA font, at multiples of 16px, where it is sharp. There are two exceptions: the shell from 720px up is 18px, because it is a lot to read, and the ASCII art shrinks to fit a narrow screen.

## Words

- Lower case for headings and labels on the pages. The resume's sentences are ordinary ones.
- A page's title is `takashialpha · ` and what the page is. `src/seo.rs` puts it together.
- Every page has one `h1`, a description of its own, and a way back to the front page.

## The icon and the share image

The icons in `public/` are drawn by `design/icons.py`, which takes the accent from the stylesheet. After changing the accent, run `just icons` and `just og`.

`public/og.png` is drawn from `design/og.html`, which uses the site's stylesheet. After changing either, run `just og`, look at the result, and raise the number on the image's address in `src/seo.rs`, because everything that shows the image caches it by address.
