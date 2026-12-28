//! Drive the pause menu while the flock is mid-hop, nesting and waiting
//! for its next life. Both the timer and the lane positions must stand still.
use super::*;
use crate::test_support::{chicken, clip_of};
use engine_core::{
    players::{Outfit, Roster, Seat},
    test_support::{zap_and_boo, DrawCommand, SavedPlayers},
};
use KeyCode::*;
type Run = GameHarness<FroggerGame>;

fn sprite(run: &Run, entity: EntityId) -> &Sprite {
    run.world().get::<Sprite>(entity).unwrap()
}

/// What is drawn for `entity`: its own sheet and all that is worn over it.
fn look_of(run: &Run, entity: EntityId) -> (u32, WornSprites) {
    let worn = run.world().get::<WornSprites>(entity).expect("a bird always wears something");
    (sprite(run, entity).texture_handle, worn.clone())
}

fn look(run: &Run, index: usize) -> (u32, WornSprites) {
    look_of(run, chicken(run, index))
}

/// The sheets drawn for a look, without the folder and the ending they share.
fn sheets(run: &mut Run, look: &(u32, WornSprites)) -> Vec<String> {
    let handles: Vec<u32> = std::iter::once(look.0).chain(look.1.into_iter().map(|piece| piece.texture_handle)).collect();
    let mut names = Vec::new();
    run.context(|_, ctx| {
        for handle in &handles {
            let path = ctx.assets.texture_path(*handle).expect("a loaded sheet");
            names.push(path.trim_start_matches("sprites/ai_chicken_").trim_end_matches("_3d.png").to_owned());
        }
    });
    names
}

/// From a match, pause and pick from a player's Profile screen.
fn change(run: &mut Run, index: usize, picks: &[[&str; 2]]) {
    for key in [Escape, ArrowDown, Enter] {
        run.tap(key);
    }
    assert!(run.game().wardrobe.as_ref().unwrap().is_open());
    let seat = (run.game().mode == GameMode::TwoPlayerCoop).then_some([Seat::One, Seat::Two][index]);
    run.dress_on_player_screen(seat, picks);
    assert!(run.game().pause.is_active());
    assert!(!run.game().wardrobe.as_ref().unwrap().is_open());
}

fn with_players(run: &mut Run, roster: Roster) {
    run.context(|game, ctx| game.wardrobe = Some(crate::wardrobe::load_for_roster(ctx, &game.sheets.chickens[0].sheet, roster)));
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
    let bare = look(&run, 1);
    let first = look(&run, 0);
    assert_ne!(first, bare);
    change(&mut run, 1, &[["Look", "Speckled"], ["Hat", "Bowler"]]);
    assert_eq!(state(&run), before);
    let cap = look(&run, 1);
    assert_ne!(cap, bare);
    assert_eq!(look(&run, 0), first);
    assert_eq!(sprite(&run, actor).offset, CHICKEN_ROUND.sprite_offset());
    assert_eq!(sheets(&mut run, &cap), ["speckle_bare", "speckle_gear_studs", "speckle_gear_bowler"]);
    for (index, &icon) in run.game().life_icons.iter().enumerate() {
        assert_eq!(look_of(&run, icon), if index < STARTING_LIVES as usize { first.clone() } else { cap.clone() });
        assert_eq!(sprite(&run, icon).offset, Vec2::ZERO, "it stays in its row");
    }
    run.tap(Escape);
    change(&mut run, 1, &[["Hat", "Usual"]]);
    assert_ne!(look(&run, 1), cap);
    assert_eq!(run.game().sheets.chickens[1].sheet.path, CHICKEN_ROUND.path);
    assert_eq!(look(&run, 1), first);
}

#[test]
fn the_first_crossing_after_reload_matches_both_birds_and_their_lives() {
    use engine_core::players::GearSlot;
    let mut run = title_harness();
    let mut roster = Roster::default();
    let mut draft = roster.players().clone();
    let kit = draft
        .create("Kit", Outfit::new("barred", Some("shell")))
        .unwrap();
    let sky = draft
        .create(
            "Sky",
            Outfit::new("speckle", None)
                .with(GearSlot::Head, Some("mohawk"))
                .with(GearSlot::Neck, Some("tie"))
                .with(GearSlot::Body, Some("suit")),
        )
        .unwrap();
    draft.select(Seat::One, Some(kit)).unwrap();
    draft.select(Seat::Two, Some(sky)).unwrap();
    roster.apply(&draft).unwrap();
    run.context(|game, ctx| {
        game.wardrobe = Some(crate::wardrobe::load_for_roster(
            ctx,
            &game.sheets.chickens[0].sheet,
            roster,
        ));
    });
    for key in [ArrowDown, Enter, Enter] {
        run.tap(key);
    }
    let looks = [0, 1].map(|index| look(&run, index));
    // Kit was saved when a bird had one piece of gear and no slots.
    assert_eq!(sheets(&mut run, &looks[0]), ["barred_bare", "barred_gear_studs", "barred_gear_shell"]);
    assert_eq!(sheets(&mut run, &looks[1]), ["speckle_bare", "speckle_gear_suit", "speckle_gear_tie", "speckle_gear_mohawk"]);
    assert_eq!(run.game().life_icons.len(), 2 * STARTING_LIVES as usize);
    for (index, &icon) in run.game().life_icons.iter().enumerate() {
        assert_eq!(look_of(&run, icon), looks[index / STARTING_LIVES as usize]);
    }
}

