//! Rotten Egg through the engine's real frame: the room, leaving, arriving, and the way in and out.

use engine_core::prelude::*;
use engine_core::test_support::{GameHarness, InputEvent};

use super::sim::*;
use crate::board::tile_center;
use crate::constants::*;
use crate::menu::{title_index, TitleItem};
use crate::test_support::{title_harness, FRAME};
use crate::types::*;

fn guests(seats: &[u8]) -> InputEvent {
    InputEvent::RemoteSeatsChanged { seat_mask: seats.iter().map(|seat| 1 << seat).sum() }
}

fn press(seat: u8, action_mask: u32) -> InputEvent {
    InputEvent::RemotePlayerUpdated { player: PlayerId(seat), action_mask, move_x: 0.0, move_y: 0.0 }
}

fn lobby(seats: &[u8]) -> GameHarness<FroggerGame> {
    let mut harness = title_harness();
    harness.game_mut().state = GameState::TitleScreen { selection: title_index(TitleItem::Rotten) };
    harness.tap(KeyCode::Enter);
    assert!(matches!(harness.game().state, GameState::ModeSelect { .. }));
    harness.step(FRAME, &[guests(seats)]);
    harness
}

/// A match whose first race is on.
fn in_a_race(seats: &[u8]) -> GameHarness<FroggerGame> {
    let mut harness = lobby(seats);
    harness.tap(KeyCode::Enter);
    assert_eq!(harness.game().state, GameState::Rotten);
    while rules(&mut harness).phase != Phase::Racing {
        harness.step(FRAME, &[]);
    }
    harness
}

fn rules(harness: &mut GameHarness<FroggerGame>) -> &mut Rotten {
    &mut harness.game_mut().rotten.playing.as_mut().expect("a match is on").rules
}

#[test]
fn every_seat_of_a_full_room_hops_its_own_chicken_and_no_other() {
    for seat in 0..8_u8 {
        let mut harness = in_a_race(&[1, 2, 3, 4, 5, 6, 7]);
        assert_eq!(rules(&mut harness).racers().len(), 8);
        let event = if seat == 0 { InputEvent::KeyPressed(KeyCode::KeyW) } else { press(seat, REMOTE_ACTION_MOVE_UP) };
        harness.step(FRAME, &[event]);
        harness.steps(8, FRAME);
        for other in 0..8 {
            let chicken = rules(&mut harness).chicken(other).unwrap().clone();
            let has_hopped = chicken.row != START_ROW || !chicken.is_racing();
            assert_eq!(has_hopped, other == seat as usize, "seat {seat} moved chicken {other}");
        }
    }
}

#[test]
fn the_lobby_waits_for_three_and_for_the_hosts_own_press() {
    let mut harness = lobby(&[3]);
    harness.tap(KeyCode::Enter);
    assert!(matches!(harness.game().state, GameState::ModeSelect { .. }), "two chickens are too few");
    assert!(harness.draws_text("It takes three chickens to start."));
    harness.step(FRAME, &[guests(&[3, 6])]);
    harness.tap_remote(PlayerId(3), REMOTE_ACTION_1);
    assert!(matches!(harness.game().state, GameState::ModeSelect { .. }), "a guest does not start it");
    harness.tap(KeyCode::Enter);
    assert_eq!(rules(&mut harness).racers(), [0, 3, 6]);
}

#[test]
fn a_leaver_goes_after_the_grace_and_comes_back_as_an_egg() {
    let mut harness = in_a_race(&[1, 2, 3]);
    harness.step(FRAME, &[InputEvent::RemotePlayerCleared(PlayerId(2)), guests(&[1, 3])]);
    harness.steps((PARTY_SEAT_GRACE_SECONDS / FRAME) as usize - 5, FRAME);
    assert_eq!(rules(&mut harness).racers().len(), 4, "a blink is not leaving");
    harness.steps(10, FRAME);
    assert_eq!(rules(&mut harness).racers(), [0, 1, 3]);
    assert_eq!(rules(&mut harness).open_baskets(), 2);
    harness.step(FRAME, &[guests(&[1, 2, 3])]);
    assert!(rules(&mut harness).egg(2).is_some());
}

