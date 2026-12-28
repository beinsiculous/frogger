//! Keep the private name beside its row of lives. Markers travel with the
//! two active birds even when they share a square or wear the same hat.
use crate::{constants::*, hud, spawning, types::FroggerGame};
use engine_core::{
    players_menu::{markers, names::draw_name},
    prelude::*,
};

/// A name's row beside the lives, and how far it stands over the timer bar.
const NAME_HEIGHT: f32 = 24.0;
const NAME_GAP: f32 = 2.0;

impl FroggerGame {
    pub(crate) fn draw_players(&self, ctx: &mut GameContext, board: hud::Board) {
        let Some(players) = &self.wardrobe else {
            return;
        };
        let lanes = board.visible_lanes(ctx.game_ui_bounds());
        let count = self.mode.player_count();
        let mut centers = [None; 2];
        for (index, chicken) in self.chickens.iter().enumerate() {
            if let Some(name) = players.label(index) {
                let last =
                    spawning::life_icon_position(self.mode, index, (STARTING_LIVES - 1) as usize);
                let left = WIN_W * 0.5 + last.x + LIFE_ICON_PITCH * 0.5;
                let right = WIN_W * (index + 1) as f32 / count as f32 - HUD_TEXT_MARGIN;
                let top = WIN_H - (BAND + TIMER_BAR_H) * 0.5 - NAME_HEIGHT - NAME_GAP;
                draw_name(
                    ctx.ui,
                    &name,
                    board.rect(Rect::new(left, top, right - left, NAME_HEIGHT)),
                    TextAlign::Left,
                    Color::WHITE,
                );
            }
            if chicken.active() {
                let Some(transform) = chicken
                    .entity
                    .and_then(|actor| ctx.world.get::<Transform2D>(actor))
                else {
                    continue;
                };
                let point = transform.position;
                let center = Vec2::new(WIN_W, WIN_H) * 0.5 + Vec2::new(point.x, -point.y);
                centers[index] = lanes.contains(center).then_some(center);
            }
        }
        if count == 2 {
            let labels = plates(lanes, centers).map(|label| label.map(|area| board.rect(area)));
            markers::draw_seats(ctx.ui, labels, ctx.identities);
        }
    }
}

/// Put the plate at foot level inside the current lane. A plate directly
/// above a waiting bird can hide the cart about to cross the next square.
/// Leave the shared layout to resolve a pair boxed in against a wall.
fn plates(board: Rect, centers: [Option<Vec2>; 2]) -> [Option<Rect>; 2] {
    const SIZE: Vec2 = Vec2::new(24., 16.);
    let mut labels = [None; 2];
    for (index, preferred) in [(0, -1.), (1, 1.)] {
        let Some(center) = centers[index] else {
            continue;
        };
        let clear = |bounds: &Rect| {
            board.contains(bounds.min())
                && board.contains(bounds.max())
                && !centers
                    .iter()
                    .flatten()
                    .any(|bird| bounds.expand(24.).contains(*bird))
                && !labels
                    .iter()
                    .flatten()
                    .any(|label: &Rect| bounds.expand(13.).contains(label.center()))
        };
        let position = [preferred, -preferred]
            .map(|side| Rect::centered(center + Vec2::new(38. * side, 14.), SIZE));
        let Some(label) = position.into_iter().find(clear) else {
            return markers::layout(board, centers, 25.);
        };
        labels[index] = Some(label);
    }
    labels
}

#[test]
fn moving_together_or_apart_leaves_room_for_the_next_cart() {
    let board = Rect::new(0., BAND, WIN_W, WIN_H - BAND * 2.);
    let one = Vec2::new(264., 672.);
    for offset in [-96., -48., 0., 48., 96.] {
        let two = one + Vec2::new(offset, 0.);
        let labels = plates(board, [Some(one), Some(two)]).map(Option::unwrap);
        assert!((labels[0].center().x - labels[1].center().x).abs() >= labels[0].width);
        for label in labels {
            assert!(label.top() >= one.y - TILE / 2. && label.bottom() <= board.bottom());
            for center in [one, two] {
                assert!(!label.expand(24.).contains(center));
            }
        }
    }
}
