//! What you hear. This only listens to what happens and never changes any of it.
//!
//! During a frame, whatever makes a sound is noted in [`Heard`]. At the end, the loudest go
//! to the [`Mixer`] first.

mod clips;
mod mixer;

use std::{
    collections::HashMap,
    f32::consts::FRAC_PI_4,
    sync::{Arc, Mutex},
};

use bevy::{audio::AddAudioSource, prelude::*};

use crate::{
    GameState, Step,
    combat::{Arc as Lightning, Blast, EnemyKilled, Health, Hit, Shot},
    demo::is_scripted,
    enemy::{Enemy, Kind, Slime},
    items::{Inventory, Item},
    player::{Player, Velocity},
    rng::Rng,
    settings::{Setting, Settings},
    skate::{Skating, Surface},
};
use clips::Sound;
use mixer::{Ears, Mixer, Speaker};

/// Anything closer than this is at full loudness. That includes yourself, seen from the camera.
const NEAR: f32 = 6.0;
/// The most a sound can lean to one side. The other ear always hears some of it.
const LEAN: f32 = 0.85;
/// Skating faster than this doesn't sound any faster.
const FLAT_OUT: f32 = 25.0;
/// Bumping into the ground slower than this isn't landing.
const SOFTEST_LANDING: f32 = 2.5;

struct Noise {
    sound: Sound,
    at: Vec3,
    /// From 0 to 1.
    strength: f32,
}

/// What made a sound this frame.
#[derive(Resource, Default)]
struct Heard {
    noises: Vec<Noise>,
    /// What goes on for as long as it is noted every frame, who does it, and its pitch.
    ongoing: Vec<(Entity, Noise, f32)>,
}

impl Heard {
    fn note(&mut self, sound: Sound, at: Vec3, strength: f32) {
        self.noises.push(Noise {
            sound,
            at,
            strength,
        });
    }
}

#[derive(Resource)]
struct Output(Arc<Mutex<Mixer>>);

/// How loud something is in each ear, for someone looking through the camera.
fn ears(camera: &Transform, at: Vec3) -> Ears {
    let to = camera.rotation.inverse() * (at - camera.translation);
    // Up close, a small step would otherwise throw it from one ear to the other.
    let distance = to.length().max(NEAR / 2.0);
    let side = to.x / distance * LEAN;
    let (right, left) = ((side + 1.0) * FRAC_PI_4).sin_cos();
    [left, right].map(|ear| ear * (NEAR / distance).min(1.0))
}

/// The strength and pitch of wheels at some speed.
fn wheels(speed: f32) -> (f32, f32) {
    let rush = (speed / FLAT_OUT).min(1.0);
    // Barely moving is silent.
    let started = (speed / 2.0).min(1.0);
    (started * (0.15 + 0.85 * rush), 0.65 + 0.85 * rush)
}

/// How a player was doing in the frame before.
struct Before {
    surface: Surface,
    velocity: Vec3,
    jumps: u32,
    leaps: u32,
    health: f32,
    items: u32,
}

fn hear_players(
    mut heard: ResMut<Heard>,
    mut before: Local<HashMap<Entity, Before>>,
    players: Query<(Entity, &Transform, &Velocity, &Skating, &Health, &Inventory), With<Player>>,
) {
    before.retain(|&player, _| players.contains(player));
    for (player, place, velocity, skating, health, inventory) in &players {
        let at = place.translation + Vec3::Y;
        let now = Before {
            surface: skating.surface,
            velocity: velocity.0,
            jumps: skating.jumps,
            leaps: skating.leaps,
            health: health.current,
            items: Item::ALL.map(|item| inventory.count(item)).iter().sum(),
        };
        let wheels_on = match now.surface {
            Surface::Air => None,
            Surface::Floor(normal) => Some((Sound::Roll, normal)),
            Surface::Wall(normal) => Some((Sound::Wallride, normal)),
        };
        if let Some((sound, _)) = wheels_on
            && now.health > 0.0
        {
            let (strength, pitch) = wheels(now.velocity.length());
            let noise = Noise {
                sound,
                at,
                strength,
            };
            heard.ongoing.push((player, noise, pitch));
        }

        if let Some(before) = before.get(&player) {
            if let (Surface::Air, Some((_, normal))) = (before.surface, wheels_on) {
                let impact = -before.velocity.dot(normal);
                if impact > SOFTEST_LANDING {
                    heard.note(Sound::Land, at, (impact / 14.0).clamp(0.3, 1.0));
                }
            }
            if now.jumps > before.jumps {
                heard.note(Sound::Jump, at, 1.0);
            }
            if now.leaps > before.leaps {
                heard.note(Sound::Leap, at, 1.0);
            }
            if now.items > before.items {
                heard.note(Sound::Pickup, at, 1.0);
            }
            if now.health <= 0.0 && before.health > 0.0 {
                heard.note(Sound::Wipeout, at, 1.0);
            } else if now.health < before.health - 0.5 {
                heard.note(Sound::Hurt, at, 1.0);
            }
        }
        before.insert(player, now);
    }
}

