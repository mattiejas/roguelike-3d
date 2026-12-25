//! Health, items held, run stats, and the messages shown on pickup and death.

use bevy::prelude::*;

use crate::{
    GameState, Step,
    combat::Health,
    enemy::Run,
    items::{Inventory, Item},
    player::{Player, Velocity},
};

const INK: Color = Color::srgb(0.07, 0.05, 0.12);
const PAPER: Color = Color::srgb(1.0, 0.97, 0.90);

/// The message shown for a moment after picking something up.
#[derive(Resource, Default)]
pub struct Toast {
    text: String,
    left: f32,
}

impl Toast {
    pub fn show(&mut self, item: Item) {
        self.text = format!("{}\n{}", item.name(), item.description());
        self.left = 2.5;
    }
}

#[derive(Component)]
struct HealthFill;
#[derive(Component)]
struct HealthText;
#[derive(Component)]
struct StatsText;
#[derive(Component)]
struct ToastText;
#[derive(Component)]
struct ItemRow(Item);
#[derive(Component)]
struct ItemCount(Item);

fn text(content: &str, size: f32) -> impl Bundle {
    (
        Text::new(content),
        TextFont {
            font_size: FontSize::Px(size),
            ..default()
        },
        TextColor(INK),
    )
}

fn panel(node: Node) -> impl Bundle {
    (
        Node {
            border: UiRect::all(px(3)),
            padding: UiRect::axes(px(12), px(6)),
            border_radius: BorderRadius::all(px(8)),
            ..node
        },
        BorderColor::all(INK),
        BackgroundColor(PAPER),
    )
}

fn build(mut commands: Commands) {
    let absolute = || Node {
        position_type: PositionType::Absolute,
        ..default()
    };

    // Crosshair.
    commands
        .spawn(Node {
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..absolute()
        })
        .with_child((
            Node {
                width: px(10),
                height: px(10),
                border: UiRect::all(px(2)),
                border_radius: BorderRadius::all(px(5)),
                ..default()
            },
            BorderColor::all(INK),
            BackgroundColor(PAPER),
        ));

    // Health bar.
    commands
        .spawn((
            Node {
                left: px(20),
                bottom: px(20),
                width: px(300),
                height: px(32),
                border: UiRect::all(px(3)),
                border_radius: BorderRadius::all(px(8)),
                align_items: AlignItems::Center,
                justify_content: JustifyContent::Center,
                overflow: Overflow::clip(),
                ..absolute()
            },
            BorderColor::all(INK),
            BackgroundColor(PAPER),
        ))
        .with_children(|bar| {
            bar.spawn((
                HealthFill,
                Node {
                    left: px(0),
                    top: px(0),
                    bottom: px(0),
                    width: percent(100),
                    ..absolute()
                },
                BackgroundColor(Color::srgb(0.95, 0.40, 0.40)),
            ));
            bar.spawn((HealthText, text("", 17.0)));
        });

    commands
        .spawn(panel(Node {
            top: px(20),
            left: px(20),
            ..absolute()
        }))
        .with_child((StatsText, text("", 18.0)));

    // One row per item, hidden until you own it.
    commands
        .spawn(Node {
            top: px(20),
            right: px(20),
            flex_direction: FlexDirection::Column,
            align_items: AlignItems::End,
            row_gap: px(6),
            ..absolute()
        })
        .with_children(|list| {
            for item in Item::ALL {
                list.spawn((
                    ItemRow(item),
                    panel(Node {
                        display: Display::None,
                        ..default()
                    }),
                ))
                .insert(BackgroundColor(item.color()))
                .with_child((ItemCount(item), text("", 17.0)));
            }
        });

    // Pickup and death messages.
    commands
        .spawn(Node {
            top: percent(20),
            width: percent(100),
            justify_content: JustifyContent::Center,
            ..absolute()
        })
        .with_children(|row| {
            row.spawn(panel(Node {
                display: Display::None,
                ..default()
            }))
            .with_child((
                ToastText,
                text("", 22.0),
                TextLayout::justify(Justify::Center),
            ));
        });

    commands
        .spawn(Node {
            right: px(20),
            bottom: px(20),
            ..absolute()
        })
        .with_child((
            text(
                "WASD skate   Mouse aim   Left click shoot   T slimes on/off   Esc free mouse\n\
                 Space jump, hold it at a wall to ride, let go to leap",
                14.0,
            ),
            TextLayout::justify(Justify::Right),
        ));
}

fn update_stats(
    run: Res<Run>,
    player: Single<(&Health, &Inventory, &Velocity), With<Player>>,
    mut fill: Single<&mut Node, (With<HealthFill>, Without<ItemRow>)>,
    mut health_text: Single<&mut Text, (With<HealthText>, Without<StatsText>, Without<ItemCount>)>,
    mut stats: Single<&mut Text, (With<StatsText>, Without<ItemCount>)>,
    mut rows: Query<(&ItemRow, &mut Node)>,
    mut counts: Query<(&ItemCount, &mut Text)>,
) {
    let (health, inventory, velocity) = *player;
    fill.width = percent(100.0 * health.current / health.max);
    health_text.0 = format!("{:.0} / {:.0}", health.current.ceil(), health.max);
    let seconds = run.seconds as u32;
    stats.0 = format!(
        "{:.0} km/h   {:02}:{:02}   Kills {}",
        velocity.0.length() * 3.6,
        seconds / 60,
        seconds % 60,
        run.kills
    );
    for (row, mut node) in &mut rows {
        node.display = match inventory.count(row.0) {
            0 => Display::None,
            _ => Display::Flex,
        };
    }
    for (count, mut text) in &mut counts {
        text.0 = format!("{}  x{}", count.0.name(), inventory.count(count.0));
    }
}

fn update_toast(
    time: Res<Time>,
    state: Res<State<GameState>>,
    run: Res<Run>,
    mut toast: ResMut<Toast>,
    message: Single<(&mut Text, &ChildOf), With<ToastText>>,
    mut nodes: Query<&mut Node>,
) {
    let (mut text, parent) = message.into_inner();
    toast.left -= time.delta_secs();
    let content = match state.get() {
        GameState::Dead => Some(format!(
            "You died\n{} kills\nPress R to try again",
            run.kills
        )),
        GameState::Playing if toast.left > 0.0 => Some(toast.text.clone()),
        GameState::Playing => None,
    };
    if let Ok(mut node) = nodes.get_mut(parent.parent()) {
        node.display = match content {
            Some(_) => Display::Flex,
            None => Display::None,
        };
    }
    text.0 = content.unwrap_or_default();
}

fn restart(keys: Res<ButtonInput<KeyCode>>, mut next: ResMut<NextState<GameState>>) {
    if keys.just_pressed(KeyCode::KeyR) {
        next.set(GameState::Playing);
    }
}

pub fn plugin(app: &mut App) {
    app.init_resource::<Toast>()
        .add_systems(Startup, build)
        .add_systems(
            Update,
            (
                restart
                    .in_set(Step::Input)
                    .run_if(in_state(GameState::Dead)),
                (update_stats, update_toast).in_set(Step::Present),
            ),
        );
}
