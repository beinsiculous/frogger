use super::*;
use std::collections::BTreeSet;

const FRAME: f32 = 1.0 / 60.0;

type Inputs = [SeatInput; MAX_PARTY_SEATS];

fn here(count: usize) -> Inputs {
    std::array::from_fn(|seat| SeatInput { present: seat < count, local: seat == 0, ..SeatInput::default() })
}

fn with_hops(count: usize, hops: &[(usize, Hop)]) -> Inputs {
    let mut inputs = here(count);
    for &(seat, hop) in hops {
        inputs[seat].hop = Some(hop);
    }
    inputs
}

/// A race under way between `count` chickens.
fn racing(count: usize) -> Rotten {
    let mut rotten = Rotten::new(&(0..count).collect::<Vec<_>>(), ChaosMode::Normal, 0);
    rotten.phase = Phase::Racing;
    rotten
}

/// Stand a chicken on the middle of the raft of `row` nearest `x`, the raft moved to be there.
fn on_a_raft(rotten: &mut Rotten, seat: usize, row: u32, x: f32) {
    let lane = LANES.iter().position(|lane| lane.row == row).expect("a lane");
    rotten.lanes[lane][0] = x;
    let chicken = rotten.chicken_mut(seat).expect("a chicken");
    chicken.row = row;
    chicken.x = x;
}

/// One hop short of `basket`, `off` pixels from its middle.
fn below_basket(rotten: &mut Rotten, seat: usize, basket: usize, off: f32) {
    let center = tile_center(rotten.basket_col(basket), 0).x;
    on_a_raft(rotten, seat, FIRST_WATER_ROW, center);
    rotten.chicken_mut(seat).expect("a chicken").x = center + off;
}

fn turn_rotten(rotten: &mut Rotten, seat: usize, row: u32, x: f32) {
    let player = rotten.players[seat].as_mut().expect("somebody");
    player.role = Role::Egg(Egg { x, row, splat_for: 0.0 });
}

fn seated(events: &[RottenEvent]) -> Vec<usize> {
    events.iter().filter_map(|event| if let RottenEvent::Seated { seat, .. } = event { Some(*seat) } else { None }).collect()
}

/// Everyone not in `keep` misses out: the rest are put in the baskets.
fn seat_all_but(rotten: &mut Rotten, loser: usize) {
    let seats: Vec<usize> = rotten.racers().into_iter().filter(|&seat| seat != loser).collect();
    for (basket, seat) in seats.into_iter().enumerate() {
        rotten.baskets[basket] = Basket::Taken;
        rotten.chicken_mut(seat).expect("a chicken").basket = Some(basket);
    }
}

#[test]
fn eight_chickens_play_seven_rounds_with_one_basket_fewer_each_time() {
    let mut rotten = racing(8);
    for round in 1..=7_usize {
        assert_eq!((rotten.round as usize, rotten.baskets.len()), (round, 8 - round));
        assert_eq!(rotten.racers().len(), 9 - round);
        seat_all_but(&mut rotten, round - 1);
        let events = rotten.step(FRAME, &here(8));
        assert!(events.contains(&RottenEvent::TurnedRotten { seat: round - 1 }));
        if round < 7 {
            assert_eq!(rotten.winners, None);
            while rotten.phase != Phase::Racing {
                rotten.step(FRAME, &here(8));
            }
        }
    }
    assert_eq!(rotten.winners, Some(vec![7]));
}

