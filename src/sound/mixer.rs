//! Adds up everything that sounds into one stream, which Bevy plays.
//!
//! Bevy can also play each sound by itself, but with its panning anything more than some 12
//! metres to your left comes from the right. It also has nothing against many sounds adding up
//! to more than a speaker can take. Doing it here solves both, and lets tests listen in.

use std::sync::{Arc, Mutex};

use bevy::{
    audio::{ChannelCount, Decodable, SampleRate, Source},
    prelude::*,
};

use super::clips::{self, Sound};

const RATE: u32 = 48_000;
/// How much of the way to a new level or pitch to go each sample. About 15 ms in all, so
/// that nothing ever clicks.
const EASE: f32 = 1.0 / (0.005 * RATE as f32);
/// Too quiet to notice.
const SILENCE: f32 = 0.001;
/// To take the place of another, a sound has to be this many times louder.
const CLEARLY_LOUDER: f32 = 1.5;

/// How loud something is in the left and right ear.
pub type Ears = [f32; 2];

fn loudness(ears: Ears) -> f32 {
    ears[0].hypot(ears[1])
}

/// One sound being played.
struct Voice {
    sound: Sound,
    /// Repeats for as long as this keeps doing it.
    source: Option<Entity>,
    /// Stops while the Run is paused.
    in_run: bool,
    /// The next sample to play.
    at: f64,
    pitch: f32,
    ears: Ears,
    /// What the pitch and level are on their way to.
    next_pitch: f32,
    next_ears: Ears,
}

impl Voice {
    fn is_ending(&self) -> bool {
        self.next_ears == [0.0; 2]
    }
}

#[derive(Default)]
pub struct Mixer {
    /// The samples of each sound.
    clips: Vec<Vec<f32>>,
    voices: Vec<Voice>,
    volume: f32,
    next_volume: f32,
    paused: bool,
    /// Fades the Run out and in around a pause.
    run_volume: f32,
    /// The highest it got before limiting, since this was last reset.
    pub peak: f32,
}

/// Leaves normal levels alone, and squeezes anything louder in below 1.
fn limit(sample: f32) -> f32 {
    const KNEE: f32 = 0.6;
    let over = sample.abs() - KNEE;
    if over <= 0.0 {
        return sample;
    }
    let room = 1.0 - KNEE;
    (KNEE + room * (over / room).tanh()).copysign(sample)
}

impl Mixer {
    pub fn new() -> Self {
        Self {
            clips: Sound::ALL.map(Sound::samples).to_vec(),
            run_volume: 1.0,
            ..default()
        }
    }

    /// Play something once, unless enough of the same can be heard already.
    pub fn play(&mut self, sound: Sound, ears: Ears, pitch: f32, in_run: bool) {
        let loud = loudness(ears);
        if loud < SILENCE {
            return;
        }
        let same = self.voices.iter_mut();
        let same = same.filter(|voice| voice.sound == sound && !voice.is_ending());
        let mut same: Vec<_> = same.collect();
        if same.len() >= sound.most() {
            // What is close matters more than what is far away.
            same.sort_by(|a, b| loudness(a.next_ears).total_cmp(&loudness(b.next_ears)));
            if loud < CLEARLY_LOUDER * loudness(same[0].next_ears) {
                return;
            }
            same[0].next_ears = [0.0; 2];
        }
        self.voices.push(Voice {
            sound,
            source: None,
            in_run,
            at: 0.0,
            pitch,
            ears,
            next_pitch: pitch,
            next_ears: ears,
        });
    }

    /// Everything that goes on right now, such as rolling. What was going on before and isn't
    /// in here stops.
    pub fn keep_going(&mut self, ongoing: &[(Entity, Sound, Ears, f32)]) {
        for voice in &mut self.voices {
            if voice.source.is_some() {
                voice.next_ears = [0.0; 2];
            }
        }
        for &(source, sound, ears, pitch) in ongoing {
            let known = |voice: &&mut Voice| voice.source == Some(source) && voice.sound == sound;
            if let Some(voice) = self.voices.iter_mut().find(known) {
                voice.next_ears = ears;
                voice.next_pitch = pitch;
            } else {
                self.voices.push(Voice {
                    sound,
                    source: Some(source),
                    in_run: true,
                    at: 0.0,
                    pitch,
                    ears: [0.0; 2],
                    next_pitch: pitch,
                    next_ears: ears,
                });
            }
        }
    }

    pub fn set_volume(&mut self, volume: f32) {
        self.next_volume = volume;
    }

    /// Holds every sound of the Run where it is, or lets it carry on.
    pub fn pause(&mut self, paused: bool) {
        self.paused = paused;
    }

    /// Forget what a pause was holding.
    pub fn drop_paused(&mut self) {
        if self.paused {
            self.voices.retain(|voice| !voice.in_run);
        }
    }

