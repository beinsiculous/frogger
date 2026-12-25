//! The whole game with fingers alone, through the engine's real frame.

use engine_core::prelude::*;
use engine_core::test_support::{row_centre, GameHarness, PhoneScreen, TouchMatch};

use crate::menu::chaos_panel;
use crate::test_support::{drawn_at, title_harness, FRAME};
use crate::types::*;

#[test]
fn the_enlarged_title_opens_players_and_menu_cancels() {
    for screen in [PhoneScreen::Portrait, PhoneScreen::Landscape] {
        let mut harness = title_harness();
        harness.use_phone(screen);
        harness.steps(3, FRAME);
        harness.context(|game, ctx| {
            let panel = title_layout(
                "",
                ctx.window_size,
                game.title_art.as_ref(),
                &crate::constants::TITLE_MENU,
                ctx.touch.menu_scale(),
            )
            .panel;
            let bounds = panel.panel_rect();
            assert!(bounds.left() >= 0. && bounds.right() <= ctx.window_size.x);
            assert!(bounds.top() >= 0. && bounds.bottom() <= ctx.window_size.y);
        });
        harness.tap_window(drawn_at(&harness, "Players"));
        harness.steps(3, FRAME);
        assert!(harness.game().wardrobe.as_ref().unwrap().is_open());
        harness.context(|_, ctx| {
            assert_eq!(ctx.strings.tr("players.touch"), "Tap to choose. Menu cancels.");
        });
        // The harness has no save location, so this warning takes the hint's place.
        assert!(harness.draws_text("Session only. Storage unavailable."));
        harness.tap_control(GameAction::Menu);
        harness.steps(3, FRAME);
        assert!(!harness.game().wardrobe.as_ref().unwrap().is_open());
    }
}

#[test]
fn touch_pause_shows_players_without_the_keyboard_hint() {
    for screen in [PhoneScreen::Portrait, PhoneScreen::Landscape] {
        let mut harness = crate::test_support::harness(GameMode::TwoPlayerCoop, ChaosMode::Normal);
        harness.use_phone(screen);
        harness.steps(3, FRAME);
        let hint = harness.context(|_, ctx| ctx.strings.tr("pause.hint").to_string());
        assert!(hint.contains("ESC"));
        harness.tap_control(GameAction::Menu);
        harness.steps(3, FRAME);
        assert!(harness.game().pause.is_active());
        assert!(harness.draws_text("Players"));
        assert!(!harness.draws_text(&hint));
        harness.tap_control(GameAction::Menu);
        assert!(!harness.game().pause.is_active());
    }
}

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