/// Listens before the damage is done, because an enemy that dies from it is gone afterwards.
fn hear_hits(
    mut heard: ResMut<Heard>,
    mut hits: MessageReader<Hit>,
    enemies: Query<(&Transform, &Enemy)>,
) {
    for hit in hits.read() {
        if let Ok((at, enemy)) = enemies.get(hit.enemy) {
            heard.note(Sound::Hit, enemy.centre(at), 1.0);
        }
    }
}

fn hear_fight(
    mut heard: ResMut<Heard>,
    mut killed: MessageReader<EnemyKilled>,
    shots: Query<&Transform, Added<Shot>>,
    blasts: Query<&Transform, Added<Blast>>,
    sparks: Query<&Lightning, Added<Lightning>>,
) {
    for shot in &shots {
        heard.note(Sound::Shot, shot.translation, 1.0);
    }
    for blast in &blasts {
        heard.note(Sound::Explosion, blast.translation, 1.0);
    }
    for spark in &sparks {
        heard.note(Sound::Spark, spark.to, 1.0);
    }
    for kill in killed.read() {
        // Another kind gets a sound of its own here, or none.
        if kill.kind == Kind::Slime {
            heard.note(Sound::SlimePop, kill.floor, 1.0);
        }
    }
}

fn hear_slimes(
    mut heard: ResMut<Heard>,
    // Which Slimes were going up, and which were swelling.
    mut before: Local<HashMap<Entity, (bool, bool)>>,
    slimes: Query<(Entity, &Transform, &Velocity, &Enemy), With<Slime>>,
) {
    before.retain(|&slime, _| slimes.contains(slime));
    for (slime, place, velocity, enemy) in &slimes {
        let now = (velocity.0.y > 1.0, enemy.is_winding_up());
        let before = before.insert(slime, now).unwrap_or_default();
        if now.0 && !before.0 {
            heard.note(Sound::SlimeHop, place.translation, 1.0);
        }
        if now.1 && !before.1 {
            heard.note(Sound::SlimeSwell, place.translation, 1.0);
        }
    }
}

fn play(
    output: Res<Output>,
    mut heard: ResMut<Heard>,
    camera: Single<&Transform, With<Camera3d>>,
    mut rng: Local<Option<Rng>>,
) {
    // Its own, because sounds shouldn't change what happens in a Run with the same seed.
    let rng = rng.get_or_insert_with(|| Rng::new(1));
    let level = |noise: &Noise| {
        let loud = noise.strength * noise.sound.gain();
        ears(&camera, noise.at).map(|ear| ear * loud)
    };
    let mut noises: Vec<_> = heard
        .noises
        .drain(..)
        .map(|noise| (level(&noise), noise.sound))
        .collect();
    noises.sort_by(|(a, _), (b, _)| (b[0] + b[1]).total_cmp(&(a[0] + a[1])));
    let ongoing: Vec<_> = heard
        .ongoing
        .drain(..)
        .map(|(source, noise, pitch)| (source, noise.sound, level(&noise), pitch))
        .collect();

    let mut mixer = output.0.lock().unwrap();
    mixer.keep_going(&ongoing);
    for (ears, sound) in noises {
        // Never exactly the same twice.
        mixer.play(sound, ears, rng.range(0.93, 1.07), true);
    }
}

/// Twice as far along the slider sounds about twice as loud.
fn volume(settings: &Settings) -> f32 {
    match settings.is_on(Setting::Sound) {
        true => (settings.get(Setting::Volume) / 100.0).powi(2),
        false => 0.0,
    }
}

/// Follows the setting, with a pop to hear how loud it is now.
fn set_volume(output: Res<Output>, settings: Res<Settings>, mut before: Local<Option<f32>>) {
    let volume = volume(&settings);
    let changed = before
        .replace(volume)
        .is_some_and(|before| before != volume);
    let mut mixer = output.0.lock().unwrap();
    mixer.set_volume(volume);
    if changed {
        mixer.play(Sound::Shot, [Sound::Shot.gain() * 0.7; 2], 1.0, false);
    }
}

fn pause(output: Res<Output>, time: Res<Time<Virtual>>) {
    output.0.lock().unwrap().pause(time.is_paused());
}

