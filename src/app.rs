use crate::config::Config;
use crossterm::terminal::{Clear, ClearType};
use crossterm::{cursor, execute};
use image::{codecs::gif::GifDecoder, AnimationDecoder, DynamicImage};
use std::fs;
use std::io::{
    stdin, stdout, BufRead, BufReader, Cursor, Error, ErrorKind, IsTerminal, Read, Seek, Write,
};
use std::sync::mpsc;
use std::{thread, time::Duration};
use viuer::{Protocol, ViuResult};

type TxRx<'a> = (&'a mpsc::Sender<bool>, &'a mpsc::Receiver<bool>);

// TODO: Create a viu-specific result and error types, do not reuse viuer's
pub fn run(mut conf: Config) -> ViuResult {
    //create two channels so that ctrlc-handler and the main thread can pass messages in order to
    // communicate when printing must be stopped without distorting the current frame
    let (tx_ctrlc, rx_print) = mpsc::channel();
    let (tx_print, rx_ctrlc) = mpsc::channel();

    //handle Ctrl-C in order to clean up after ourselves
    ctrlc::set_handler(move || {
        //if ctrlc is received tell the infinite gif loop to stop drawing
        // or stop the next file from being drawn
        tx_ctrlc
            .send(true)
            .expect("Could not send signal to stop drawing.");
        //a message will be received when that has happened so we can clear leftover symbols
        let _ = rx_ctrlc
            .recv()
            .expect("Could not receive signal to clean up terminal.");

        if let Err(e) = execute!(stdout(), Clear(ClearType::FromCursorDown)) {
            if e.kind() == ErrorKind::BrokenPipe {
                //Do nothing. Output is probably piped to `head` or a similar tool
            } else {
                panic!("{}", e);
            }
        }
        std::process::exit(0);
    })
    .map_err(|_| Error::other("Could not setup Ctrl-C handler."))?;

    //TODO: handle multiple files
    //read stdin if only one parameter is passed and it is "-"
    if conf.files.len() == 1 && conf.files[0] == "-" {
        let stdin = stdin();
        let mut handle = stdin.lock();

        let mut buf: Vec<u8> = Vec::new();
        let _ = handle.read_to_end(&mut buf)?;
        let cursor = Cursor::new(&buf);

        //TODO: print_from_file if data is a gif and terminal is iTerm
        if try_print_gif(&conf, cursor, (&tx_print, &rx_print)).is_err() {
            //If stdin data is not a gif, treat it as a regular image

            let img = image::load_from_memory(&buf)?;
            viuer::print(&img, &conf.viuer_config)?;
        };

        Ok(())
    } else {
        view_passed_files(&mut conf, (&tx_print, &rx_print))
    }
}

fn view_passed_files(conf: &mut Config, (tx, rx): TxRx) -> ViuResult {
    //loop throught all files passed
    for filename in &conf.files {
        //check if Ctrl-C has been received. If yes, stop iterating
        if rx.try_recv().is_ok() {
            return tx
                .send(true)
                .map_err(|_| Error::other("Could not send signal to clean up.").into());
        };
        //if it's a directory, stop gif looping because there will probably be more files
        if fs::metadata(filename)?.is_dir() {
            conf.loop_gif = false;
            view_directory(conf, filename, (tx, rx))?;
        }
        //if a file has been passed individually and fails, propagate the error
        else {
            view_file(conf, filename, (tx, rx))?;
        }
    }
    Ok(())
}

fn view_directory(conf: &Config, dirname: &str, (tx, rx): TxRx) -> ViuResult {
    for dir_entry_result in fs::read_dir(dirname)? {
        //check if Ctrl-C has been received. If yes, stop iterating
        if rx.try_recv().is_ok() {
            return tx
                .send(true)
                .map_err(|_| Error::other("Could not send signal to clean up.").into());
        };
        let dir_entry = dir_entry_result?;

        //check if the given file is a directory
        if let Some(path_name) = dir_entry.path().to_str() {
            //if -r is passed, continue down
            if conf.recursive && dir_entry.metadata()?.is_dir() {
                view_directory(conf, path_name, (tx, rx))?;
            }
            //if it is a regular file, viu it, but do not exit on error
            else {
                let _ = view_file(conf, path_name, (tx, rx));
            }
        } else {
            eprintln!("Could not get path name, skipping...");
            continue;
        }
    }

    Ok(())
}