#[test]
fn each_nest_keeps_the_arriving_hat_until_round_clear() {
    let mut run = harness(GameMode::SinglePlayer, ChaosMode::Normal);
    let bare = look(&run, 0);
    change(&mut run, 0, &[["Hat", "Chef hat"]]);
    let chef = look(&run, 0);
    assert_ne!(chef, bare);
    run.tap(Escape);
    fill_nest(&mut run, 0);
    let seated = run.game().seated[0].unwrap();
    assert_eq!(look_of(&run, seated), chef);
    let score = run.game().score;
    change(&mut run, 0, &[["Hat", "Eggshell"]]);
    let shell = look(&run, 0);
    assert!(![&chef, &bare].contains(&&shell));
    assert_eq!(run.game().homes, [true, false, false, false, false]);
    assert_eq!(run.game().score, score);
    assert_eq!(run.game().seated[0], Some(seated));
    assert_eq!(look_of(&run, seated), chef);
    assert_eq!(clip_of(run.world(), seated).as_deref(), Some(HEADBANG_CLIP));
    run.tap(Escape);
    for slot in 1..5 {
        fill_nest(&mut run, slot);
        let entity = run.game().seated[slot].unwrap();
        assert_eq!(look_of(&run, entity), shell);
    }
    assert!(round_clear_unlocked(&run));
    assert_eq!(look_of(&run, seated), chef);
    step_until_beat_clears(&mut run);
    assert_eq!(run.game().round, 2);
    assert!(run.game().seated.iter().all(Option::is_none));
    assert_eq!(look(&run, 0), shell);
}

#[test]
fn changing_hats_while_hidden_does_not_restore_a_lost_life_or_end_the_wait() {
    let mut run = harness(GameMode::SinglePlayer, ChaosMode::Normal);
    run.context(|game, ctx| game.kill_chicken(ctx, 0, DeathCause::Timeout));
    run.step(FRAME, &[]);
    let actor = chicken(&run, 0);
    let bare = look(&run, 0);
    let wait = run.game().chickens[0].respawn_timer;
    change(&mut run, 0, &[["Hat", "Chef hat"]]);
    let chef = look(&run, 0);
    assert_ne!(chef, bare);
    assert_eq!(run.game().chickens[0].respawn_timer, wait);
    assert!(!sprite(&run, actor).visible);
    assert!(!sprite(&run, *run.game().life_icons.last().unwrap()).visible);
    run.tap(Escape);
    for _ in 0..(RESPAWN_DELAY / FRAME).ceil() as usize {
        run.step(FRAME, &[]);
    }
    assert!(sprite(&run, actor).visible);
    assert_eq!(look(&run, 0), chef);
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
    for key in [Escape, ArrowDown, Enter] {
        run.tap(key);
    }
    for name in ["Player 2 (P2)", "Look", "Speckled"] {
        run.choose_on_player_screen(name);
    }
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
    // Only one player is asked about now, whose bird the other's draft did not touch.
    run.dress_on_player_screen(None, &[["Look", "Barred"]]);
    assert_eq!(run.game().sheets.chickens[0].sheet.path, CHICKEN_TALL.path);
}

/// The game on a copy of its assets that lacks `missing`.
fn run_without(missing: &str) -> Run {
    use std::fs;
    let base = crate::test_support::asset_base();
    let name = missing.rsplit('/').next().unwrap();
    let temporary = std::env::temp_dir().join(format!("coop_without_{name}_{}", std::process::id()));
    fs::create_dir(&temporary).unwrap();
    for folder in ["sprites", "fonts", "locales"] {
        let destination = temporary.join(folder);
        fs::create_dir(&destination).unwrap();
        for file in fs::read_dir(base.join(folder)).unwrap() {
            let file = file.unwrap();
            if file.path().is_file() && file.path() != base.join(missing) {
                fs::copy(file.path(), destination.join(file.file_name())).unwrap();
            }
        }
    }
    let config = crate::game_config(temporary.to_str().unwrap());
    let mut run = GameHarness::new(FroggerGame::default(), config);
    run.step(FRAME, &[]);
    fs::remove_dir_all(temporary).unwrap();
    run
}

