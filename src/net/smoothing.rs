//! Showing a Skater who is steered on another computer. Their poses arrive late, in bursts,
//! out of order, twice or not at all, and they should still glide.
//!
//! They are shown a little in the past, between two poses that have already arrived. When the
//! news stops they carry on in a straight line for a moment. Whatever turns out to have been
//! wrong fades out instead of jumping.

use std::collections::VecDeque;

use bevy::prelude::*;

use super::pose::Pose;

/// How far behind the newest news a Skater is shown, in seconds. Enough to have the next pose
/// in hand when one is lost or late.
const BEHIND: f64 = 0.1;
/// How long to carry on in a straight line when the news stops.
const GUESS: f64 = 0.25;
/// How fast what is left of a correction fades, per second.
const SETTLE: f32 = 10.0;
/// Further than this from where their speed can have taken them, a Skater was put somewhere
/// else. That is no correction, and is shown at once.
const PUT_ELSEWHERE: f32 = 6.0;
/// Seconds of poses to keep.
const KEEP: f64 = 1.0;
/// And never more poses than this, whatever clock they claim to be from.
const MOST_KEPT: usize = 128;
/// How fast to believe that the news now takes longer, in seconds per second.
const GIVE: f64 = 0.02;

/// What has been heard of a Skater steered elsewhere, and where to show them.
#[derive(Component, Default)]
pub struct Smoothing {
    /// The oldest first.
    poses: VecDeque<Pose>,
    /// How far their clock is ahead of ours, judged by the news that got here fastest.
    lead: Option<f64>,
    heard_at: f64,
    /// What is left of the corrections, which fades.
    slip: Vec3,
    /// The last pose whose jumps and leaps were passed on by [`Self::rise`].
    counted: Option<Counted>,
}

#[derive(Clone, Copy)]
struct Counted {
    at: f64,
    jumps: u32,
    leaps: u32,
}

/// How far apart two poses can be without the Skater having been put elsewhere in between.
/// Their speed says nothing any more after a long gap. Sliding them all that way would send
/// them through walls.
fn reach(from: &Pose, to: &Pose) -> f32 {
    let speed = from.velocity.length().max(to.velocity.length());
    let gap = to.at - from.at;
    match gap > KEEP {
        true => PUT_ELSEWHERE,
        false => PUT_ELSEWHERE + speed * gap as f32,
    }
}

impl Smoothing {
    /// Take in a pose that arrived at `now` on our own clock.
    pub fn hear(&mut self, pose: Pose, now: f64) {
        let before = self.aim(now);
        // How far off a guess can have been, by the news on either side of this.
        let later = self.poses.partition_point(|known| known.at < pose.at);
        let previous = later.checked_sub(1).map(|earlier| self.poses[earlier]);
        let next = self.poses.get(later).copied().unwrap_or(pose);
        let most = previous.map_or(PUT_ELSEWHERE, |previous| {
            reach(&previous, &pose).max(reach(&previous, &next))
        });

        let sample = pose.at - now;
        self.lead = Some(match self.lead {
            Some(lead) => sample.max(lead - GIVE * (now - self.heard_at)),
            None => sample,
        });
        self.heard_at = now;
        if self
            .poses
            .get(later)
            .is_none_or(|known| known.at != pose.at)
        {
            self.poses.insert(later, pose);
        }
        let newest = self.poses.back().map_or(pose.at, |pose| pose.at);
        while self.poses.front().is_some_and(|old| old.at < newest - KEEP)
            || self.poses.len() > MOST_KEPT
        {
            self.poses.pop_front();
        }

        // Knowing more moves where they should be. Keep showing them where they were, and let
        // the difference fade.
        let (Some(before), Some(after)) = (before, self.aim(now)) else {
            return;
        };
        let correction = before.position - after.position;
        self.slip = match correction.length() > most {
            true => Vec3::ZERO,
            false => self.slip + correction,
        };
    }

