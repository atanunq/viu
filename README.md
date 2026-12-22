- [Description](#description)
- [Features](#features)
- [Installation](#installation)
  - [From source (recommended)](#from-source-recommended)
  - [Binary](#binary)
  - [Packages](#packages)
    - [MacOS](#macos)
    - [Arch Linux](#arch-linux)
    - [NetBSD](#netbsd)
- [Usage](#usage)
  - [Examples](#examples)
  - [iTerm note](#iterm-note)
  - [Aspect Ratio](#aspect-ratio)
  - [Command line options](#command-line-options)

## Description

`viu` is a Rust command-line image viewer for the terminal, powered by
[`viuer`](https://github.com/atanunq/viuer). By default, it detects terminal support
and prefers Sixel, then [iTerm](https://iterm2.com/documentation-images.html),
then [Kitty](https://sw.kovidgoyal.net/kitty/graphics-protocol.html). If none of
these protocols is available, it displays the image using Unicode sub-blocks.

For block-based output, `viu` uses truecolor if `$COLORTERM` contains `truecolor`
or `24bit`, and 256 colors otherwise. See
[Terminal Color Support](https://github.com/termstandard/colors) for more on
truecolor support across terminals.

## Features

- Sixel, iTerm, Kitty, sub-block, and half-block output
- Animated GIF support
- Accept media through stdin
- Custom dimensions
- Transparent backgrounds in both block modes

## Installation

### From source (recommended)

Installation from source requires a local [Rust environment](https://www.rust-lang.org/tools/install).

```bash
git clone https://github.com/atanunq/viu.git

# Build & Install
cd viu/
cargo install --path .

# Use
viu img/giphy.gif
```

Or without cloning:

```bash
cargo install viu
```

### Binary

A precompiled binary can be downloaded from the [release
page](https://www.github.com/atanunq/viu/releases/latest).
GPG fingerprint is B195BADA40BEF20E4907A5AC628280A0217A7B0F.

### Packages

#### MacOS

Available in [`brew`](https://formulae.brew.sh/formula/viu).

```bash
brew install viu
```

#### Arch Linux

Available in [`extra/viu`](https://archlinux.org/packages/extra/x86_64/viu/).

```bash
pacman -S viu
```

#### NetBSD

Available in [`graphics/viu`](http://cdn.netbsd.org/pub/pkgsrc/current/pkgsrc/graphics/viu/README.html).

## Usage

### Examples

On a [Kitty](https://github.com/kovidgoyal/kitty) terminal:

![Kitty](img/kittydemo.gif)

On a Mac with iTerm:

![iTerm](img/iterm.png)

Using half blocks (`viu --blocks image.gif`):

![Demo](img/demo.gif)

![Demo](img/gifdemo.gif)

![Demo](img/curldemo.gif)

Ctrl-C was pressed to stop the GIFs.

When `viu` plays a GIF itself, a single GIF loops until Ctrl-C unless `--once`
or `--static` is set. When displaying multiple files or a directory, GIFs play
once.

### iTerm note

When the selected protocol is `iterm` and the input is a GIF file, `viu` sends
the original GIF to the terminal for playback. `--once`, `--static`, and
`--frame-rate` have no effect on native playback. To have `viu` control playback,
use `--blocks` or pass the GIF through standard input (`viu - < animation.gif`).

### Aspect Ratio

Width (`-w`) and height (`-h`) are measured in terminal columns and rows. If neither
is set, `viu` fits the image to the terminal. With just one size option, it preserves
the aspect ratio. Setting both requests an exact size, which may stretch the image.

### Command line options

Use `--protocol kitty`, `--protocol iterm`, `--protocol sixel`, `--protocol blocks`,
or `--protocol sub-blocks` to select output without checking terminal support.
Omit the option or use `--protocol auto` to detect a graphics protocol and fall
back to sub-blocks. Sub-blocks sample an 8×8 grid per terminal cell and use
fractional blocks and quadrants to show more detail than half blocks. If your
font doesn't display those glyphs correctly, use `--blocks` (or `-b`) to select
half blocks. These shortcuts cannot be combined with `--protocol`.
Use `-t` with either block mode to leave transparent areas unpainted. Text glyphs
cannot represent partial opacity, so edges may appear sharper than with a graphics protocol.

```
View images right from the terminal.

Usage: viu [OPTIONS] [file]...

Arguments:
  [file]...  The images to be displayed. Set to - for standard input.

Options:
  -w, --width <width>
          Resize the image to a provided width
  -h, --height <height>
          Resize the image to a provided height
  -x <x>
          X offset [default: 0]
  -y <y>
          Y offset [default: 0]
  -a, --absolute-offset
          Make the x and y offset be relative to the top left terminal corner. If not set, they are relative to the cursor's position.
  -r, --recursive
          Recurse down directories if passed one
  -b, --blocks
          Shortcut for --protocol blocks
      --protocol <protocol>
          Force a graphics protocol or auto-detect terminal support
          [default: auto] [possible values: auto, kitty, iterm, sixel, blocks, sub-blocks]
  -n, --name
          Output the file name before displaying, linked in supported Unix terminals
  -c, --caption
          Output the name of the file after displaying
  -t, --transparent
          Display transparent images with transparent background
  -f, --frame-rate <frames-per-second>
          Play the gif at a given frame rate
  -1, --once
          Loop only once through the gif
  -s, --static
          Show only the first frame of the gif
  -H, --help
          Print help information
  -V, --version
          Print version
```