#[test]
fn a_missing_crest_is_left_off_and_costs_the_barred_bird_nothing_else() {
    let mut run = run_without("sprites/ai_chicken_barred_gear_crest_3d.png");
    let plain = run.game().sheets.plain_chickens[1].clone();
    assert_eq!((plain.sheet.path.as_str(), plain.worn.into_iter().count()), (CHICKEN_TALL.path, 1));
    start_match(&mut run, GameMode::TwoPlayerCoop, ChaosMode::Normal);
    run.step(FRAME, &[]);
    let second = look(&run, 1);
    assert_eq!(sheets(&mut run, &second), ["barred_bare", "barred_gear_studs"]);
    let first = look(&run, 0);
    assert_eq!(sheets(&mut run, &first), ["speckle_bare", "speckle_gear_studs", "speckle_gear_crest"]);
}

#[test]
fn an_emptying_timer_still_hides_the_birds_behind_it() {
    let mut run = title_harness();
    start_match(&mut run, GameMode::SinglePlayer, ChaosMode::Normal);
    run.context(|game, _| game.chickens[0].timer *= 0.3);
    run.step(FRAME, &[]);
    let solid = run.ui_commands().iter().any(|command| {
        matches!(command, DrawCommand::Rect { bounds, color, .. } if bounds.height == TIMER_BAR_H && color.a == 1.0)
    });
    assert!(solid);
}

#[test]
fn a_missing_barred_bird_still_allows_two_numbered_guests() {
    let mut run = run_without(CHICKEN_TALL.path);
    start_match(&mut run, GameMode::TwoPlayerCoop, ChaosMode::Normal);
    run.step(FRAME, &[]);
    assert_eq!(look(&run, 0), look(&run, 1));
    assert!(run
        .game()
        .sheets
        .chickens
        .iter()
        .all(|bird| bird.sheet.path == CHICKEN_ROUND.path));
    for &icon in &run.game().life_icons {
        assert_eq!(look_of(&run, icon), look(&run, 0));
    }
    for seat in ["P1", "P2"] {
        assert_eq!(seat_fonts(&run, seat).len(), 2, "timer and bird for {seat}");
    }
}

#[test]
fn a_first_match_waits_for_the_creator_and_saved_players_just_load() {
    let saved = SavedPlayers::new("chicken-coop");
    let launch = || {
        let mut run = title_harness();
        with_players(&mut run, saved.roster());
        for key in [ArrowDown, Enter, Enter] {
            run.tap(key);
        }
        run
    };
    let mut run = launch();
    assert!(run.player_screen_is_open());
    assert!(matches!(run.game().state, GameState::ModeSelect { .. }));
    run.tap(Escape);
    assert!(matches!(run.game().state, GameState::ModeSelect { .. }), "leaving starts nothing");
    run.tap(Enter);
    assert!(run.press_through_the_creator() > 2);
    assert_eq!(run.game().state, GameState::Playing);
    assert_eq!(launch().game().state, GameState::Playing);
}

#[test]
fn players_go_by_their_codes_and_colors_on_every_screen() {
    let mut run = title_harness();
    with_players(&mut run, zap_and_boo([Outfit::new("barred", None), Outfit::new("speckle", None)]));
    run.step(FRAME, &[]);
    assert_eq!(run.texts_naming_a_seat(), [""; 0]);
    for key in [ArrowDown, Enter, Enter] {
        run.tap(key);
    }
    for label in ["ZAP", "BOO"] {
        assert!(run.draws_text(label), "{label}");
    }
    assert_eq!(run.context(|_, ctx| ctx.identities.color(PlayerId::P2).id()), "mint");
    assert_eq!(run.texts_naming_a_seat(), [""; 0]);
    assert_eq!(run.game().sheets.chickens[0].sheet.path, CHICKEN_TALL.path);
}

#[test]
fn everything_listed_can_be_worn() {
    let listing = FroggerGame::default().list_wardrobe();
    assert_eq!(listing.looks.len(), 2);
    let mut run = title_harness();
    run.context(|game, ctx| game.open_players(ctx, engine_core::players_menu::Entry::Title));
    run.step(FRAME, &[]);
    run.choose_on_player_screen("Continue");
    for look in &listing.looks {
        run.choose_on_player_screen("Look");
        run.choose_on_player_screen(look.choice.label);
        for (gear, _) in &look.gear {
            let slot = listing.rules.slots.iter().find(|slot| slot.gear.contains(&gear.id)).expect("a slot");
            run.choose_on_player_screen(slot.name.label);
            run.choose_on_player_screen(gear.label);
        }
    }
}

#[test]
fn the_wardrobe_the_site_reads_can_be_written() {
    let folder = std::env::temp_dir().join(format!("frogger-wardrobe-{}", std::process::id()));
    let written = FroggerGame::default().list_wardrobe().write(&folder.join("wardrobe.json"), &crate::test_support::asset_base(), &Strings::default());
    std::fs::remove_dir_all(&folder).ok();
    written.expect("every listed sheet and clip");
}