    /// The next bit of sound, with the left and right ear taking turns.
    fn render(&mut self, out: &mut [f32]) {
        for frame in out.as_chunks_mut::<2>().0 {
            let run_volume = if self.paused { 0.0 } else { 1.0 };
            self.run_volume += (run_volume - self.run_volume) * EASE;
            self.volume += (self.next_volume - self.volume) * EASE;
            let run_stands_still = self.paused && self.run_volume < SILENCE;

            let mut sum = [0.0; 2];
            for voice in &mut self.voices {
                if voice.in_run && run_stands_still {
                    continue;
                }
                let clip = &self.clips[voice.sound as usize];
                let (index, part) = (voice.at as usize, voice.at.fract() as f32);
                let Some(&here) = clip.get(index) else {
                    continue;
                };
                let after = match voice.source {
                    Some(_) => clip[(index + 1) % clip.len()],
                    None => clip.get(index + 1).copied().unwrap_or(0.0),
                };
                let mut sample = here + (after - here) * part;
                if voice.in_run {
                    sample *= self.run_volume;
                }
                for ear in 0..2 {
                    voice.ears[ear] += (voice.next_ears[ear] - voice.ears[ear]) * EASE;
                    sum[ear] += sample * voice.ears[ear];
                }
                voice.pitch += (voice.next_pitch - voice.pitch) * EASE;
                voice.at += (voice.pitch * clips::RATE as f32 / RATE as f32) as f64;
                if voice.source.is_some() {
                    voice.at %= clip.len() as f64;
                }
            }
            self.peak = self.peak.max(sum[0].abs()).max(sum[1].abs());
            *frame = sum.map(|sample| limit(sample) * self.volume);
        }
        let clips = &self.clips;
        self.voices.retain(|voice| {
            let over = voice.at >= clips[voice.sound as usize].len() as f64;
            let faded = voice.is_ending() && loudness(voice.ears) < SILENCE;
            !over && !faded
        });
    }
}

/// What Bevy plays: one endless sound, made while it plays.
#[derive(Asset, TypePath)]
pub struct Speaker(pub Arc<Mutex<Mixer>>);

impl Decodable for Speaker {
    type Decoder = Stream;

    fn decoder(&self) -> Stream {
        Stream {
            mixer: self.0.clone(),
            ready: [0.0; BLOCK],
            next: BLOCK,
        }
    }
}

/// About 5 ms at a time, so that the game and the speaker rarely wait for each other.
const BLOCK: usize = 512;

pub struct Stream {
    mixer: Arc<Mutex<Mixer>>,
    ready: [f32; BLOCK],
    next: usize,
}

impl Iterator for Stream {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        if self.next == BLOCK {
            self.mixer.lock().unwrap().render(&mut self.ready);
            self.next = 0;
        }
        self.next += 1;
        Some(self.ready[self.next - 1])
    }
}

impl Source for Stream {
    fn current_span_len(&self) -> Option<usize> {
        None
    }

