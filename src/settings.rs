//! What a player can set, and remembering it between launches.
//!
//! The file has one `name = value` line per setting. Whatever is missing or makes no sense
//! keeps its default, so a damaged file never stops the game.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

use bevy::{
    prelude::*,
    window::{MonitorSelection, PrimaryWindow, WindowMode},
};

use crate::demo::{Options, is_scripted};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Setting {
    /// A multiple of the normal sensitivity.
    MouseSensitivity,
    InvertLook,
    /// In degrees, standing still. Speed widens it further.
    FieldOfView,
    SpeedLines,
    /// In percent.
    HudSize,
    Fullscreen,
    /// In percent.
    Volume,
    /// Off is muted, without forgetting the volume.
    Sound,
}

pub enum Control {
    Switch,
    Slider { low: f32, high: f32, step: f32 },
}

impl Setting {
    pub const ALL: [Setting; 8] = [
        Setting::MouseSensitivity,
        Setting::InvertLook,
        Setting::FieldOfView,
        Setting::SpeedLines,
        Setting::HudSize,
        Setting::Fullscreen,
        Setting::Volume,
        Setting::Sound,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Setting::MouseSensitivity => "Mouse sensitivity",
            Setting::InvertLook => "Invert vertical look",
            Setting::FieldOfView => "Field of view",
            Setting::SpeedLines => "Speed lines",
            Setting::HudSize => "HUD size",
            Setting::Fullscreen => "Fullscreen",
            Setting::Volume => "Volume",
            Setting::Sound => "Sound",
        }
    }

    pub fn control(self) -> Control {
        let slider = |low, high, step| Control::Slider { low, high, step };
        match self {
            Setting::MouseSensitivity => slider(0.2, 2.0, 0.1),
            Setting::FieldOfView => slider(50.0, 80.0, 1.0),
            Setting::HudSize => slider(80.0, 130.0, 5.0),
            Setting::Volume => slider(0.0, 100.0, 5.0),
            Setting::InvertLook | Setting::SpeedLines | Setting::Fullscreen | Setting::Sound => {
                Control::Switch
            }
        }
    }

    fn range(self) -> (f32, f32) {
        match self.control() {
            Control::Switch => (0.0, 1.0),
            Control::Slider { low, high, .. } => (low, high),
        }
    }

    /// Its name in the file, which has to stay the same when the label changes.
    fn key(self) -> &'static str {
        match self {
            Setting::MouseSensitivity => "mouse_sensitivity",
            Setting::InvertLook => "invert_look",
            Setting::FieldOfView => "field_of_view",
            Setting::SpeedLines => "speed_lines",
            Setting::HudSize => "hud_size",
            Setting::Fullscreen => "fullscreen",
            Setting::Volume => "volume",
            Setting::Sound => "sound",
        }
    }
}

/// Switches are stored as 0 and 1.
#[derive(Resource, Clone, Debug, PartialEq)]
pub struct Settings {
    values: [f32; Setting::ALL.len()],
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            values: Setting::ALL.map(|setting| match setting {
                Setting::MouseSensitivity => 1.0,
                Setting::FieldOfView => 60.0,
                Setting::HudSize => 100.0,
                Setting::Volume => 80.0,
                Setting::SpeedLines | Setting::Sound => 1.0,
                Setting::InvertLook | Setting::Fullscreen => 0.0,
            }),
        }
    }
}

impl Settings {
    pub fn get(&self, setting: Setting) -> f32 {
        self.values[setting as usize]
    }

    pub fn is_on(&self, setting: Setting) -> bool {
        self.get(setting) > 0.5
    }

    /// Takes the nearest value the control can show. Anything that isn't a number is ignored.
    pub fn set(&mut self, setting: Setting, value: f32) {
        if !value.is_finite() {
            return;
        }
        let (low, high) = setting.range();
        let step = match setting.control() {
            Control::Switch => 1.0,
            Control::Slider { step, .. } => step,
        };
        let steps = ((value.clamp(low, high) - low) / step).round();
        self.values[setting as usize] = low + steps * step;
    }

    /// Move a slider one step up or down, or a switch to on or off.
    pub fn nudge(&mut self, setting: Setting, direction: f32) {
        let value = match setting.control() {
            Control::Switch => direction,
            Control::Slider { step, .. } => self.get(setting) + step * direction,
        };
        self.set(setting, value);
    }

    /// Where a slider is, from 0 on the left to 1 on the right. For a switch, whether it is on.
    pub fn position(&self, setting: Setting) -> f32 {
        let (low, high) = setting.range();
        (self.get(setting) - low) / (high - low)
    }

    pub fn move_to(&mut self, setting: Setting, position: f32) {
        let (low, high) = setting.range();
        self.set(setting, low + position * (high - low));
    }

    /// The value as shown on screen.
    pub fn shown(&self, setting: Setting) -> String {
        let value = self.get(setting);
        match setting {
            Setting::MouseSensitivity => format!("{value:.1}"),
            Setting::FieldOfView => format!("{value:.0}°"),
            Setting::HudSize | Setting::Volume => format!("{value:.0}%"),
            _ if self.is_on(setting) => "On".into(),
            _ => "Off".into(),
        }
    }