    /// How many jumps and leaps they made since the last time this was asked, up to the moment
    /// they are shown at. What they did before they were first heard of doesn't count, and
    /// neither does starting again from nothing.
    pub fn rise(&mut self, now: f64) -> (u32, u32) {
        let then = now + self.lead.unwrap_or_default() - BEHIND;
        let (mut jumps, mut leaps) = (0u32, 0u32);
        for pose in self.poses.iter().take_while(|pose| pose.at <= then) {
            if let Some(counted) = self.counted {
                if pose.at <= counted.at {
                    continue;
                }
                jumps = jumps.saturating_add(pose.jumps.saturating_sub(counted.jumps));
                leaps = leaps.saturating_add(pose.leaps.saturating_sub(counted.leaps));
            }
            self.counted = Some(Counted {
                at: pose.at,
                jumps: pose.jumps,
                leaps: pose.leaps,
            });
        }
        (jumps, leaps)
    }

    /// Where to show them at `now`, `seconds` after the last time. Nothing until the first pose.
    pub fn show(&mut self, now: f64, seconds: f32) -> Option<Pose> {
        self.slip *= (-SETTLE * seconds).exp();
        let mut pose = self.aim(now)?;
        pose.position += self.slip;
        pose.eye += self.slip;
        Some(pose)
    }

