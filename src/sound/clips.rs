//! Every sound there is, compiled into the executable. `art/sounds/make.py` makes the files.

/// Samples per second in the files.
pub const RATE: u32 = 32_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Roll,
    Wallride,
    Jump,
    Leap,
    Land,
    Shot,
    Hit,
    SlimeHop,
    SlimeSwell,
    SlimePop,
    Spark,
    Explosion,
    Pickup,
    Hurt,
    Wipeout,
}

struct Clip {
    file: &'static [u8],
    /// The files are all about equally loud, so this is what sets them apart.
    gain: f32,
    /// How many can be heard at once. This is what keeps 250 Slimes bearable.
    most: usize,
}

macro_rules! clip {
    ($name:literal, $gain:literal, $most:literal) => {
        Clip {
            file: include_bytes!(concat!("../../assets/sounds/", $name, ".wav")),
            gain: $gain,
            most: $most,
        }
    };
}

impl Sound {
    pub const ALL: [Sound; 15] = [
        Sound::Roll,
        Sound::Wallride,
        Sound::Jump,
        Sound::Leap,
        Sound::Land,
        Sound::Shot,
        Sound::Hit,
        Sound::SlimeHop,
        Sound::SlimeSwell,
        Sound::SlimePop,
        Sound::Spark,
        Sound::Explosion,
        Sound::Pickup,
        Sound::Hurt,
        Sound::Wipeout,
    ];

    fn clip(self) -> Clip {
        match self {
            // These two go on for as long as someone does it, so there is one per player.
            Sound::Roll => clip!("roll", 0.32, 4),
            Sound::Wallride => clip!("wallride", 0.26, 4),
            Sound::Jump => clip!("jump", 0.40, 4),
            Sound::Leap => clip!("leap", 0.50, 4),
            Sound::Land => clip!("land", 0.55, 4),
            Sound::Shot => clip!("shot", 0.42, 4),
            Sound::Hit => clip!("hit", 0.50, 3),
            Sound::SlimeHop => clip!("slime_hop", 0.16, 3),
            Sound::SlimeSwell => clip!("slime_swell", 0.30, 2),
            Sound::SlimePop => clip!("slime_pop", 0.55, 3),
            Sound::Spark => clip!("spark", 0.45, 2),
            Sound::Explosion => clip!("explosion", 0.60, 3),
            Sound::Pickup => clip!("pickup", 0.45, 2),
            Sound::Hurt => clip!("hurt", 0.65, 2),
            Sound::Wipeout => clip!("wipeout", 0.60, 1),
        }
    }

    pub fn gain(self) -> f32 {
        self.clip().gain
    }

    pub fn most(self) -> usize {
        self.clip().most
    }

    /// From -1 to 1. The files are as `make.py` writes them: 44 bytes about the format, and
    /// then one channel of 16-bit samples.
    pub fn samples(self) -> Vec<f32> {
        let (samples, _) = self.clip().file[44..].as_chunks::<2>();
        let sample = |&bytes| i16::from_le_bytes(bytes) as f32 / 32768.0;
        samples.iter().map(sample).collect()
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, fs, path::Path};

    use super::*;

    #[test]
    fn the_files_are_what_the_game_expects() {
        for sound in Sound::ALL {
            let file = sound.clip().file;
            let number = |at: usize| u32::from_le_bytes(file[at..at + 4].try_into().unwrap());
            assert_eq!((&file[..4], &file[36..40]), (&b"RIFF"[..], &b"data"[..]));
            assert_eq!(number(20), 0x0001_0001, "plain samples, one channel");
            assert_eq!(number(24), RATE);
            assert_eq!(number(32), 0x0010_0002, "16 bits");
            assert_eq!(number(40) as usize, file.len() - 44);
        }
    }

    #[test]
    fn nothing_clips_clicks_or_is_silent() {
        for sound in Sound::ALL {
            let samples = sound.samples();
            let count = samples.len() as f32;
            let peak = samples.iter().fold(0.0f32, |peak, s| peak.max(s.abs()));
            let average = samples.iter().sum::<f32>() / count;
            let power = samples.iter().map(|s| s * s).sum::<f32>() / count;
            assert!((0.7..0.9).contains(&peak), "{sound:?} peaks at {peak}");
            assert!(average.abs() < 0.01, "{sound:?} is off centre: {average}");
            assert!(power.sqrt() > 0.05, "{sound:?} is too quiet: {power}");

            let (first, last) = (samples[0], samples[samples.len() - 1]);
            if matches!(sound, Sound::Roll | Sound::Wallride) {
                // Repeating is no bigger a step than any other.
                let step = |pair: &[f32]| (pair[1] - pair[0]).abs();
                let biggest = samples.windows(2).map(step).fold(0.0, f32::max);
                assert!((first - last).abs() <= biggest, "{sound:?} has a seam");
            } else {
                assert!(first.abs() < 0.01 && last.abs() < 0.01, "{sound:?} clicks");
            }
        }
    }

    #[test]
    fn the_source_of_every_file_is_listed() {
        let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/sounds");
        let list = fs::read_to_string(folder.join("README.md")).unwrap();
        let listed: BTreeSet<_> = list
            .lines()
            .filter_map(|line| line.strip_prefix("| `")?.split_once('`'))
            .map(|(name, _)| name.to_owned())
            .collect();
        let files: BTreeSet<_> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .filter(|name| name.ends_with(".wav"))
            .collect();
        assert_eq!(listed, files);
        assert_eq!(files.len(), Sound::ALL.len());
    }
}