#[test]
fn every_size_lays_its_baskets_and_chickens_on_the_board_apart_and_turns_the_starts() {
    for count in 2..=MAX_PARTY_SEATS {
        let mut starts_of_seat_0 = BTreeSet::new();
        for match_number in 0..count as u32 {
            let rotten = Rotten::new(&(0..count).collect::<Vec<_>>(), ChaosMode::Normal, match_number);
            let baskets: BTreeSet<u32> = (0..rotten.baskets.len()).map(|basket| rotten.basket_col(basket)).collect();
            assert_eq!(baskets.len(), count - 1);
            let starts: BTreeSet<u32> = (0..count).map(|seat| nearest_col(rotten.chicken(seat).unwrap().x)).collect();
            assert_eq!(starts.len(), count);
            assert!(baskets.iter().chain(&starts).all(|&col| col < COLS));
            assert_eq!(baskets.first().unwrap() + baskets.last().unwrap(), COLS - 1, "centered");
            starts_of_seat_0.insert(nearest_col(rotten.chicken(0).unwrap().x));
        }
        assert_eq!(starts_of_seat_0.len(), count, "a seat starts everywhere in turn");
    }
}

#[test]
fn hopping_into_an_open_basket_seats_and_into_anything_else_does_not_happen() {
    let mut rotten = racing(4);
    below_basket(&mut rotten, 1, 0, 0.0);
    let events = rotten.step(FRAME, &with_hops(4, &[(1, Hop::Up)]));
    assert_eq!(seated(&events), [1]);
    assert_eq!(rotten.baskets[0], Basket::Taken);

    below_basket(&mut rotten, 2, 0, 0.0);
    rotten.step(FRAME, &with_hops(4, &[(2, Hop::Up)]));
    let chicken = rotten.chicken(2).unwrap();
    assert!(chicken.is_racing() && chicken.row == FIRST_WATER_ROW, "a taken basket leaves it on its raft");

    below_basket(&mut rotten, 2, 1, TILE);
    rotten.step(FRAME, &with_hops(4, &[(2, Hop::Up)]));
    let chicken = rotten.chicken(2).unwrap();
    assert!(chicken.is_racing() && chicken.row == FIRST_WATER_ROW, "and so does the wall");
}

#[test]
fn a_same_frame_tie_goes_to_the_nearest_whichever_seat_that_is() {
    for (nearer, farther) in [(1, 2), (2, 1)] {
        let mut rotten = racing(4);
        below_basket(&mut rotten, nearer, 1, 2.0);
        below_basket(&mut rotten, farther, 1, -9.0);
        let events = rotten.step(FRAME, &with_hops(4, &[(1, Hop::Up), (2, Hop::Up)]));
        assert_eq!(seated(&events), [nearer]);
        assert!(rotten.chicken(farther).unwrap().is_racing(), "the loser is unhurt");
    }
}

#[test]
fn a_dead_level_tie_favors_no_seat_over_many_matches() {
    let mut wins = [0_u32; MAX_PARTY_SEATS];
    let seats = [1, 2, 3, 4, 5, 6, 7];
    for match_number in 0..700 {
        let mut rotten = racing(8);
        rotten.match_number = match_number;
        for seat in seats {
            below_basket(&mut rotten, seat, 3, 0.0);
        }
        let events = rotten.step(FRAME, &with_hops(8, &seats.map(|seat| (seat, Hop::Up))));
        assert_eq!(seated(&events).len(), 1);
        wins[seated(&events)[0]] += 1;
    }
    assert!(seats.iter().all(|&seat| (60..=140).contains(&wins[seat])), "{wins:?}");
}

#[test]
fn a_death_costs_a_second_and_the_walk_but_never_the_match() {
    let mut rotten = racing(3);
    for _ in 0..5 {
        let open_soup = 0.0;
        rotten.lanes[7] = vec![open_soup + LANE_PERIOD / 4.0, open_soup - LANE_PERIOD / 4.0];
        let chicken = rotten.chicken_mut(1).unwrap();
        chicken.row = 3;
        chicken.x = open_soup;
        let events = rotten.step(FRAME, &here(3));
        assert!(events.iter().any(|event| matches!(event, RottenEvent::Died { seat: 1, in_soup: true, .. })));
        for _ in 0..(RESPAWN_DELAY / FRAME) as usize + 2 {
            rotten.step(FRAME, &here(3));
        }
        let chicken = rotten.chicken(1).unwrap();
        assert!(chicken.is_racing() && chicken.row == START_ROW);
    }
    assert_eq!(rotten.winners, None);
}

