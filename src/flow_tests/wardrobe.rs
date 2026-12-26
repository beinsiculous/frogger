//! Drive the pause menu while the flock is mid-hop, nesting and waiting
//! for its next life. Both the timer and the lane positions must stand still.
use super::*;
use crate::test_support::{chicken, clip_of};
use engine_core::test_support::DrawCommand;
use KeyCode::*;
type Run = GameHarness<FroggerGame>;

fn sprite(run: &Run, entity: EntityId) -> &Sprite {
    run.world().get::<Sprite>(entity).unwrap()
}

fn texture(run: &Run, index: usize) -> u32 {
    sprite(run, chicken(run, index)).texture_handle
}

fn change(run: &mut Run, index: usize, feather: bool, gear: KeyCode, save: bool) {
    run.tap(Escape);
    run.tap(ArrowDown);
    run.tap(Enter);
    assert!(run.game().wardrobe.as_ref().unwrap().is_open());
    let coop = run.game().mode == GameMode::TwoPlayerCoop;
    if coop {
        if index == 1 {
            run.tap(ArrowRight);
        }
        run.tap(ArrowDown);
    }
    if feather {
        run.tap(ArrowRight);
    }
    run.tap(ArrowDown);
    run.tap(gear);
    if save {
        for _ in 0..3 + usize::from(coop) {
            run.tap(ArrowUp);
        }
        run.tap(Enter);
        if run.game().wardrobe.as_ref().unwrap().is_open() {
            run.tap(Enter);
        }
    } else {
        run.tap(Escape);
    }
    assert!(run.game().pause.is_active());
    assert!(!run.game().wardrobe.as_ref().unwrap().is_open());
}

#[test]
fn the_gear_changes_mid_hop_without_a_second_hop_or_time_passing() {
    let mut run = harness(GameMode::TwoPlayerCoop, ChaosMode::Normal);
    run.tap(ArrowRight);
    let actor = chicken(&run, 1);
    let state = |run: &Run| {
        let bird = &run.game().chickens[1];
        let animation = run.world().get::<SpriteAnimation>(actor).unwrap();
        (
            bird.entity,
            bird.row,
            bird.x,
            bird.timer,
            bird.lives,
            run.game().score,
            run.game().play_time,
            lane_on_row(run.game(), START_ROW - 1).xs.clone(),
            state_of(run.world(), actor),
            animation.current_frame,
            animation.time_accumulator,
            animation.current_clip.clone(),
        )
    };
    let before = state(&run);
    assert_eq!(clip_of(run.world(), actor), Some(Facing::East.jump_state()));
    let bare = texture(&run, 1);
    let first = texture(&run, 0);
    assert_ne!(first, bare);
    change(&mut run, 1, true, ArrowLeft, true);
    assert_eq!(state(&run), before);
    let cap = texture(&run, 1);
    assert_ne!(cap, bare);
    assert_eq!(texture(&run, 0), first);
    assert_eq!(sprite(&run, actor).offset, CHICKEN_ROUND.sprite_offset());
    let clip = crate::wardrobe::plumage(&run.game().sheets.chickens[1]).icon;
    assert_eq!(clip, "round_shell");
    for &icon in run.game().life_icons.iter().skip(STARTING_LIVES as usize) {
        assert_eq!(clip_of(run.world(), icon).as_deref(), Some(clip));
    }
    run.tap(Escape);
    change(&mut run, 1, false, ArrowRight, false);
    assert_eq!(texture(&run, 1), cap);
    run.tap(Escape);
    change(&mut run, 1, false, ArrowRight, true);
    assert_ne!(texture(&run, 1), cap);
    assert_eq!(run.game().sheets.chickens[1].path, CHICKEN_ROUND.path);
    assert_eq!(texture(&run, 1), first);
}