fn file_url(filename: &str) -> Option<String> {
    let path = fs::canonicalize(filename).ok()?;
    let mut url = String::from("file://");
    for &byte in path.as_os_str().as_encoded_bytes() {
        // Keep URL-unreserved characters and '/' path separators literal;
        // percent-encode everything else so it stays part of the filename.
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~' | b'/') {
            url.push(char::from(byte));
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    Some(url)
}

fn write_file_name(
    output: &mut impl Write,
    filename: &str,
    hyperlink: bool,
) -> std::io::Result<()> {
    let url = if cfg!(unix) && hyperlink {
        file_url(filename)
    } else {
        None
    };

    // Keep control characters in the label from being interpreted by the terminal.
    let label = filename.replace(char::is_control, "�");
    match url {
        Some(url) => writeln!(output, "\x1b]8;;{url}\x1b\\{label}\x1b]8;;\x1b\\:"),
        None => writeln!(output, "{label}:"),
    }
}

fn view_file(conf: &Config, filename: &str, (tx, rx): TxRx) -> ViuResult {
    if conf.name {
        let mut output = stdout().lock();
        let hyperlink = output.is_terminal();
        write_file_name(&mut output, filename, hyperlink)?;
    }
    let mut file_in = fs::File::open(filename)?;

    // Read some of the first bytes to guess the image format
    let mut format_guess_buf: [u8; 20] = [0; 20];
    let _ = file_in.read(&mut format_guess_buf)?;
    // Reset the cursor
    file_in.seek(std::io::SeekFrom::Start(0))?;

    // Send the original GIF to the iTerm backend so the terminal can animate it.
    // Use the same protocol selection as printing, including explicit overrides.
    if matches!(
        image::guess_format(&format_guess_buf),
        Ok(image::ImageFormat::Gif)
    ) && conf.viuer_config.resolved_protocol() == Protocol::ITerm
    {
        viuer::print_from_file(filename, &conf.viuer_config)?;
    } else {
        let result = try_print_gif(conf, BufReader::new(file_in), (tx, rx));
        //the provided image is not a gif so try to view it
        if result.is_err() {
            viuer::print_from_file(filename, &conf.viuer_config)?;
        }
    }
    if conf.caption {
        println!("{}", filename);
    }

    Ok(())
}

fn try_print_gif<R>(conf: &Config, input_stream: R, (tx, rx): TxRx) -> ViuResult
where
    R: Read + BufRead + Seek,
{
    // Decode before resolving the protocol so non-GIF inputs don't trigger terminal probes here.
    let frames = GifDecoder::new(input_stream)?
        .into_frames()
        .collect_frames()?;
    let protocol = conf.viuer_config.resolved_protocol();
    // Cache half-block samples for opaque output. Other modes render from
    // the original frame, including alpha-aware filtering with --transparent.
    let resize_frames = protocol == Protocol::Blocks && !conf.viuer_config.transparent;
    let frames: Vec<_> = frames
        .into_iter()
        .map(|frame| {
            let delay = Duration::from(frame.delay());
            let img = DynamicImage::ImageRgba8(frame.into_buffer());
            let img = if resize_frames {
                viuer::resize(&img, conf.viuer_config.width, conf.viuer_config.height)
            } else {
                img
            };
            (delay, img)
        })
        .collect();

    let mut print_config = conf.viuer_config.clone();
    if let Some((_, frame)) = frames.first().filter(|_| resize_frames) {
        // Cached frames are already fitted, with up to two sample rows per terminal cell.
        print_config.width = Some(frame.width());
        print_config.height = Some(frame.height().div_ceil(2));
    }

    'infinite: loop {
        let mut iter = frames.iter().peekable();
        while let Some((delay, frame)) = iter.next() {
            let (_print_width, print_height) = viuer::print(frame, &print_config)?;

            if conf.static_gif {
                break 'infinite;
            }

            thread::sleep(match conf.frame_duration {
                None => *delay,
                Some(duration) => duration,
            });

            //if ctrlc is received then respond so the handler can clear the
            // terminal from leftover colors
            if rx.try_recv().is_ok() {
                return tx
                    .send(true)
                    .map_err(|_| Error::other("Could not send signal to clean up.").into());
            };

            //keep replacing old pixels as the gif goes on so that scrollback
            // buffer is not filled (do not do that if it is the last frame of the gif
            // or a couple of files are being processed)
            if iter.peek().is_some() || conf.loop_gif {
                // viuer returns the printed height in terminal rows.
                if let Err(e) = execute!(stdout(), cursor::MoveUp(print_height as u16)) {
                    if e.kind() == ErrorKind::BrokenPipe {
                        //Stop printing. Output is probably piped to `head` or a similar tool
                        break 'infinite;
                    } else {
                        return Err(e.into());
                    }
                }
            }
        }
        if !conf.loop_gif {
            break 'infinite;
        }
    }
    Ok(())
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn file_name_link_encodes_the_target_and_keeps_the_label() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("image #%雪.png");
        fs::File::create(&path).unwrap();
        let filename = path.to_str().unwrap();
        let plain = format!("{filename}:\n");

        let mut output = Vec::new();
        write_file_name(&mut output, filename, true).unwrap();
        if cfg!(unix) {
            let line = std::str::from_utf8(&output).unwrap();
            let (target, label) = line
                .strip_prefix("\x1b]8;;file://")
                .unwrap()
                .split_once("\x1b\\")
                .unwrap();
            assert!(target.ends_with("/image%20%23%25%E9%9B%AA.png"));
            assert_eq!(label, format!("{filename}\x1b]8;;\x1b\\:\n"));
        } else {
            assert_eq!(output, plain.as_bytes());
        }

        output.clear();
        write_file_name(&mut output, filename, false).unwrap();
        assert_eq!(output, plain.as_bytes());
    }

    #[test]
    fn test_view_without_extension() {
        let conf = Config::test_config();
        let (tx, rx) = mpsc::channel();
        view_file(&conf, "img/bfa", (&tx, &rx)).unwrap();
    }
}