#[test]
fn an_egg_knocks_a_chicken_back_one_row_then_splats_for_its_cooldown() {
    let mut rotten = racing(4);
    turn_rotten(&mut rotten, 3, 4, 0.0);
    on_a_raft(&mut rotten, 1, 4, 10.0);
    on_a_raft(&mut rotten, 2, 5, 10.0);
    let events = rotten.step(FRAME, &here(4));
    assert!(events.iter().any(|event| matches!(event, RottenEvent::Hit { seat: 1, egg: 3, .. })));
    let chicken = rotten.chicken(1).unwrap();
    assert_eq!(chicken.row, 5);
    assert!(chicken.is_racing(), "the knock itself never kills");
    assert_eq!(rotten.players[3].as_ref().unwrap().hits, 1);

    // Splatted: it neither rolls nor changes lane nor hits.
    let mut push = with_hops(4, &[(3, Hop::Up)]);
    push[3].roll = 1.0;
    let mut splatted = 0.0;
    while rotten.players[3].as_ref().unwrap().hits == 1 {
        assert_eq!((rotten.egg(3).unwrap().row, rotten.egg(3).unwrap().x), (4, 0.0));
        on_a_raft(&mut rotten, 2, 4, 0.0);
        rotten.step(FRAME, &push);
        splatted += FRAME;
    }
    assert!((splatted - EGG_SPLAT_SECONDS).abs() < 3.0 * FRAME, "whole again after {splatted} s");
}

#[test]
fn a_knock_into_open_soup_can_drown_and_one_onto_land_stands_on_a_tile() {
    let mut rotten = racing(4);
    turn_rotten(&mut rotten, 3, 2, 0.0);
    on_a_raft(&mut rotten, 1, 2, 0.0);
    rotten.lanes[7] = vec![LANE_PERIOD / 4.0; 2];
    let events = rotten.step(FRAME, &here(4));
    assert!(events.iter().any(|event| matches!(event, RottenEvent::Hit { seat: 1, .. })));
    let events = rotten.step(FRAME, &here(4));
    assert!(events.iter().any(|event| matches!(event, RottenEvent::Died { seat: 1, in_soup: true, .. })));

    turn_rotten(&mut rotten, 3, 5, 5.0);
    on_a_raft(&mut rotten, 2, 5, 11.0);
    rotten.step(FRAME, &here(4));
    let chicken = rotten.chicken(2).unwrap();
    assert_eq!((chicken.row, chicken.x), (MEDIAN_ROW, 0.0));
}

#[test]
fn a_chicken_just_hit_cannot_be_hit_again_at_once() {
    let mut rotten = racing(5);
    turn_rotten(&mut rotten, 3, 3, 0.0);
    turn_rotten(&mut rotten, 4, 4, 0.0);
    on_a_raft(&mut rotten, 1, 3, 0.0);
    rotten.step(FRAME, &here(5));
    for _ in 0..(HIT_IMMUNITY_SECONDS / FRAME) as usize - 2 {
        on_a_raft(&mut rotten, 1, 4, 0.0);
        rotten.step(FRAME, &here(5));
    }
    assert_eq!(rotten.players[4].as_ref().unwrap().hits, 0);
    for _ in 0..4 {
        on_a_raft(&mut rotten, 1, 4, 0.0);
        rotten.step(FRAME, &here(5));
    }
    assert_eq!(rotten.players[4].as_ref().unwrap().hits, 1);
}

