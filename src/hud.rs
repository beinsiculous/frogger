//! Where the HUD sits.
//!
//! Every element is laid out in **board space** — the board's own `WIN_W` x
//! `WIN_H` rectangle, its top-left at the origin — and translated to the screen
//! by the same camera as the chickens. The editor can pan or zoom the board.
//! A smaller window crops the HUD and the art together so the timer always
//! sits under its row of life icons.

use engine_core::prelude::*;

use crate::constants::*;

#[derive(Clone, Copy)]
pub(crate) struct Board {
    origin: Vec2,
    pub(crate) zoom: f32,
}

impl Board {
    pub(crate) fn projected(camera: &Camera) -> Self {
        Self {
            origin: camera.world_to_screen(Vec2::ZERO)
                - Vec2::new(WIN_W, WIN_H) * (0.5 * camera.zoom),
            zoom: camera.zoom,
        }
    }

    pub(crate) fn point(self, position: Vec2) -> Vec2 {
        self.origin + position * self.zoom
    }

    pub(crate) fn rect(self, area: Rect) -> Rect {
        Rect::from_pos_size(self.point(area.position()), area.size() * self.zoom)
    }

    pub(crate) fn visible_lanes(self, view: Rect) -> Rect {
        let top_left = (view.min() - self.origin) / self.zoom;
        let bottom_right = (view.max() - self.origin) / self.zoom;
        Rect::from_min_max(
            top_left.max(Vec2::new(0., BAND)),
            bottom_right.min(Vec2::new(WIN_W, WIN_H - BAND)),
        )
    }

    pub(crate) fn score(self) -> Vec2 {
        self.point(Vec2::new(HUD_TEXT_MARGIN, TOP_BAND_TEXT_Y))
    }

    pub(crate) fn round_line(self) -> Vec2 {
        self.point(Vec2::new(WIN_W / 2.0, TOP_BAND_TEXT_Y))
    }

    pub(crate) fn pause_hint(self) -> Vec2 {
        self.point(Vec2::new(WIN_W - 150.0, TOP_BAND_TEXT_Y))
    }

    pub(crate) fn chaos_banner(self) -> Vec2 {
        self.point(Vec2::new(WIN_W / 2.0, WIN_H - BANNER_INSET))
    }

    pub(crate) fn timer_bar(self, player: usize, player_count: usize) -> Rect {
        let (left, top, width, height) = bar_in_board_space(player, player_count);
        self.rect(Rect::new(left, top, width, height))
    }

    pub(crate) fn timer_label(self, player: usize, player_count: usize) -> Vec2 {
        let (left, top, _, _) = bar_in_board_space(player, player_count);
        self.point(Vec2::new(
            left - TIMER_LABEL_GUTTER,
            top + TIMER_BAR_H - 2.0,
        ))
    }
}