    fn parse(text: &str) -> Self {
        let mut settings = Self::default();
        for (key, value) in text.lines().filter_map(|line| line.split_once('=')) {
            let setting = Setting::ALL
                .into_iter()
                .find(|setting| setting.key() == key.trim());
            if let (Some(setting), Ok(value)) = (setting, value.trim().parse()) {
                settings.set(setting, value);
            }
        }
        settings
    }

    fn write(&self) -> String {
        Setting::ALL
            .map(|setting| format!("{} = {:.1}\n", setting.key(), self.get(setting)))
            .concat()
    }

    fn load(path: &Path) -> Self {
        fs::read_to_string(path).map_or_else(|_| Self::default(), |text| Self::parse(&text))
    }

    /// Swaps the whole file in one go, so a crash can't leave half of it behind.
    fn save(&self, path: &Path) -> io::Result<()> {
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let draft = path.with_extension("new");
        fs::write(&draft, self.write())?;
        fs::rename(draft, path)
    }
}

/// Where this system keeps settings for each user, if it says.
fn file() -> Option<PathBuf> {
    let folder = |variable| env::var_os(variable).map(PathBuf::from);
    let settings = if cfg!(windows) {
        folder("APPDATA")?
    } else if cfg!(target_os = "macos") {
        folder("HOME")?.join("Library/Application Support")
    } else {
        folder("XDG_CONFIG_HOME").or_else(|| Some(folder("HOME")?.join(".config")))?
    };
    Some(settings.join("Roguelike 3D").join("settings.txt"))
}

fn save(settings: Res<Settings>) {
    let Some(path) = file() else { return };
    if let Err(error) = settings.save(&path) {
        warn!("Could not save {}: {error}", path.display());
    }
}

fn apply_fullscreen(settings: Res<Settings>, mut window: Single<&mut Window, With<PrimaryWindow>>) {
    let mode = match settings.is_on(Setting::Fullscreen) {
        true => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
        false => WindowMode::Windowed,
    };
    if window.mode != mode {
        window.mode = mode;
    }
}

/// Needs [`Options`], because scripted modes always run with the defaults.
pub fn plugin(app: &mut App) {
    let settings = match app.world().resource::<Options>().scripted() {
        true => Settings::default(),
        false => file().map_or_else(Settings::default, |path| Settings::load(&path)),
    };
    app.insert_resource(settings).add_systems(
        Update,
        (
            apply_fullscreen.run_if(resource_changed::<Settings>),
            save.run_if(
                resource_changed::<Settings>
                    .and_then(not(resource_added::<Settings>))
                    .and_then(not(is_scripted)),
            ),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_saved_comes_back() {
        let folder = env::temp_dir().join(format!("roguelike-3d-test-{}", std::process::id()));
        let path = folder.join("deeper").join("settings.txt");
        assert_eq!(Settings::load(&path), Settings::default(), "no file yet");

        let mut settings = Settings::default();
        settings.set(Setting::MouseSensitivity, 1.7);
        settings.set(Setting::HudSize, 115.0);
        settings.nudge(Setting::InvertLook, 1.0);
        settings.set(Setting::Volume, 35.0);
        settings.nudge(Setting::Sound, -1.0);
        for _ in 0..2 {
            settings.save(&path).unwrap();
            assert_eq!(Settings::load(&path), settings);
        }

        fs::write(&path, [0xff, 0xfe, 0x00, 0x3d]).unwrap();
        assert_eq!(Settings::load(&path), Settings::default(), "not even text");
        fs::remove_dir_all(folder).unwrap();
    }

    #[test]
    fn damaged_lines_keep_their_defaults() {
        let settings = Settings::parse(
            "mouse_sensitivity = fast\nfield_of_view=72\r\nhud_size = NaN\n\
             speed_lines = 0\nno_such_thing = 3\nfullscreen\n= = =\n",
        );
        let mut expected = Settings::default();
        expected.set(Setting::FieldOfView, 72.0);
        expected.set(Setting::SpeedLines, 0.0);
        assert_eq!(settings, expected);
    }

    #[test]
    fn values_stay_on_their_sliders() {
        let mut settings = Settings::parse("field_of_view = 9000\nhud_size = 82\n");
        assert_eq!(settings.get(Setting::FieldOfView), 80.0);
        assert_eq!(settings.get(Setting::HudSize), 80.0);
        settings.nudge(Setting::FieldOfView, 1.0);
        assert_eq!(settings.get(Setting::FieldOfView), 80.0);
        settings.nudge(Setting::FieldOfView, -1.0);
        assert_eq!(settings.shown(Setting::FieldOfView), "79°");
        // A switch has nowhere further to go either.
        for _ in 0..2 {
            settings.nudge(Setting::SpeedLines, -1.0);
            assert!(!settings.is_on(Setting::SpeedLines));
        }
    }

    #[test]
    fn dragging_reaches_both_ends_of_a_slider() {
        let mut settings = Settings::default();
        for (position, shown) in [(-0.4, "0.2"), (0.5, "1.1"), (1.0, "2.0"), (7.0, "2.0")] {
            settings.move_to(Setting::MouseSensitivity, position);
            assert_eq!(settings.shown(Setting::MouseSensitivity), shown);
        }
        assert_eq!(settings.position(Setting::MouseSensitivity), 1.0);
    }
}