#[test]
fn eggs_roll_stay_one_to_a_lane_and_never_leave_their_rows() {
    let mut rotten = racing(8);
    for (seat, row) in [(3, 11), (4, 10), (5, 9), (6, 8), (7, 7)] {
        turn_rotten(&mut rotten, seat, row, 0.0);
    }
    let mut inputs = here(8);
    inputs[7].roll = 1.0;
    inputs[6].roll = -1.0;
    let before = (rotten.egg(7).unwrap().x, rotten.egg(6).unwrap().x);
    rotten.step(FRAME, &inputs);
    assert!(rotten.egg(7).unwrap().x > before.0 && rotten.egg(6).unwrap().x < before.1);

    for step in 0..200_usize {
        let hops: Vec<(usize, Hop)> = (3..8).map(|seat| (seat, if (step / 9 + seat) % 3 == 0 { Hop::Down } else { Hop::Up })).collect();
        rotten.step(FRAME, &with_hops(8, &hops));
        let rows: Vec<u32> = (3..8).map(|seat| rotten.egg(seat).unwrap().row).collect();
        assert_eq!(rows.iter().collect::<BTreeSet<_>>().len(), 5, "two eggs in one lane: {rows:?}");
        assert!(rows.iter().all(|row| ![0, 1, MEDIAN_ROW, START_ROW].contains(row)), "{rows:?}");
    }
}

#[test]
fn two_eggs_wanting_one_lane_do_not_both_get_it() {
    let mut rotten = racing(5);
    turn_rotten(&mut rotten, 3, 7, 0.0);
    turn_rotten(&mut rotten, 4, 9, 0.0);
    rotten.step(FRAME, &with_hops(5, &[(3, Hop::Down), (4, Hop::Up)]));
    let rows = BTreeSet::from([rotten.egg(3).unwrap().row, rotten.egg(4).unwrap().row]);
    assert_eq!(rows.len(), 2);
    assert!(rows.contains(&8));
}

#[test]
fn a_leaver_takes_a_basket_only_if_it_was_still_looking_for_one() {
    let mut rotten = racing(5);
    let mut inputs = here(5);
    inputs[4].present = false;
    rotten.step(FRAME, &inputs);
    assert_eq!((rotten.racers().len(), rotten.open_baskets()), (4, 3));
    assert!(rotten.baskets[0] == Basket::Gone || rotten.baskets[3] == Basket::Gone, "an outermost one");

    below_basket(&mut rotten, 1, 1, 0.0);
    inputs[1].hop = Some(Hop::Up);
    rotten.step(FRAME, &inputs);
    inputs[1] = SeatInput::default();
    rotten.step(FRAME, &inputs);
    assert_eq!((rotten.racers().len(), rotten.open_baskets()), (3, 2), "its basket stays shut");
    assert_eq!(rotten.winners, None);
}

#[test]
fn leavers_can_decide_the_round_and_the_match_but_never_hang_it() {
    let mut last_two = racing(3);
    last_two.step(FRAME, &here(2));
    assert_eq!(last_two.winners, None);
    last_two.step(FRAME, &here(1));
    assert_eq!(last_two.winners, Some(vec![0]));

    let mut everyone_at_once = racing(8);
    everyone_at_once.step(FRAME, &here(1));
    assert_eq!(everyone_at_once.winners, Some(vec![0]));

    let mut only_eggs_left = racing(3);
    turn_rotten(&mut only_eggs_left, 0, 4, 0.0);
    only_eggs_left.baskets = vec![Basket::Open];
    only_eggs_left.step(FRAME, &here(1));
    assert_eq!(only_eggs_left.winners, Some(vec![]));

    let mut during_the_break = racing(4);
    seat_all_but(&mut during_the_break, 3);
    during_the_break.step(FRAME, &here(4));
    assert!(matches!(during_the_break.phase, Phase::RoundOver(_)));
    during_the_break.step(FRAME, &here(1));
    assert_eq!(during_the_break.winners, Some(vec![0]));
}

#[test]
fn whoever_arrives_or_returns_is_an_egg_at_once() {
    let mut rotten = racing(4);
    rotten.step(FRAME, &here(3));
    rotten.step(FRAME, &here(8));
    assert_eq!(rotten.racers(), [0, 1, 2]);
    let rows: BTreeSet<u32> = (3..8).map(|seat| rotten.egg(seat).expect("an egg").row).collect();
    assert_eq!(rows.len(), 5);
}

