use clap::ArgMatches;
use std::time::Duration;
use viuer::{Config as ViuerConfig, Protocol};

pub struct Config<'a> {
    pub files: Vec<&'a str>,
    pub loop_gif: bool,
    pub name: bool,
    pub caption: bool,
    pub recursive: bool,
    pub static_gif: bool,
    pub viuer_config: ViuerConfig,
    pub frame_duration: Option<Duration>,
}

impl<'a> Config<'a> {
    pub fn new(matches: &'a ArgMatches) -> Config<'a> {
        let width = matches.get_one("width").cloned();
        let height = matches.get_one("height").cloned();

        let files: Vec<&str> = matches
            .get_many::<String>("file")
            .unwrap_or_default()
            .map(|s| s.as_str())
            .collect();

        let absolute_offset = matches.get_flag("absolute-offset");
        let x: u16 = matches
            .get_one("x")
            .cloned()
            .expect("X offset must be present");
        let y: i16 = matches
            .get_one("y")
            .cloned()
            .expect("Y offset must be present");

        // `--blocks` is shorthand for `--protocol blocks`; `None` leaves detection to viuer.
        let protocol = if matches.get_flag("blocks") {
            Some(Protocol::Blocks)
        } else {
            match matches.get_one::<String>("protocol").map(String::as_str) {
                Some("kitty") => Some(Protocol::Kitty),
                Some("iterm") => Some(Protocol::ITerm),
                Some("sixel") => Some(Protocol::Sixel),
                Some("blocks") => Some(Protocol::Blocks),
                Some("sub-blocks") => Some(Protocol::SubBlocks),
                Some("auto") => None,
                _ => unreachable!("clap validates the protocol and defaults to auto"),
            }
        };
        let transparent = matches.get_flag("transparent");

        let viuer_config = ViuerConfig {
            width,
            height,
            x,
            y,
            transparent,
            absolute_offset,
            protocol,
            // preserve_aspect_ratio: true,
            ..Default::default()
        };

        let frame_duration: Option<Duration> = matches
            .get_one::<u8>("frames-per-second")
            .cloned()
            .map(|f| Duration::from_secs_f32(1.0 / f as f32));

        let once = matches.get_flag("once");
        let static_gif = matches.get_flag("static");
        let loop_gif = files.len() <= 1 && !once;

        Config {
            files,
            loop_gif,
            name: matches.get_flag("name"),
            caption: matches.get_flag("caption"),
            recursive: matches.get_flag("recursive"),
            static_gif,
            viuer_config,
            frame_duration,
        }
    }
    #[cfg(test)]
    pub fn test_config() -> Config<'a> {
        Config {
            files: vec![],
            loop_gif: true,
            name: false,
            caption: false,
            recursive: false,
            static_gif: false,
            viuer_config: ViuerConfig {
                absolute_offset: false,
                protocol: Some(Protocol::Blocks),
                ..Default::default()
            },
            frame_duration: None,
        }
    }
}