/// Leaving a Run from the pause menu ends what the pause was holding.
fn leave_run(output: Res<Output>) {
    output.0.lock().unwrap().drop_paused();
}

/// The scripted modes log how loud it got, for whoever can't hear it. Above 1 it was limited.
fn report(output: Res<Output>, time: Res<Time<Real>>, mut previous: Local<f32>) {
    let now = time.elapsed_secs();
    if now as u32 / 4 != *previous as u32 / 4 {
        let peak = std::mem::take(&mut output.0.lock().unwrap().peak);
        info!("sound {now:.0}s: loudest {peak:.2}");
    }
    *previous = now;
}

pub fn plugin(app: &mut App) {
    let mixer = Arc::new(Mutex::new(Mixer::new()));
    app.add_audio_source::<Speaker>()
        .insert_resource(Output(mixer.clone()))
        .add_systems(
            Startup,
            move |mut commands: Commands, mut speakers: ResMut<Assets<Speaker>>| {
                commands.spawn(AudioPlayer(speakers.add(Speaker(mixer.clone()))));
            },
        )
        .add_systems(OnExit(GameState::Playing), leave_run)
        .add_systems(
            Update,
            (
                set_volume.run_if(resource_changed::<Settings>),
                pause,
                report.run_if(is_scripted),
            ),
        );
    listen(app);
}