#[test]
fn the_clock_turns_the_unseated_and_keeps_the_closest_when_nobody_is_seated() {
    let mut some_seated = racing(5);
    below_basket(&mut some_seated, 1, 0, 0.0);
    some_seated.step(FRAME, &with_hops(5, &[(1, Hop::Up)]));
    below_basket(&mut some_seated, 2, 1, 0.0);
    some_seated.step(FRAME, &with_hops(5, &[(2, Hop::Up)]));
    some_seated.seconds_left = 0.0;
    some_seated.step(FRAME, &here(5));
    assert_eq!(some_seated.racers(), [1, 2]);
    assert!(!some_seated.closest_stayed_in);

    let mut nobody_seated = racing(4);
    nobody_seated.chicken_mut(2).unwrap().best_row = 4;
    nobody_seated.chicken_mut(3).unwrap().best_row = 4;
    nobody_seated.seconds_left = 0.0;
    nobody_seated.step(FRAME, &here(4));
    assert_eq!(nobody_seated.racers(), [2, 3]);
    assert!(nobody_seated.closest_stayed_in, "and the players are told why");
    assert_eq!(nobody_seated.winners, None);

    let mut all_level = racing(4);
    all_level.seconds_left = 0.0;
    all_level.step(FRAME, &here(4));
    assert_eq!(all_level.winners, Some(vec![]), "everyone is rotten");
}

#[test]
fn a_match_nobody_plays_ends_with_its_first_clock() {
    for count in ROTTEN_MIN_PLAYERS..=MAX_PARTY_SEATS {
        let mut rotten = Rotten::new(&(0..count).collect::<Vec<_>>(), ChaosMode::Insiculous, 1);
        let mut seconds = 0.0;
        while rotten.winners.is_none() {
            rotten.step(FRAME, &here(count));
            seconds += FRAME;
            assert!(seconds < ROUND_SECONDS + OPENING_SECONDS + 1.0);
        }
    }
}

#[test]
fn a_hop_at_the_hosts_machine_waits_only_while_a_guest_races() {
    let frames_until_it_hops = |rotten: &mut Rotten, inputs: Inputs| {
        let mut frames = 0;
        rotten.step(FRAME, &inputs);
        while rotten.chicken(0).unwrap().row == START_ROW {
            rotten.step(FRAME, &here(4).map(|input| SeatInput { local: inputs[1].local || input.local, ..input }));
            frames += 1;
        }
        frames
    };
    let with_guests = with_hops(4, &[(0, Hop::Up)]);
    let waited = frames_until_it_hops(&mut racing(4), with_guests);
    assert!((waited as f32 * FRAME - HOST_HOP_DELAY_SECONDS).abs() <= 1.5 * FRAME, "{waited} frames");

    let everyone_local = with_guests.map(|input| SeatInput { local: true, ..input });
    assert_eq!(frames_until_it_hops(&mut racing(4), everyone_local), 0);

    let mut guests_are_home = racing(4);
    for seat in 1..4 {
        guests_are_home.chicken_mut(seat).unwrap().basket = Some(0);
    }
    guests_are_home.step(FRAME, &with_hops(4, &[(0, Hop::Up)]));
    assert_eq!(guests_are_home.chicken(0).unwrap().row, START_ROW - 1);

    let mut guests_hop = racing(4);
    guests_hop.step(FRAME, &with_hops(4, &[(2, Hop::Up)]));
    assert_eq!(guests_hop.chicken(2).unwrap().row, START_ROW - 1);
}

#[test]
fn most_rotten_is_shared_by_equals_and_nobodys_without_a_hit() {
    let mut rotten = racing(6);
    assert_eq!(rotten.most_rotten(), (0, vec![]));
    for (seat, hits) in [(3, 2), (4, 5), (5, 5)] {
        turn_rotten(&mut rotten, seat, seat as u32 + 4, 0.0);
        rotten.players[seat].as_mut().unwrap().hits = hits;
    }
    assert_eq!(rotten.most_rotten(), (5, vec![4, 5]));
}