#[test]
fn a_seat_that_empties_and_fills_in_a_pause_comes_back_as_an_egg() {
    let mut harness = in_a_race(&[1, 2, 3]);
    harness.tap(KeyCode::Escape);
    harness.step(FRAME, &[guests(&[1, 3])]);
    harness.steps((PARTY_SEAT_GRACE_SECONDS / FRAME) as usize + 5, FRAME);
    harness.step(FRAME, &[guests(&[1, 2, 3])]);
    assert_eq!(rules(&mut harness).racers().len(), 4, "nobody is judged in a pause");
    harness.tap(KeyCode::Escape);
    harness.steps(2, FRAME);
    assert_eq!(rules(&mut harness).racers(), [0, 1, 3]);
    assert!(rules(&mut harness).egg(2).is_some());
    assert_eq!(rules(&mut harness).open_baskets(), 2);
}

#[test]
fn a_held_stick_rolls_an_egg() {
    let mut harness = in_a_race(&[1, 2, 3]);
    harness.step(FRAME, &[guests(&[1, 2, 3, 4])]);
    let before = rules(&mut harness).egg(4).unwrap().x;
    harness.step(FRAME, &[press(4, REMOTE_ACTION_MOVE_RIGHT)]);
    harness.steps(10, FRAME);
    assert!(rules(&mut harness).egg(4).unwrap().x > before + 10.0);
}

#[test]
fn a_round_lays_its_own_row_of_baskets_and_wall() {
    let mut harness = in_a_race(&[1, 2, 3, 4, 5]);
    let floor = harness.game().board_maps.iter().find(|map| map.terrain == crate::board::Terrain::Floor).unwrap().entity;
    let open_cols = |harness: &GameHarness<FroggerGame>| -> Vec<u32> {
        let map = harness.world().get::<Tilemap>(floor).unwrap();
        (0..COLS).filter(|&col| map.tiles[col as usize] != 0).collect()
    };
    let expected = |rules: &Rotten| -> Vec<u32> { (0..rules.baskets.len()).map(|basket| rules.basket_col(basket)).collect() };
    let first = expected(rules(&mut harness));
    assert_eq!((first.len(), open_cols(&harness)), (5, first));

    harness.game_mut().rotten.playing.as_mut().unwrap().rules.players[2].as_mut().unwrap().role =
        Role::Egg(Egg { x: 0.0, row: 4, splat_for: 0.0 });
    rules(&mut harness).phase = Phase::RoundOver(0.0);
    harness.steps(2, FRAME);
    let second = expected(rules(&mut harness));
    assert_eq!((second.len(), open_cols(&harness)), (4, second));
}

#[test]
fn a_result_names_the_winner_and_the_most_rotten_and_the_host_plays_on() {
    let mut harness = in_a_race(&[1, 2, 3]);
    let party = rules(&mut harness);
    party.players[1].as_mut().unwrap().role = Role::Egg(Egg { x: 0.0, row: 4, splat_for: 0.0 });
    party.players[1].as_mut().unwrap().hits = 3;
    party.winners = Some(vec![2]);
    harness.steps(70, FRAME);
    assert!(harness.draws_text("P3 WINS"));
    assert!(harness.draws_text("Most Rotten: P2 (hits: 3)"));
    harness.tap_remote(PlayerId(1), REMOTE_ACTION_1);
    assert!(rules(&mut harness).winners.is_some(), "a guest does not restart it");
    harness.tap(KeyCode::Enter);
    assert_eq!(rules(&mut harness).racers(), [0, 1, 2, 3], "everyone is a chicken again");
}

#[test]
fn leaving_leaves_nothing_behind_and_saves_nothing() {
    let mut harness = lobby(&[1, 2]);
    let before = harness.world().entities().len();
    harness.tap(KeyCode::Enter);
    assert!(harness.world().entities().len() > before);
    rules(&mut harness).winners = Some(vec![]);
    harness.steps(70, FRAME);
    assert_eq!(harness.context(|_, ctx| ctx.achievements.unlocked_count()), 0);
    harness.tap(KeyCode::Escape);
    assert_eq!(harness.game().state, GameState::TitleScreen { selection: 0 });
    assert_eq!(harness.world().entities().len(), before);
}

