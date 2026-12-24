//! The whole game with fingers alone, through the engine's real frame.

use engine_core::prelude::*;
use engine_core::test_support::{row_centre, GameHarness, TouchMatch};

use crate::menu::chaos_panel;
use crate::test_support::title_harness;
use crate::types::*;

#[test]
fn a_match_starts_steers_pauses_resumes_and_restarts_by_touch_alone() {
    let walk = TouchMatch::<FroggerGame> {
        rows: vec![
            |game, ctx| row_centre(&title_layout("", ctx.window_size, game.title_art.as_ref(), &crate::constants::TITLE_MENU, ctx.touch.menu_scale()).panel, 0),
            |_, ctx| row_centre(&chaos_panel("", ctx.window_size, ctx.touch.menu_scale()), 0),
        ],
        in_a_match: |game| game.state == GameState::Playing,
        pause: |game| &game.pause,
        mark: |game| game.score = 777,
        is_marked: |game| game.score == 777,
        steers: (GameAction::MoveLeft, |harness| harness.game().chickens[0].x),
    };
    GameHarness::play_a_match_by_touch(title_harness, &walk);
}