    /// Where the poses say they were at `now`.
    fn aim(&self, now: f64) -> Option<Pose> {
        let then = now + self.lead? - BEHIND;
        let (first, last) = (self.poses.front()?, self.poses.back()?);
        if then <= first.at {
            return Some(*first);
        }
        if then >= last.at {
            let ahead = then - last.at;
            let guess = last.carried_on(ahead.min(GUESS) as f32);
            if ahead < GUESS {
                return Some(guess);
            }
            // Cut off. They wait there, and don't go on shooting until they are heard again.
            return Some(Pose {
                velocity: Vec3::ZERO,
                fire: false,
                ..guess
            });
        }
        let next = self.poses.partition_point(|pose| pose.at <= then);
        let (from, to) = (self.poses[next - 1], self.poses[next]);
        if from.position.distance(to.position) > reach(&from, &to) {
            return Some(from);
        }
        let along = (then - from.at) / (to.at - from.at);
        Some(from.towards(&to, along as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rng::Rng;

    const FRAME: f64 = 1.0 / 60.0;
    const SPEED: f32 = 12.0;
    /// What a Skater at this speed covers in a frame.
    const STRIDE: f32 = SPEED * FRAME as f32;

    /// Skating a circle, at a time on their own clock.
    fn lap(at: f64) -> Pose {
        let radius = 8.0;
        let angle = at as f32 * SPEED / radius;
        let (sin, cos) = angle.sin_cos();
        Pose {
            at,
            position: Vec3::new(cos, 0.0, sin) * radius,
            velocity: Vec3::new(-sin, 0.0, cos) * SPEED,
            ..default()
        }
    }

    /// Their clock runs this far ahead of ours.
    const AHEAD: f64 = 40.0;

    /// Deliver their laps the way `arrives` says: when a pose sent at some time gets here, if
    /// it does. Returns, per frame, where they were shown and where the poses alone put them.
    fn watch(
        seconds: f64,
        mut arrives: impl FnMut(f64) -> Option<f64>,
    ) -> (Smoothing, Vec<(f64, Vec3, Vec3)>) {
        let mut smoothing = Smoothing::default();
        let frames = (seconds / FRAME).round() as usize;
        let mut post: Vec<(f64, Pose)> = (0..frames)
            .map(|frame| frame as f64 * FRAME)
            .filter_map(|sent| Some((arrives(sent)?, lap(sent + AHEAD))))
            .collect();
        let mut seen = Vec::new();
        for frame in 0..frames {
            let now = frame as f64 * FRAME;
            post.retain(|(arrival, pose)| {
                let here = *arrival <= now;
                if here {
                    smoothing.hear(*pose, now);
                }
                !here
            });
            let aim = smoothing.aim(now).map(|pose| pose.position);
            if let (Some(shown), Some(aim)) = (smoothing.show(now, FRAME as f32), aim) {
                seen.push((now, shown.position, aim));
            }
        }
        (smoothing, seen)
    }

    fn largest_step(places: impl Iterator<Item = Vec3>) -> f32 {
        let places: Vec<_> = places.collect();
        let steps = places.windows(2).map(|pair| pair[0].distance(pair[1]));
        steps.fold(0.0, f32::max)
    }

    #[test]
    fn a_steady_stream_shows_them_where_they_were_a_moment_ago() {
        let (_, seen) = watch(2.0, |sent| Some(sent + 0.03));
        assert!(seen.len() > 100);
        for (now, shown, _) in seen.into_iter().skip(30) {
            // The first pose to arrive was sent on a frame, and is seen on the next one.
            let was = lap(now + AHEAD - BEHIND - 2.0 * FRAME).position;
            assert!(shown.distance(was) < 0.02, "{shown} for {was} at {now}");
        }
    }

    #[test]
    fn it_stays_smooth_when_poses_are_late_missing_or_out_of_order() {
        let mut rng = Rng::new(7);
        let (_, seen) = watch(6.0, |sent| {
            // A fifth gets lost, the rest take 50 to 130 ms, and for a while nothing arrives.
            let lost = rng.chance(0.2) || (2.0..2.3).contains(&sent);
            let took = 0.05 + rng.range(0.0, 0.08) as f64;
            (!lost).then_some(sent + took)
        });
        let shown = largest_step(seen.iter().map(|(_, shown, _)| *shown));
        let aimed = largest_step(seen.iter().map(|(.., aim)| *aim));
        assert!(aimed > 3.0 * STRIDE, "the poses alone jump: {aimed}");
        assert!(shown < 1.6 * STRIDE, "what is shown does not: {shown}");

        let (now, last, _) = seen.last().copied().unwrap();
        let was = lap(now + AHEAD - BEHIND - 0.05 - 2.0 * FRAME).position;
        assert!(last.distance(was) < 0.5, "{last} for {was}");
    }

    #[test]
    fn a_pose_that_arrives_twice_or_too_late_changes_nothing() {
        let (mut smoothing, seen) = watch(1.0, |sent| Some(sent + 0.03));
        let now = seen.last().unwrap().0;
        let before = smoothing.aim(now).unwrap();
        let count = smoothing.poses.len();
        smoothing.hear(lap(AHEAD + 0.5), now);
        smoothing.hear(lap(AHEAD - 5.0), now);
        assert_eq!(smoothing.poses.len(), count);
        assert_eq!(smoothing.aim(now).unwrap(), before);
        assert_eq!(smoothing.slip, Vec3::ZERO);
    }

    #[test]
    fn without_news_they_carry_on_for_a_moment_and_then_wait() {
        let (mut smoothing, seen) = watch(1.0, |sent| (sent < 0.5).then_some(sent + 0.03));
        let last = lap(AHEAD + 0.5 - FRAME);
        let (_, stopped, _) = seen.last().copied().unwrap();
        let carried = stopped.distance(last.position);
        let most = SPEED * GUESS as f32;
        assert!((carried - most).abs() < 0.01, "carried on for {carried} m");
        let later = smoothing.show(60.0, 1.0).unwrap().position;
        assert!(later.distance(stopped) < 1e-3);

        // Nor do they go on shooting, or sound as if they were still skating.
        let mut smoothing = Smoothing::default();
        let shooting = Pose {
            fire: true,
            ..lap(AHEAD)
        };
        smoothing.hear(shooting, 0.0);
        let soon = smoothing.show(BEHIND + 0.5 * GUESS, 0.0).unwrap();
        assert!(soon.fire && soon.velocity == shooting.velocity);
        let later = smoothing.show(BEHIND + 1.1 * GUESS, 0.0).unwrap();
        assert!(!later.fire && later.velocity == Vec3::ZERO);
    }

    #[test]
    fn a_gap_in_the_news_never_makes_a_fast_skater_jump() {
        for (speed, gap) in [(24.0, 0.25), (30.0, 0.3), (30.0, 0.5), (30.0, 0.8)] {
            let mut smoothing = Smoothing::default();
            let mut seen = Vec::new();
            for frame in 0..180 {
                let now = frame as f64 * FRAME;
                if !(1.0..1.0 + gap).contains(&now) {
                    let pose = Pose {
                        at: now + AHEAD,
                        position: Vec3::X * speed * now as f32,
                        velocity: Vec3::X * speed,
                        ..default()
                    };
                    smoothing.hear(pose, now);
                }
                seen.push(smoothing.show(now, FRAME as f32).unwrap().position.x);
            }
            let steps = || seen.windows(2).map(|pair| pair[1] - pair[0]);
            let (least, most) = (
                steps().fold(f32::MAX, f32::min),
                steps().fold(f32::MIN, f32::max),
            );
            let case = format!("{speed} m/s, {gap} s: steps from {least} to {most}");
            assert!(least > -1e-3, "never backwards. {case}");
            // What went wrong during the gap fades by a sixth each frame.
            let wrong = speed * (gap - GUESS).max(0.0) as f32;
            assert!(most < speed * FRAME as f32 * 1.1 + wrong / 6.0, "{case}");
            let there = speed * (179.0 * FRAME - BEHIND) as f32;
            assert!((seen[179] - there).abs() < 0.1, "catches up. {case}");
        }
    }

    #[test]
    fn after_a_long_gap_a_fast_skater_is_soon_in_the_right_place() {
        let speed = 24.0;
        for gap in [1.5, 4.0] {
            let mut smoothing = Smoothing::default();
            let frames = |seconds: f64| (seconds / FRAME).round() as usize;
            let back = frames(1.0 + gap);
            for frame in 0..back + 60 {
                let now = frame as f64 * FRAME;
                if frame < frames(1.0) || frame >= back {
                    let pose = Pose {
                        at: now + AHEAD,
                        position: Vec3::X * speed * now as f32,
                        velocity: Vec3::X * speed,
                        ..default()
                    };
                    smoothing.hear(pose, now);
                }
                let shown = smoothing.show(now, FRAME as f32).unwrap().position.x;
                let off = (shown - speed * (now - BEHIND) as f32).abs();
                // They wait in the first place heard of until it is time to move on.
                let most = match frame.checked_sub(back) {
                    Some(0..9) => speed * BEHIND as f32 + 0.1,
                    Some(_) => 0.1,
                    None => continue,
                };
                let since = frame - back;
                assert!(off < most, "{gap} s: {off} m off {since} frames later");
            }
        }
    }

    #[test]
    fn every_jump_counts_once_and_only_from_when_they_are_first_heard() {
        let mut smoothing = Smoothing::default();
        let mut hear = |at: f64, jumps, leaps| {
            let pose = Pose {
                at,
                jumps,
                leaps,
                ..default()
            };
            smoothing.hear(pose, at);
            smoothing.rise(at + BEHIND)
        };
        assert_eq!(hear(1.0, 20, 7), (0, 0), "what came before is no news");
        assert_eq!(hear(1.1, 20, 7), (0, 0));
        assert_eq!(hear(1.2, 22, 8), (2, 1));
        assert_eq!(hear(1.15, 21, 7), (0, 0), "too late to count");
        assert_eq!(hear(1.3, 0, 0), (0, 0), "starting again");
        assert_eq!(hear(1.4, 1, 0), (1, 0));
    }

    #[test]
    fn only_so_many_poses_are_kept() {
        let mut smoothing = Smoothing::default();
        for step in 0..1000 {
            smoothing.hear(lap(AHEAD + step as f64 * 1e-6), 0.0);
        }
        assert_eq!(smoothing.poses.len(), MOST_KEPT);
        let newest = smoothing.poses.back().unwrap().at;
        assert_eq!(newest, AHEAD + 999.0 * 1e-6);
    }

    #[test]
    fn a_skater_who_is_put_elsewhere_is_there_at_once() {
        let far = Vec3::new(40.0, 0.0, 40.0);
        let mut smoothing = Smoothing::default();
        let mut seen = Vec::new();
        for frame in 0..120 {
            let now = frame as f64 * FRAME;
            let mut pose = lap(now + AHEAD);
            if frame >= 60 {
                pose.position += far;
            }
            smoothing.hear(pose, now);
            seen.push(smoothing.show(now, FRAME as f32).unwrap().position);
        }
        let steps: Vec<_> = seen
            .windows(2)
            .map(|pair| pair[0].distance(pair[1]))
            .collect();
        let big = steps.iter().filter(|step| **step > 2.0 * STRIDE).count();
        assert_eq!(big, 1, "one step takes them there: {steps:?}");
        assert!(seen[119].distance(lap(119.0 * FRAME + AHEAD - BEHIND).position + far) < 0.05);
    }
}