#[test]
fn an_arriving_phone_is_told_what_it_is_or_how_it_ended() {
    let mut harness = in_a_race(&[1, 2]);
    let role = |harness: &GameHarness<FroggerGame>, seat: u8| {
        let playing = harness.game().rotten.playing.as_ref().expect("a match is on");
        format!("{:?}", super::arrival_cue(&SeatIdentities::default(), PlayerId(seat), playing, false))
    };
    assert!(role(&harness, 1).contains("Chicken"));
    assert!(role(&harness, 5).contains("Rotten Egg"));
    rules(&mut harness).winners = Some(vec![1]);
    harness.step(FRAME, &[]);
    assert!(role(&harness, 1).contains("You win!"));
    assert!(role(&harness, 5).contains("P2 wins"));
}

fn identity(code: &str, color: &str, look: &str) -> engine_core::players::PlayerIdentity {
    engine_core::players::PlayerIdentity::from_text(code, color, look)
}

/// The bird in `seat` as it is drawn: its sheet, all it wears, and the color of its pad.
fn dressed(harness: &GameHarness<FroggerGame>, seat: usize) -> (u32, WornSprites, Vec4) {
    let cast = &harness.game().rotten.playing.as_ref().expect("a match is on").cast;
    let world = harness.world();
    let (bird, pad) = (cast.chickens[seat].expect("racing"), cast.pads[seat].expect("racing"));
    (
        world.get::<Sprite>(bird).expect("drawn").texture_handle,
        world.get::<WornSprites>(bird).expect("dressed").clone(),
        world.get::<Sprite>(pad).expect("drawn").color,
    )
}

#[test]
fn guests_race_as_their_own_birds_on_their_own_colors_and_the_rest_as_the_two_plain_ones() {
    let mut harness = lobby(&[1, 2, 3]);
    harness.context(|_, ctx| {
        let look = r#"{"base":"barred","head":"bowler","body":"suit"}"#;
        assert!(ctx.identities.set_guest(PlayerId(2), identity("em", "lemon", look)));
    });
    harness.step(FRAME, &[]);
    assert!(harness.draws_text("EM") && harness.draws_text("P2"), "the lobby says who is here");
    harness.tap(KeyCode::Enter);
    let plain = harness.game().sheets.plain_chickens.each_ref().map(|bird| (bird.sheet.texture.id, bird.worn.clone()));
    let birds: Vec<_> = (0..4).map(|seat| dressed(&harness, seat)).collect();
    for seat in [1, 3] {
        assert_eq!((birds[seat].0, &birds[seat].1), (plain[1].0, &plain[1].1), "seat {seat}");
    }
    assert_eq!(birds[2].0, plain[1].0, "the barred bird, in a seat that has the speckled one by default");
    assert_ne!(birds[2].1, plain[1].1, "in a suit and a bowler");
    let lemon = PlayerColor::Lemon.color();
    assert_eq!(birds[2].2, Vec4::new(lemon.r, lemon.g, lemon.b, 1.0));
    assert!((0..4).all(|one| (0..one).all(|other| birds[one].2 != birds[other].2)), "no two pads of one color");
    assert!(harness.draws_text("EM"));

    // Changed on the phone while the match runs.
    harness.context(|_, ctx| {
        ctx.identities.set_guest(PlayerId(2), identity("em", "lemon", ""));
    });
    harness.step(FRAME, &[]);
    assert_eq!(dressed(&harness, 2).0, plain[0].0);
}

