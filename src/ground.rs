//! What players, enemies, shots and the camera bump into. Only the world itself has colliders,
//! so none of these queries need to filter anything out.

use std::time::Duration;

use avian3d::{
    character_controller::move_and_slide::{
        MoveAndSlide, MoveAndSlideConfig, MoveAndSlideHitResponse,
    },
    prelude::*,
};
use bevy::{ecs::system::SystemParam, prelude::*};

/// How far above something's feet to start looking for the floor, so that slopes count.
const HEADROOM: f32 = 0.5;

#[derive(SystemParam)]
pub struct Ground<'w, 's> {
    slider: MoveAndSlide<'w, 's>,
}

#[derive(Clone, Copy, Debug)]
pub struct Touch {
    /// Points away from the surface.
    pub normal: Vec3,
    pub distance: f32,
}

impl Ground<'_, '_> {
    /// Distance along a ray to the first surface, up to `limit`.
    pub fn ray(&self, origin: Vec3, direction: Vec3, limit: f32) -> f32 {
        let Ok(direction) = Dir3::new(direction) else {
            return limit;
        };
        self.slider
            .spatial_query
            .cast_ray(origin, direction, limit, true, &default())
            .map_or(limit, |hit| hit.distance)
    }

    /// Height of the floor below `position`.
    pub fn floor_below(&self, position: Vec3) -> f32 {
        let origin = position + Vec3::Y * HEADROOM;
        origin.y - self.ray(origin, Vec3::NEG_Y, 100.0)
    }

    /// The first surface an upright `shape` meets when moved from `centre`.
    pub fn touch(
        &self,
        shape: &Collider,
        centre: Vec3,
        direction: Vec3,
        distance: f32,
    ) -> Option<Touch> {
        let direction = Dir3::new(direction).ok()?;
        self.slider
            .spatial_query
            .cast_shape(
                shape,
                centre,
                Quat::IDENTITY,
                direction,
                &ShapeCastConfig::from_max_distance(distance),
                &default(),
            )
            .map(|hit| Touch {
                normal: hit.normal1,
                distance: hit.distance,
            })
    }

    /// Move an upright `shape`, sliding along whatever is in the way.
    /// Returns its new centre and what is left of its velocity.
    pub fn slide(
        &self,
        shape: &Collider,
        centre: Vec3,
        velocity: Vec3,
        seconds: f32,
    ) -> (Vec3, Vec3) {
        let moved = self.slider.move_and_slide(
            shape,
            centre,
            Quat::IDENTITY,
            velocity,
            Duration::from_secs_f32(seconds),
            &MoveAndSlideConfig::default(),
            &default(),
            |_| MoveAndSlideHitResponse::Accept,
        );
        (moved.position, moved.projected_velocity)
    }
}

pub fn plugin(app: &mut App) {
    app.add_plugins(PhysicsPlugins::default());
}

#[cfg(test)]
pub mod testing {
    use bevy::time::TimeUpdateStrategy;

    use super::*;

    /// The collision world without a window, advancing `fps` steps per second.
    pub fn app(fps: f32, colliders: impl IntoIterator<Item = (Collider, Transform)>) -> App {
        app_with(fps, colliders, |_| {})
    }

    /// The same, with whatever `more` adds to it before it starts.
    pub fn app_with(
        fps: f32,
        colliders: impl IntoIterator<Item = (Collider, Transform)>,
        more: impl FnOnce(&mut App),
    ) -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, TransformPlugin, AssetPlugin::default()))
            .init_asset::<Mesh>()
            .add_plugins(plugin)
            .insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
                1.0 / fps,
            )));
        more(&mut app);
        for (collider, transform) in colliders {
            app.world_mut()
                .spawn((RigidBody::Static, collider, transform));
        }
        app.finish();
        app.cleanup();
        // Physics runs on its own clock, so give it time to notice the colliders.
        for _ in 0..(fps / 10.0).ceil() as usize + 2 {
            app.update();
        }
        app
    }
}

#[cfg(test)]
mod tests {
    use bevy::ecs::system::RunSystemOnce;

    use super::*;

    fn with_one_box<T: Send + 'static>(check: impl Fn(Ground) -> T + Send + Sync + 'static) -> T {
        let block = (
            Collider::cuboid(2.0, 2.0, 2.0),
            Transform::from_xyz(0.0, 1.0, 0.0),
        );
        testing::app(60.0, [block])
            .world_mut()
            .run_system_once(move |ground: Ground| check(ground))
            .unwrap()
    }

    #[test]
    fn rays_stop_at_surfaces() {
        let (hit, miss) = with_one_box(|ground| {
            (
                ground.ray(Vec3::new(5.0, 1.0, 0.0), Vec3::NEG_X, 60.0),
                ground.ray(Vec3::new(5.0, 1.0, 0.0), Vec3::X, 60.0),
            )
        });
        assert!((hit - 4.0).abs() < 1e-3);
        assert_eq!(miss, 60.0);
    }

    #[test]
    fn the_floor_is_the_top_of_what_is_below() {
        let floor = with_one_box(|ground| ground.floor_below(Vec3::new(0.0, 5.0, 0.0)));
        assert!((floor - 2.0).abs() < 1e-3);
    }

    #[test]
    fn sliding_keeps_the_speed_along_a_wall() {
        let (centre, velocity) = with_one_box(|ground| {
            let ball = Collider::sphere(0.5);
            ground.slide(
                &ball,
                Vec3::new(1.6, 1.0, 0.0),
                Vec3::new(-4.0, 0.0, 3.0),
                0.1,
            )
        });
        assert!(centre.x >= 1.5, "stays outside the box: {centre}");
        assert!((velocity.z - 3.0).abs() < 1e-2 && velocity.x.abs() < 1e-2);
    }
}