/// Everything that listens to the Run.
fn listen(app: &mut App) {
    app.init_resource::<Heard>().add_systems(
        Update,
        (
            hear_hits.after(Step::Attack).before(Step::Damage),
            ((hear_players, hear_fight, hear_slimes), play)
                .chain()
                .after(Step::Present),
        ),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_come_from_where_they_are() {
        // At the origin, looking along -x, so that -z is on the right.
        let camera = Transform::default().looking_to(Vec3::NEG_X, Vec3::Y);
        for distance in [2.0, 6.0, 15.0, 40.0, 90.0] {
            let [left, right] = ears(&camera, Vec3::NEG_Z * distance);
            assert!(right > 1.5 * left, "{distance} m to the right");
            let [left, right] = ears(&camera, Vec3::Z * distance);
            assert!(left > 1.5 * right, "{distance} m to the left");
            for ahead in [Vec3::NEG_X, Vec3::X, Vec3::Y] {
                let [left, right] = ears(&camera, ahead * distance);
                assert!((left - right).abs() < 1e-4, "in the middle");
            }
        }
    }

    #[test]
    fn further_away_is_quieter() {
        let camera = Transform::default();
        let loud = |distance: f32| {
            let [left, right] = ears(&camera, Vec3::NEG_Z * distance);
            left.hypot(right)
        };
        assert!((loud(1.0) - 1.0).abs() < 1e-4);
        assert!((loud(NEAR) - 1.0).abs() < 1e-4);
        assert!(loud(12.0) < 0.6 && loud(12.0) > loud(30.0) && loud(30.0) > 0.1);
    }

    #[test]
    fn faster_wheels_are_louder_and_higher() {
        assert_eq!(wheels(0.0).0, 0.0);
        let mut before = wheels(0.0);
        for speed in 1..=25 {
            let now = wheels(speed as f32);
            assert!(now.0 > before.0 && now.1 > before.1, "at {speed} m/s");
            before = now;
        }
        assert_eq!(wheels(90.0), wheels(FLAT_OUT));
        assert!(before.0 <= 1.0);
    }

    #[test]
    fn the_volume_can_be_changed_and_muted() {
        let mut settings = Settings::default();
        let normal = volume(&settings);
        settings.set(Setting::Volume, 100.0);
        assert_eq!(volume(&settings), 1.0);
        assert!(normal < 1.0 && normal > 0.0);
        settings.set(Setting::Sound, 0.0);
        assert_eq!(volume(&settings), 0.0);
        settings.set(Setting::Sound, 1.0);
        assert_eq!(volume(&settings), 1.0, "it remembers how loud it was");
        settings.set(Setting::Volume, 0.0);
        assert_eq!(volume(&settings), 0.0);
    }

    /// Someone to listen to, without anything else going on.
    struct Listener {
        app: App,
        player: Entity,
    }

    impl Listener {
        fn new() -> Self {
            let mut app = App::new();
            app.add_plugins(MinimalPlugins)
                .insert_resource(Output(Arc::new(Mutex::new(Mixer::new()))))
                .init_resource::<Heard>()
                .add_message::<Hit>()
                .add_message::<EnemyKilled>()
                .add_systems(Update, (hear_hits, hear_players, hear_fight, hear_slimes));
            let player = app
                .world_mut()
                .spawn((
                    Player,
                    Transform::default(),
                    Velocity::default(),
                    Skating::default(),
                    Health::full(100.0),
                    Inventory::default(),
                ))
                .id();
            let mut listener = Self { app, player };
            assert_eq!(listener.hear(), []);
            listener
        }

        /// Change something about the player.
        fn set<C: Component<Mutability = bevy::ecs::component::Mutable>>(
            &mut self,
            change: impl FnOnce(&mut C),
        ) {
            change(&mut self.app.world_mut().get_mut(self.player).unwrap());
        }

        /// What a frame sounds like, with the ongoing sounds last.
        fn hear(&mut self) -> Vec<Sound> {
            self.app.update();
            let heard = std::mem::take(&mut *self.app.world_mut().resource_mut::<Heard>());
            let ongoing = heard.ongoing.into_iter().map(|(_, noise, _)| noise);
            let all = heard.noises.into_iter().chain(ongoing);
            all.map(|noise| noise.sound).collect()
        }
    }

    #[test]
    fn skating_is_heard() {
        let mut listener = Listener::new();
        listener.set(|velocity: &mut Velocity| velocity.0 = Vec3::new(9.0, -8.0, 0.0));
        assert_eq!(listener.hear(), [], "falling");
        listener.set(|skating: &mut Skating| skating.surface = Surface::Floor(Vec3::Y));
        listener.set(|velocity: &mut Velocity| velocity.0.y = 0.0);
        assert_eq!(listener.hear(), [Sound::Land, Sound::Roll]);
        assert_eq!(listener.hear(), [Sound::Roll]);
        listener.set(|skating: &mut Skating| {
            skating.surface = Surface::Air;
            skating.jumps += 1;
        });
        assert_eq!(listener.hear(), [Sound::Jump]);
        listener.set(|skating: &mut Skating| skating.surface = Surface::Wall(Vec3::Z));
        assert_eq!(listener.hear(), [Sound::Wallride], "alongside, so no bump");
        listener.set(|skating: &mut Skating| {
            skating.surface = Surface::Air;
            skating.leaps += 1;
        });
        assert_eq!(listener.hear(), [Sound::Leap]);
        // The tour starts each line afresh.
        listener.set(|skating: &mut Skating| *skating = Skating::default());
        assert_eq!(listener.hear(), []);
    }

    #[test]
    fn getting_things_and_getting_hurt_are_heard() {
        let mut listener = Listener::new();
        listener.set(|inventory: &mut Inventory| inventory.add(Item::ChainSpark));
        assert_eq!(listener.hear(), [Sound::Pickup]);
        listener.set(|health: &mut Health| health.current = 60.0);
        assert_eq!(listener.hear(), [Sound::Hurt]);
        listener.set(|health: &mut Health| health.current = 60.1);
        assert_eq!(listener.hear(), [], "healing");
        listener.set(|health: &mut Health| health.current = 0.0);
        assert_eq!(listener.hear(), [Sound::Wipeout]);
        listener.set(|skating: &mut Skating| skating.surface = Surface::Floor(Vec3::Y));
        assert_eq!(listener.hear(), [], "lying still");
    }

    #[test]
    fn a_slime_is_heard_once_per_hop() {
        let mut listener = Listener::new();
        let slime = (Enemy::dummy(), Slime::default());
        let slime = (slime, Transform::default(), Velocity::default());
        let slime = listener.app.world_mut().spawn(slime).id();
        assert_eq!(listener.hear(), []);
        for _ in 0..2 {
            for (speed, sounds) in [(8.0, &[Sound::SlimeHop][..]), (5.0, &[]), (-3.0, &[])] {
                let mut velocity = listener.app.world_mut().get_mut::<Velocity>(slime);
                velocity.as_mut().unwrap().0.y = speed;
                assert_eq!(listener.hear(), sounds);
            }
        }
    }

    #[test]
    fn only_slimes_sound_like_slimes() {
        let mut listener = Listener::new();
        // Something else that goes up and is about to strike, as a Slime does.
        let other = Enemy::other(2.0).winding_up(0.3);
        let other = (other, Transform::default(), Velocity(Vec3::Y * 8.0));
        let other = listener.app.world_mut().spawn(other).id();
        assert_eq!(listener.hear(), []);
        let mut other = listener.app.world_mut().entity_mut(other);
        other.insert(Slime::default());
        assert_eq!(listener.hear(), [Sound::SlimeHop, Sound::SlimeSwell]);

        let mut dies = |kind: Kind| {
            let floor = Vec3::ZERO;
            let kill = EnemyKilled { kind, floor };
            listener.app.world_mut().write_message(kill);
            listener.hear()
        };
        assert_eq!(dies(Kind::Other), []);
        assert_eq!(dies(Kind::Slime), [Sound::SlimePop]);
    }
}