    fn channels(&self) -> ChannelCount {
        ChannelCount::new(2).unwrap()
    }

    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap()
    }

    fn total_duration(&self) -> Option<std::time::Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    const BOTH: Ears = [0.7, 0.7];

    fn mixer() -> Mixer {
        Mixer {
            volume: 1.0,
            next_volume: 1.0,
            ..Mixer::new()
        }
    }

    fn listen(mixer: &mut Mixer, seconds: f32) -> Vec<f32> {
        let mut heard = vec![0.0; (seconds * RATE as f32) as usize * 2];
        heard
            .chunks_mut(BLOCK)
            .for_each(|block| mixer.render(block));
        heard
    }

    fn peak(heard: &[f32]) -> f32 {
        heard
            .iter()
            .fold(0.0, |peak, sample| peak.max(sample.abs()))
    }

    fn average(heard: &[f32]) -> f32 {
        (heard.iter().map(|s| s * s).sum::<f32>() / heard.len() as f32).sqrt()
    }

    #[test]
    fn a_sound_plays_once_and_is_over() {
        let mut mixer = mixer();
        mixer.play(Sound::Shot, BOTH, 1.0, true);
        assert!(peak(&listen(&mut mixer, 0.1)) > 0.3);
        listen(&mut mixer, 0.2);
        assert!(mixer.voices.is_empty());
        assert_eq!(peak(&listen(&mut mixer, 0.1)), 0.0);
    }

    #[test]
    fn each_ear_hears_its_own_level() {
        let mut mixer = mixer();
        mixer.play(Sound::Jump, [0.6, 0.2], 1.0, true);
        let heard = listen(&mut mixer, 0.2);
        let (ears, _) = heard.as_chunks::<2>();
        let ear = |ear: usize| average(&ears.iter().map(|both| both[ear]).collect::<Vec<_>>());
        assert!((ear(0) / ear(1) - 3.0).abs() < 0.01);
    }

    #[test]
    fn a_crowd_is_not_a_wall_of_noise() {
        let play = |slimes: usize| {
            let mut rng = Rng::new(7);
            let mut mixer = mixer();
            let mut heard = Vec::new();
            for _ in 0..240 {
                // Each hops nearly twice a second, somewhere between near and far.
                for _ in 0..slimes {
                    if rng.chance(1.8 / 60.0) {
                        let loud = Sound::SlimeHop.gain() * rng.range(0.1, 1.0);
                        let ears = [loud * 0.7; 2];
                        mixer.play(Sound::SlimeHop, ears, rng.range(0.9, 1.1), true);
                    }
                }
                heard.extend(listen(&mut mixer, 1.0 / 60.0));
                let hops = mixer.voices.iter().filter(|voice| !voice.is_ending());
                assert!(hops.count() <= Sound::SlimeHop.most());
            }
            average(&heard)
        };
        let (few, crowd) = (play(8), play(250));
        assert!(crowd > few, "but you do notice more of them");
        assert!(crowd < 3.0 * few, "{few} for 8, {crowd} for 250");
        let mut mixer = mixer();
        mixer.play(Sound::Shot, [Sound::Shot.gain() * 0.7; 2], 1.0, true);
        let shot = average(&listen(&mut mixer, 0.1));
        assert!(
            crowd < shot,
            "your own shots stand out: {shot} over {crowd}"
        );
    }

    #[test]
    fn a_near_sound_takes_the_place_of_a_far_one() {
        let mut mixer = mixer();
        for _ in 0..10 {
            mixer.play(Sound::SlimeHop, [0.05; 2], 1.0, true);
        }
        assert_eq!(mixer.voices.len(), Sound::SlimeHop.most());
        mixer.play(Sound::SlimeHop, [0.06; 2], 1.0, true);
        assert_eq!(mixer.voices.len(), Sound::SlimeHop.most(), "hardly nearer");
        mixer.play(Sound::SlimeHop, [0.5; 2], 1.0, true);
        listen(&mut mixer, 0.06);
        assert_eq!(mixer.voices.len(), Sound::SlimeHop.most());
        assert!(mixer.voices.iter().any(|voice| voice.ears[0] > 0.4));
    }

    #[test]
    fn everything_at_once_still_fits_the_speaker() {
        let mut mixer = mixer();
        for sound in Sound::ALL {
            for _ in 0..50 {
                mixer.play(sound, [sound.gain(); 2], 1.0, true);
            }
        }
        let heard = peak(&listen(&mut mixer, 0.5));
        assert!(
            mixer.peak > 1.5,
            "too much without limiting: {}",
            mixer.peak
        );
        assert!(heard <= 1.0, "{heard}");
    }

    #[test]
    fn limiting_leaves_normal_levels_alone() {
        assert_eq!(limit(0.5), 0.5);
        assert_eq!(limit(-0.5), -0.5);
        let mut before = 0.0;
        for step in 1..100 {
            let after = limit(step as f32 / 20.0);
            assert!(after >= before && after <= 1.0);
            before = after;
        }
    }

    #[test]
    fn rolling_goes_on_until_it_stops() {
        let mut mixer = mixer();
        let skater = Entity::PLACEHOLDER;
        let rolling = |loud: f32, pitch: f32| [(skater, Sound::Roll, [loud; 2], pitch)];
        mixer.keep_going(&rolling(0.2, 0.8));
        listen(&mut mixer, 4.0);
        let slow = average(&listen(&mut mixer, 1.0));
        for _ in 0..3 {
            mixer.keep_going(&rolling(0.6, 1.5));
        }
        assert_eq!(mixer.voices.len(), 1);
        listen(&mut mixer, 0.1);
        assert!((mixer.voices[0].pitch - 1.5).abs() < 0.01);
        assert!(average(&listen(&mut mixer, 1.0)) > 2.0 * slow);

        mixer.keep_going(&[]);
        listen(&mut mixer, 0.1);
        assert!(mixer.voices.is_empty());
    }

    #[test]
    fn a_pause_holds_the_run_and_nothing_else() {
        let mut mixer = mixer();
        mixer.play(Sound::Explosion, BOTH, 1.0, true);
        listen(&mut mixer, 0.1);
        mixer.pause(true);
        listen(&mut mixer, 0.1);
        let held = mixer.voices[0].at;
        assert_eq!(peak(&listen(&mut mixer, 3.0)), 0.0);
        assert_eq!(mixer.voices[0].at, held);
        mixer.play(Sound::Shot, BOTH, 1.0, false);
        assert!(
            peak(&listen(&mut mixer, 0.1)) > 0.3,
            "a menu can still be heard"
        );

        mixer.pause(false);
        assert!(peak(&listen(&mut mixer, 0.1)) > 0.05, "carries on");
        mixer.drop_paused();
        assert!(mixer.voices.iter().any(|voice| voice.in_run), "not paused");
        mixer.pause(true);
        mixer.drop_paused();
        assert!(!mixer.voices.iter().any(|voice| voice.in_run));
    }

    #[test]
    fn muting_is_silent() {
        let mut mixer = mixer();
        mixer.play(Sound::Explosion, BOTH, 1.0, true);
        mixer.set_volume(0.0);
        listen(&mut mixer, 0.2);
        assert!(peak(&listen(&mut mixer, 0.2)) < 1e-6);
    }
}