#[test]
fn the_first_crossing_after_reload_matches_both_birds_and_their_lives() {
    use engine_core::players::{Outfit, Roster, Seat};
    let mut run = title_harness();
    let mut roster = Roster::default();
    let mut draft = roster.players().clone();
    let kit = draft
        .create("Kit", Outfit::new("barred", Some("shell")))
        .unwrap();
    let sky = draft
        .create("Sky", Outfit::new("speckle", Some("chef")))
        .unwrap();
    draft.select(Seat::One, Some(kit)).unwrap();
    draft.select(Seat::Two, Some(sky)).unwrap();
    roster.apply(&draft).unwrap();
    run.context(|game, ctx| {
        game.wardrobe = Some(crate::wardrobe::load_for_roster(
            ctx,
            &game.sheets.chickens[0],
            roster,
        ));
    });
    for key in [ArrowDown, Enter, Enter] {
        run.tap(key);
    }
    let textures = [0, 1].map(|index| texture(&run, index));
    run.context(|_, ctx| {
        assert_eq!(
            textures.map(|handle| ctx.assets.texture_path(handle)),
            [
                Some("sprites/ai_chicken_barred_shell.png"),
                Some("sprites/ai_chicken_speckle_chef.png")
            ]
        );
    });
    assert_eq!(run.game().life_icons.len(), 2 * STARTING_LIVES as usize);
    for (index, &icon) in run.game().life_icons.iter().enumerate() {
        let expected = ["tall_shell", "round_chef"][index / STARTING_LIVES as usize];
        assert_eq!(clip_of(run.world(), icon).as_deref(), Some(expected));
    }
}

#[test]
fn each_nest_keeps_the_arriving_hat_until_round_clear() {
    let mut run = harness(GameMode::SinglePlayer, ChaosMode::Normal);
    let bare = texture(&run, 0);
    change(&mut run, 0, false, ArrowRight, true);
    let chef = texture(&run, 0);
    assert_ne!(chef, bare);
    run.tap(Escape);
    fill_nest(&mut run, 0);
    let seated = run.game().seated[0].unwrap();
    assert_eq!(sprite(&run, seated).texture_handle, chef);
    let score = run.game().score;
    change(&mut run, 0, false, ArrowRight, true);
    let shell = texture(&run, 0);
    assert!(![chef, bare].contains(&shell));
    assert_eq!(run.game().homes, [true, false, false, false, false]);
    assert_eq!(run.game().score, score);
    assert_eq!(run.game().seated[0], Some(seated));
    assert_eq!(sprite(&run, seated).texture_handle, chef);
    assert_eq!(
        clip_of(run.world(), seated),
        Some(Facing::South.idle_state())
    );
    run.tap(Escape);
    for slot in 1..5 {
        fill_nest(&mut run, slot);
        let entity = run.game().seated[slot].unwrap();
        assert_eq!(sprite(&run, entity).texture_handle, shell);
    }
    assert!(round_clear_unlocked(&run));
    assert_eq!(sprite(&run, seated).texture_handle, chef);
    step_until_beat_clears(&mut run);
    assert_eq!(run.game().round, 2);
    assert!(run.game().seated.iter().all(Option::is_none));
    assert_eq!(texture(&run, 0), shell);
}

#[test]
fn changing_hats_while_hidden_does_not_restore_a_lost_life_or_end_the_wait() {
    let mut run = harness(GameMode::SinglePlayer, ChaosMode::Normal);
    run.context(|game, ctx| game.kill_chicken(ctx, 0, DeathCause::Timeout));
    run.step(FRAME, &[]);
    let actor = chicken(&run, 0);
    let bare = texture(&run, 0);
    let wait = run.game().chickens[0].respawn_timer;
    change(&mut run, 0, false, ArrowRight, true);
    let chef = texture(&run, 0);
    assert_ne!(chef, bare);
    assert_eq!(run.game().chickens[0].respawn_timer, wait);
    assert!(!sprite(&run, actor).visible);
    assert!(!sprite(&run, *run.game().life_icons.last().unwrap()).visible);
    run.tap(Escape);
    for _ in 0..(RESPAWN_DELAY / FRAME).ceil() as usize {
        run.step(FRAME, &[]);
    }
    assert!(sprite(&run, actor).visible);
    assert_eq!(texture(&run, 0), chef);
    assert_eq!(run.game().chickens[0].lives, STARTING_LIVES - 1);
}