/// A player's bar in board space: their slot is `WIN_W` wide and the bar is
/// inset by the same margin on each side, so the space the icons ride in
/// travels with it.
fn bar_in_board_space(player: usize, player_count: usize) -> (f32, f32, f32, f32) {
    let slot_width = WIN_W / player_count.max(1) as f32;
    (
        player as f32 * slot_width + TIMER_BAR_MARGIN,
        WIN_H - BAND + (BAND - TIMER_BAR_H) / 2.0,
        slot_width - 2.0 * TIMER_BAR_MARGIN,
        TIMER_BAR_H,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn board(size: Vec2) -> Board {
        Board::projected(&Camera::new(Vec2::ZERO, size))
    }

    #[test]
    fn pan_and_zoom_keep_the_life_bar_on_the_same_board_as_the_bird() {
        let mut camera = Camera::new(Vec2::new(-56., 110.), Vec2::new(1000., 740.));
        camera.zoom = 0.5;
        let board = Board::projected(&camera);
        let bar = board.timer_bar(1, 2);
        let middle = Vec2::new(WIN_W * 0.25, (BAND - WIN_H) * 0.5);
        assert!(bar.center().distance(camera.world_to_screen(middle)) < 0.001);
        assert_eq!(bar.height, TIMER_BAR_H * camera.zoom);
        let view = Rect::from_pos_size(Vec2::ZERO, camera.viewport_size);
        assert_eq!(
            board.visible_lanes(view),
            Rect::new(0., BAND, WIN_W, WIN_H - BAND * 2.)
        );
    }

    /// The board's own window, and three others a player can drag it to.
    const WINDOWS: [Vec2; 4] = [
        Vec2::new(WIN_W, WIN_H),
        Vec2::new(720.0, 720.0),
        Vec2::new(900.0, 768.0),
        Vec2::new(1280.0, 900.0),
    ];

    #[test]
    fn test_the_board_fills_its_own_window() {
        assert_eq!(board(Vec2::new(WIN_W, WIN_H)).origin, Vec2::ZERO);
    }

    #[test]
    fn test_every_hud_element_keeps_its_place_on_the_board() {
        // Each element, pulled back into board space, is the same at every
        // window size: the origin moves, nothing else does. An element that
        // laid itself out from the window's edges — a slot width taken from
        // the window, say — would land somewhere else here.
        let reference = Vec2::new(WIN_W, WIN_H);
        for window in WINDOWS {
            let shift = board(window).origin - board(reference).origin;
            for (window_point, reference_point) in [
                (board(window).score(), board(reference).score()),
                (board(window).round_line(), board(reference).round_line()),
                (board(window).pause_hint(), board(reference).pause_hint()),
                (
                    board(window).chaos_banner(),
                    board(reference).chaos_banner(),
                ),
                (
                    board(window).timer_label(0, 1),
                    board(reference).timer_label(0, 1),
                ),
                (
                    board(window).timer_label(1, 2),
                    board(reference).timer_label(1, 2),
                ),
            ] {
                assert_eq!(window_point - reference_point, shift, "at {window}");
            }
            for (player, count) in [(0, 1), (0, 2), (1, 2)] {
                let bar = board(window).timer_bar(player, count);
                let at_reference = board(reference).timer_bar(player, count);
                assert_eq!(
                    Rect::new(bar.x - shift.x, bar.y - shift.y, bar.width, bar.height,),
                    at_reference,
                    "player {player} of {count} at {window}"
                );
            }
        }
    }

    #[test]
    fn test_the_bars_and_their_icons_keep_the_same_relation_at_any_window() {
        // The icons are world sprites, so they crop with the board; the bars
        // must stay the same distance from them. Board space is the meeting
        // point: the bar's own row, measured from the board's top-left, is
        // what the icons' world row already is.
        for (player, count) in [(0, 1), (0, 2), (1, 2)] {
            let bar = board(Vec2::new(WIN_W, WIN_H)).timer_bar(player, count);
            assert_eq!(bar.y, WIN_H - BAND + (BAND - TIMER_BAR_H) / 2.0);
            assert_eq!(bar.height, TIMER_BAR_H);
            // Centred under its own slot, inset by the same margin each side.
            let slot_width = WIN_W / count as f32;
            let slot_left = player as f32 * slot_width;
            assert_eq!(bar.x - slot_left, TIMER_BAR_MARGIN);
            assert_eq!(
                slot_left + slot_width - (bar.x + bar.width),
                TIMER_BAR_MARGIN
            );
        }
    }

    #[test]
    fn test_a_slot_is_the_boards_width_however_wide_the_window_is() {
        // The defect this guards: a bar laid out from the window would grow
        // with it while the life icons above it stayed on the board.
        let wide = Vec2::new(1280.0, 768.0);
        let narrow = Vec2::new(720.0, 768.0);
        for (player, count) in [(0, 2), (1, 2)] {
            assert_eq!(
                board(wide).timer_bar(player, count).width,
                board(narrow).timer_bar(player, count).width,
                "player {player}'s bar stretched with the window"
            );
        }
    }
}