#[test]
fn whoever_takes_the_winners_seat_does_not_take_the_winners_bird() {
    let mut harness = in_a_race(&[1, 2]);
    let seat = |harness: &mut GameHarness<FroggerGame>, who| {
        harness.context(|_, ctx| ctx.identities.set_guest(PlayerId(2), who));
        harness.step(FRAME, &[]);
    };
    seat(&mut harness, identity("em", "lemon", r#"{"base":"speckle","head":"chef"}"#));
    rules(&mut harness).winners = Some(vec![2]);
    harness.step(FRAME, &[]);
    let winner = dressed(&harness, 2);
    seat(&mut harness, identity("jo", "sky", r#"{"base":"barred"}"#));
    harness.steps(2, FRAME);
    assert_eq!(dressed(&harness, 2), winner);
    assert!(harness.draws_text("EM") && !harness.draws_text("JO"));
}

/// Someone changes on a phone while the host has the match paused.
#[test]
fn a_change_shows_on_a_paused_board_too() {
    let mut harness = in_a_race(&[1, 2]);
    harness.tap(KeyCode::Escape);
    let before = dressed(&harness, 2).2;
    harness.context(|_, ctx| ctx.identities.set_guest(PlayerId(2), identity("em", "lemon", "")));
    harness.step(FRAME, &[]);
    assert_ne!(dressed(&harness, 2).2, before);
}

/// The match stands still while the host changes, but the room does not.
#[test]
fn whoever_leaves_while_the_host_changes_outfit_comes_back_as_an_egg() {
    let mut harness = in_a_race(&[1, 2, 3]);
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::ArrowDown);
    harness.tap(KeyCode::Enter);
    let is_open = |harness: &GameHarness<FroggerGame>| harness.game().wardrobe.as_ref().expect("the outfits load").is_open();
    assert!(is_open(&harness));
    harness.step(FRAME, &[guests(&[1, 2])]);
    harness.steps(((PARTY_SEAT_GRACE_SECONDS + 0.5) / FRAME) as usize, FRAME);
    harness.step(FRAME, &[guests(&[1, 2, 3])]);
    while is_open(&harness) {
        harness.tap(KeyCode::Escape);
    }
    harness.tap(KeyCode::Escape);
    harness.steps(3, FRAME);
    assert!(rules(&mut harness).chicken(3).is_none());
    assert!(rules(&mut harness).chicken(2).is_some(), "who stayed races on");
}

/// A party's players wear what they chose, so its pause menu has a row for them too.
#[test]
fn a_pause_offers_the_profile() {
    let mut harness = in_a_race(&[1, 2]);
    harness.tap(KeyCode::Escape);
    harness.tap(KeyCode::ArrowDown);
    harness.tap(KeyCode::Enter);
    assert!(harness.game().wardrobe.as_ref().expect("the outfits load").is_open());
}

#[cfg(feature = "editor")]
type InEditor = GameHarness<editor_integration::EditorGame<FroggerGame>>;

/// The game in the real editor, not yet playing. Each test names its own preferences file.
#[cfg(feature = "editor")]
fn in_the_editor(test: &str) -> InEditor {
    let config = crate::game_config(&format!("{}/assets", env!("CARGO_MANIFEST_DIR")));
    let prefs = std::env::temp_dir().join(format!("insiculous_frogger_editor_{test}_test.json"));
    let editor = editor_integration::EditorGame::new(FroggerGame::default()).with_prefs_path(prefs);
    let mut harness = GameHarness::new(editor, config);
    harness.step(FRAME, &[]);
    harness
}

/// Press Play and start a match of four: two at the keyboard, two on phones.
#[cfg(feature = "editor")]
fn play_a_match_of_four(harness: &mut InEditor) {
    harness.tap(KeyCode::F5);
    harness.steps(2, FRAME);
    for _ in 0..title_index(TitleItem::Rotten) {
        harness.tap(KeyCode::ArrowDown);
    }
    harness.tap(KeyCode::Enter);
    harness.step(FRAME, &[guests(&[2, 3])]);
    harness.tap(KeyCode::ArrowLeft);
    assert_eq!(harness.game().inner().rotten.seats.count(), 4, "the partner joined");
    harness.tap(KeyCode::Enter);
    assert_eq!(harness.game().inner().state, GameState::Rotten);
}

#[cfg(feature = "editor")]
#[test]
fn stop_in_the_editor_puts_the_match_away_and_the_next_play_starts_afresh() {
    let mut harness = in_the_editor("stop_match");
    for cycle in 1..=2 {
        play_a_match_of_four(&mut harness);

        let modifiers = [KeyCode::ControlLeft, KeyCode::ShiftLeft];
        harness.step(FRAME, &modifiers.map(InputEvent::KeyPressed));
        harness.tap(KeyCode::KeyP);
        harness.step(FRAME, &modifiers.map(InputEvent::KeyReleased));
        harness.step(FRAME, &[]);
        assert_eq!(harness.game().inner().state, GameState::TitleScreen { selection: 0 }, "cycle {cycle}");
        assert!(harness.game().inner().rotten.playing.is_none(), "cycle {cycle}: the match is gone");
    }
}

#[cfg(feature = "editor")]
#[test]
fn a_badge_stays_with_its_chicken_when_the_editors_camera_pans_and_zooms() {
    use engine_core::test_support::DrawCommand;

    let labels = |harness: &InEditor| -> Vec<Vec2> {
        harness.ui_commands().iter().filter_map(|command| match command {
            DrawCommand::Text { data, .. } if data.text == "P2" => data.glyph_bounds().map(|bounds| bounds.center()),
            _ => None,
        }).collect()
    };
    // The badge over the chicken is drawn first, and the row under the board after it.
    let badge = |harness: &InEditor| *labels(harness).first().expect("P2 has a badge");
    let mut harness = in_the_editor("badge");
    harness.set_window_size(Vec2::new(1600.0, 1000.0));
    play_a_match_of_four(&mut harness);

    // Everyone stands still before the off, so only the editor's camera moves a badge here.
    let pointer = Vec2::new(800.0, 450.0);
    let drag = Vec2::new(60.0, -35.0);
    let before = badge(&harness);
    harness.step(FRAME, &[InputEvent::MouseMoved(pointer.x, pointer.y), InputEvent::MouseButtonPressed(MouseButton::Middle)]);
    let dragged = pointer + drag;
    harness.step(FRAME, &[InputEvent::MouseMoved(dragged.x, dragged.y)]);
    harness.step(FRAME, &[InputEvent::MouseButtonReleased(MouseButton::Middle)]);
    let panned = badge(&harness);
    assert!(panned.distance(before + drag) < 2.0, "the badge went from {before} to {panned}, not by {drag}");

    harness.step(FRAME, &[InputEvent::MouseWheelScrolled(1.0)]);
    // The zoom eases in, and is done long before the off.
    harness.steps(60, FRAME);
    let zoomed = badge(&harness);
    let expected = dragged + (panned - dragged) * 1.1;
    assert!(zoomed.distance(expected) < 2.0, "the badge went from {panned} to {zoomed}, not to {expected}");
}

#[test]
fn birds_in_their_baskets_bang_their_heads_together_and_face_the_road_again_next_round() {
    use crate::gameplay::poses::headbang_pose;
    use crate::gameplay::rules::LANES;
    let mut harness = in_a_race(&[1, 2, 3]);
    let raft = LANES.iter().position(|lane| lane.row == 1).expect("a lane under the baskets");
    let mut seated = Vec::new();
    // Two guests hop in off a raft, some frames apart.
    for (seat, basket) in [(1_u8, 0), (2, 1)] {
        let rules = rules(&mut harness);
        let x = tile_center(rules.basket_col(basket), 0).x;
        rules.lanes[raft][0] = x;
        let Role::Chicken(chicken) = &mut rules.players[seat as usize].as_mut().expect("a player").role else {
            panic!("seat {seat} still races");
        };
        (chicken.row, chicken.x) = (1, x);
        harness.step(FRAME, &[press(seat, REMOTE_ACTION_MOVE_UP)]);
        let playing = harness.game().rotten.playing.as_ref().expect("a match");
        assert_eq!(playing.rules.chicken(seat as usize).expect("home").basket, Some(basket));
        let bird = playing.cast.chickens[seat as usize].expect("its bird");
        assert_eq!(shown(&harness, bird).0, HEADBANG_CLIP, "never the hop that brought it in");
        seated.push(bird);
        harness.steps(7, FRAME);
    }
    for _ in 0..30 {
        harness.step(FRAME, &[]);
        let expected = headbang_pose(harness.game().music.since_beat);
        for &bird in &seated {
            assert_eq!(shown(&harness, bird), (expected.clip.to_string(), expected.frame));
        }
    }
    rules(&mut harness).phase = Phase::RoundOver(0.0);
    harness.steps(2, FRAME);
    for bird in seated {
        assert_eq!(shown(&harness, bird).0, Facing::START.idle_state());
    }
}

/// The clip a bird shows, and the frame of it.
fn shown(harness: &GameHarness<FroggerGame>, bird: EntityId) -> (String, usize) {
    let animation = harness.world().get::<SpriteAnimation>(bird).expect("its animation");
    (animation.current_clip.clone().expect("a clip"), animation.current_frame)
}