fn seat_fonts(run: &Run, seat: &str) -> Vec<u32> {
    run.ui_commands()
        .iter()
        .filter_map(|command| match command {
            DrawCommand::Text { data, .. } if data.text == seat => Some(data.font_id),
            _ => None,
        })
        .collect()
}

#[test]
fn the_pirate_score_uses_its_own_face_while_seat_numbers_keep_the_body_face() {
    let mut run = harness(GameMode::TwoPlayerCoop, ChaosMode::Normal);
    run.step(FRAME, &[]);
    let body = run.font_of("SCORE 0").unwrap();
    run.context(|_, ctx| ctx.strings.set_locale("pirate"));
    run.tap(F12);
    let pirate = run.font_of("PLUNDER 0").unwrap();
    assert_ne!(body, pirate);
    assert_eq!(run.font_of("ESC to drop anchor"), Some(pirate));
    for seat in ["P1", "P2"] {
        // Timer labels use the locale. The small plates have to fit either way.
        let fonts = seat_fonts(&run, seat);
        assert!(
            fonts.contains(&pirate) && fonts.contains(&body),
            "{seat} {fonts:?}"
        );
    }
}

#[test]
fn an_idle_remote_taking_over_seat_two_cancels_the_draft_and_removes_that_seat() {
    let mut run = harness(GameMode::TwoPlayerCoop, ChaosMode::Normal);
    for key in [Escape, ArrowDown, Enter, ArrowRight] {
        run.tap(key);
    }
    let shows = |run: &Run, word: &str| {
        run.ui_commands().iter().any(
            |command| matches!(command, DrawCommand::Text { data, .. } if data.text.contains(word)),
        )
    };
    assert!(shows(&run, "Barred") && shows(&run, "Seat"));
    run.step(
        FRAME,
        &[InputEvent::RemotePlayerUpdated {
            player: PlayerId::P2,
            action_mask: 0,
            move_x: 0.,
            move_y: 0.,
        }],
    );
    assert!(run.game().pause.is_active());
    assert!(!run.game().wardrobe.as_ref().unwrap().is_open());
    run.tap(Enter);
    assert!(run.game().wardrobe.as_ref().unwrap().is_open());
    assert!(shows(&run, "Speckled"));
    assert!(!shows(&run, "Seat"));
    run.tap(ArrowRight);
    assert!(shows(&run, "Barred"));
    assert!(!shows(&run, "Seat"));
}

#[test]
fn a_missing_barred_bird_still_allows_two_numbered_guests() {
    use std::fs;
    let base = crate::test_support::asset_base();
    let temporary = std::env::temp_dir().join(format!("coop_speckles_{}", std::process::id()));
    fs::create_dir(&temporary).unwrap();
    for folder in ["sprites", "fonts", "locales"] {
        let destination = temporary.join(folder);
        fs::create_dir(&destination).unwrap();
        for file in fs::read_dir(base.join(folder)).unwrap() {
            let file = file.unwrap();
            if file.path().is_file() && file.path() != base.join(CHICKEN_TALL.path) {
                fs::copy(file.path(), destination.join(file.file_name())).unwrap();
            }
        }
    }
    let config = crate::game_config(temporary.to_str().unwrap());
    let mut run = GameHarness::new(FroggerGame::default(), config);
    run.step(FRAME, &[]);
    fs::remove_dir_all(temporary).unwrap();
    start_match(&mut run, GameMode::TwoPlayerCoop, ChaosMode::Normal);
    run.step(FRAME, &[]);
    assert_eq!(texture(&run, 0), texture(&run, 1));
    assert!(run
        .game()
        .sheets
        .chickens
        .iter()
        .all(|sheet| sheet.path == CHICKEN_ROUND.path));
    for &icon in &run.game().life_icons {
        assert_eq!(clip_of(run.world(), icon).as_deref(), Some("round"));
    }
    for seat in ["P1", "P2"] {
        assert_eq!(seat_fonts(&run, seat).len(), 2, "timer and bird for {seat}");
    }
}
