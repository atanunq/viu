use base64::{engine::general_purpose::STANDARD, Engine};
use image::{codecs::gif::GifEncoder, DynamicImage, Frame, ImageFormat, Rgba, RgbaImage};
use std::fs;
use std::io::{Cursor, Write};
use std::process::{Command, Output, Stdio};

fn viu() -> Command {
    // Cargo sets this to the path of the viu binary it built for integration tests.
    Command::new(env!("CARGO_BIN_EXE_viu"))
}

fn print_png_from_stdin(args: &[&str]) -> Output {
    // At 2×2 cells, the bottom eighth of each sub-block cell has a distinct color.
    // A solid color would tie across glyphs and select the half block instead.
    let image = RgbaImage::from_fn(16, 16, |_, y| {
        if y % 8 == 7 {
            Rgba([255, 0, 0, 255])
        } else {
            Rgba([0, 0, 255, 255])
        }
    });
    let mut png = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(image)
        .write_to(&mut png, ImageFormat::Png)
        .unwrap();
    print_from_stdin(args, png.get_ref())
}

fn print_from_stdin(args: &[&str], input: &[u8]) -> Output {
    let mut child = viu()
        .args(args)
        .args(["-w", "2", "-h", "2", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    stdin.write_all(input).unwrap();
    drop(stdin);

    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "viu {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    output
}

#[test]
fn forced_protocols_print_the_requested_output() {
    for (protocol, marker) in [
        ("kitty", "\x1b_G"),
        ("iterm", "\x1b]1337;File="),
        ("sixel", "\x1bP9;1;0q"),
        ("blocks", "▄"),
        ("sub-blocks", "▁"),
    ] {
        let output = print_png_from_stdin(&["--protocol", protocol]);
        let stdout = std::str::from_utf8(&output.stdout).unwrap();
        assert!(
            stdout.contains(marker),
            "unexpected {protocol} output: {stdout:?}"
        );
    }
}

#[test]
fn block_shortcuts_match_the_explicit_protocol() {
    let blocks = print_png_from_stdin(&["--protocol", "blocks"]);
    for shortcut in ["-b", "--blocks"] {
        assert_eq!(print_png_from_stdin(&[shortcut]).stdout, blocks.stdout);
    }
}

#[test]
fn rejects_invalid_or_conflicting_protocol_flags() {
    for (args, message) in [
        (&["--protocol", "unknown"][..], "invalid value"),
        (
            &["--blocks", "--protocol", "kitty"][..],
            "cannot be used with",
        ),
    ] {
        let output = viu().args(args).arg("-").output().unwrap();
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            stderr.contains(message),
            "unexpected error for {args:?}: {stderr}"
        );
    }
}

#[test]
fn rejects_zero_frame_rate() {
    let output = viu().args(["--frame-rate", "0", "-"]).output().unwrap();
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("invalid value"),
        "unexpected error: {stderr}"
    );
    assert!(
        stderr.contains("--frame-rate"),
        "unexpected error: {stderr}"
    );
}

#[test]
fn forced_iterm_sends_a_gif_file_as_one_original_payload() {
    let mut gif = Vec::new();
    {
        let mut encoder = GifEncoder::new(&mut gif);
        for color in [Rgba([255, 0, 0, 255]), Rgba([0, 0, 255, 255])] {
            encoder
                .encode_frame(Frame::new(RgbaImage::from_pixel(2, 2, color)))
                .unwrap();
        }
    }
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("animation.gif");
    fs::write(&path, &gif).unwrap();

    // If native GIF output regresses, --once keeps manual playback from looping forever.
    let output = viu()
        .args(["--protocol", "iterm", "--once"])
        .arg(path)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );

    let stdout = std::str::from_utf8(&output.stdout).unwrap();
    let (_, payload) = stdout
        .strip_prefix("\x1b]1337;File=")
        .and_then(|sequence| sequence.split_once(':'))
        .expect("expected an iTerm inline image");
    let (encoded, trailing) = payload
        .split_once('\x07')
        .expect("expected a complete payload");
    assert_eq!(encoded, STANDARD.encode(&gif));
    assert!(
        trailing.trim().is_empty(),
        "unexpected output after the GIF: {trailing:?}"
    );
}

#[test]
fn detailed_protocols_keep_the_same_pixels_in_a_gif_frame_as_in_a_png() {
    // Narrow stripes lose detail if the frame is resized to half-block dimensions first.
    let frame = RgbaImage::from_fn(8, 8, |x, _| {
        if x % 2 == 0 {
            Rgba([255, 0, 0, 255])
        } else {
            Rgba([0, 0, 255, 255])
        }
    });
    let mut gif = Vec::new();
    GifEncoder::new(&mut gif)
        .encode_frame(Frame::new(frame.clone()))
        .unwrap();
    let mut png = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(frame)
        .write_to(&mut png, ImageFormat::Png)
        .unwrap();

    for protocol in ["sixel", "sub-blocks"] {
        let gif_output = print_from_stdin(&["--protocol", protocol, "--static"], &gif);
        let png_output = print_from_stdin(&["--protocol", protocol], png.get_ref());
        assert!(
            gif_output.stdout == png_output.stdout,
            "{protocol} rendered the same pixels differently for a GIF frame and a PNG"
        );
    }
}

#[test]
fn transparent_half_blocks_match_for_gif_and_png() {
    let frame = RgbaImage::from_fn(11, 12, |x, y| {
        if (y / 3..y / 3 + 6).contains(&x) {
            Rgba([255, 0, 0, 255])
        } else {
            Rgba([255, 255, 255, 0])
        }
    });
    let mut gif = Vec::new();
    GifEncoder::new(&mut gif)
        .encode_frame(Frame::new(frame.clone()))
        .unwrap();
    let mut png = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(frame)
        .write_to(&mut png, ImageFormat::Png)
        .unwrap();

    let gif_output = print_from_stdin(&["--blocks", "-t", "--static"], &gif);
    let png_output = print_from_stdin(&["--blocks", "-t"], png.get_ref());
    assert_eq!(gif_output.stdout, png_output.stdout);
}
