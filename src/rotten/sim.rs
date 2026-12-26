//! Rotten Egg's match, with no engine in it: chickens race for one basket fewer than there are
//! chickens, and whoever is left without one spends the rest of the match as an egg.
//!
//! Everything one frame asks for is read before any of it is settled, so a basket, a lane or a
//! win never goes to a player for having the lower number.

use engine_core::prelude::{hash_u32, ChaosMode, Vec2, MAX_PARTY_SEATS};

use crate::board::tile_center;
use crate::constants::*;
use crate::gameplay::rules::*;
use crate::types::Facing;

/// Two chickens have one basket, and their match would end before anyone was an egg.
pub(crate) const ROTTEN_MIN_PLAYERS: usize = 3;
/// The wait before the first race, to find your own chicken.
const OPENING_SECONDS: f32 = 3.0;
/// How long a finished round stays up, and then how long the next one's start does.
const ROUND_OVER_SECONDS: f32 = 1.2;
const READY_SECONDS: f32 = 0.8;
/// No round outlasts this: whoever has no basket by then is out.
pub(crate) const ROUND_SECONDS: f32 = 60.0;
/// Guests see the board about this late, so a hop made at the host's machine waits as long while
/// any guest races. Zero drops the handicap.
pub(crate) const HOST_HOP_DELAY_SECONDS: f32 = 0.10;
const EGG_SPEED: f32 = 190.0;
pub(crate) const EGG_HALF: f32 = 17.0;
/// An egg that hits lies splatted this long, and can neither move nor hit.
pub(crate) const EGG_SPLAT_SECONDS: f32 = 3.0;
/// A chicken that was hit cannot be hit again this soon.
pub(crate) const HIT_IMMUNITY_SECONDS: f32 = 1.5;
/// Distances to a basket's center closer than this are the same distance.
const TIE_PIXELS: f32 = 0.5;
/// The rows an egg may roll in: every lane but the last before the baskets, which stays a refuge.
const EGG_ROWS: [u32; 9] = [2, 3, 4, 5, 7, 8, 9, 10, 11];

/// What one seat asks for this frame.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct SeatInput {
    /// Somebody holds the seat.
    pub(crate) present: bool,
    /// They hold it at the host's machine.
    pub(crate) local: bool,
    /// The hop pressed this frame; for an egg, up and down change its lane.
    pub(crate) hop: Option<Hop>,
    /// Which way they hold, for an egg's roll: -1 to 1.
    pub(crate) roll: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Chicken {
    pub(crate) x: f32,
    pub(crate) row: u32,
    pub(crate) facing: Facing,
    /// Above zero while dead and waiting to stand at the start again.
    pub(crate) respawn_in: f32,
    /// The basket it sits in, for the rest of the round.
    pub(crate) basket: Option<usize>,
    immune_for: f32,
    start_col: u32,
    /// The closest to the baskets it came this round.
    best_row: u32,
    /// Hops waiting out the host's delay, with the seconds left for each.
    pending: Vec<(f32, Hop)>,
}

impl Chicken {
    fn at_start(start_col: u32) -> Self {
        Self {
            x: tile_center(start_col, 0).x,
            row: START_ROW,
            facing: Facing::START,
            respawn_in: 0.0,
            basket: None,
            immune_for: 0.0,
            start_col,
            best_row: START_ROW,
            pending: Vec::new(),
        }
    }

    /// On the board and still looking for a basket.
    pub(crate) fn is_racing(&self) -> bool {
        self.basket.is_none() && self.respawn_in <= 0.0
    }

    pub(crate) fn position(&self) -> Vec2 {
        Vec2::new(self.x, tile_center(0, self.row).y)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Egg {
    pub(crate) x: f32,
    pub(crate) row: u32,
    /// Above zero while it lies splatted.
    pub(crate) splat_for: f32,
}

impl Egg {
    pub(crate) fn position(&self) -> Vec2 {
        Vec2::new(self.x, tile_center(0, self.row).y)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Role {
    Chicken(Chicken),
    Egg(Egg),
}

#[derive(Debug, Clone)]
pub(crate) struct Player {
    pub(crate) role: Role,
    /// Chickens it has hit as an egg.
    pub(crate) hits: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Basket {
    Open,
    /// Somebody got it, whether or not they are still in the room.
    Taken,
    /// It left with a chicken who quit the race.
    Gone,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Phase {
    /// Chickens stand at the start for this much longer.
    Ready(f32),
    Racing,
    /// The round is decided and stays up for this much longer.
    RoundOver(f32),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum RottenEvent {
    Hopped { seat: usize },
    Died { seat: usize, at: Vec2, in_soup: bool },
    Seated { seat: usize, basket: usize },
    /// `egg` knocked `seat` back from here.
    Hit { seat: usize, egg: usize, at: Vec2 },
    TurnedRotten { seat: usize },
    /// The chickens stand at the start again, before a fresh row of baskets.
    RoundLaid,
}

/// One match.
#[derive(Debug, Clone)]
pub(crate) struct Rotten {
    pub(crate) players: [Option<Player>; MAX_PARTY_SEATS],
    pub(crate) baskets: Vec<Basket>,
    pub(crate) phase: Phase,
    /// 1-based; the lanes speed up with it as they do in the classic game.
    pub(crate) round: u32,
    pub(crate) seconds_left: f32,
    /// Where every lane's segments are, in the lanes' order.
    pub(crate) lanes: Vec<Vec<f32>>,
    pub(crate) play_time: f32,
    /// The seat that won, or none if nobody did, once the match is over.
    pub(crate) winners: Option<Vec<usize>>,
    /// Nobody found a basket in time, so whoever came closest stayed in.
    pub(crate) closest_stayed_in: bool,
    chaos: ChaosMode,
    match_number: u32,
}

/// Every other column, `count` of them, centered: the baskets, and where chickens start.
pub(crate) fn spread_col(count: usize, index: usize) -> u32 {
    (COLS / 2 + 2 * index as u32 + 1) - count as u32
}

impl Rotten {
    pub(crate) fn new(seats: &[usize], chaos: ChaosMode, match_number: u32) -> Self {
        let mut players: [Option<Player>; MAX_PARTY_SEATS] = Default::default();
        for &seat in seats {
            players[seat] = Some(Player { role: Role::Chicken(Chicken::at_start(0)), hits: 0 });
        }
        let mut rotten = Self {
            players,
            baskets: Vec::new(),
            phase: Phase::Ready(OPENING_SECONDS),
            round: 1,
            seconds_left: ROUND_SECONDS,
            closest_stayed_in: false,
            lanes: LANES.iter().map(|lane| initial_lane_positions(lane.count)).collect(),
            play_time: 0.0,
            winners: None,
            chaos,
            match_number,
        };
        rotten.lay_round();
        rotten
    }

    pub(crate) fn chicken(&self, seat: usize) -> Option<&Chicken> {
        match &self.players[seat].as_ref()?.role {
            Role::Chicken(chicken) => Some(chicken),
            Role::Egg(_) => None,
        }
    }

    fn chicken_mut(&mut self, seat: usize) -> Option<&mut Chicken> {
        match &mut self.players[seat].as_mut()?.role {
            Role::Chicken(chicken) => Some(chicken),
            Role::Egg(_) => None,
        }
    }

    pub(crate) fn egg(&self, seat: usize) -> Option<&Egg> {
        match &self.players[seat].as_ref()?.role {
            Role::Egg(egg) => Some(egg),
            Role::Chicken(_) => None,
        }
    }

    fn egg_mut(&mut self, seat: usize) -> Option<&mut Egg> {
        match &mut self.players[seat].as_mut()?.role {
            Role::Egg(egg) => Some(egg),
            Role::Chicken(_) => None,
        }
    }

    /// The seats still racing, seated in a basket or not.
    pub(crate) fn racers(&self) -> Vec<usize> {
        (0..MAX_PARTY_SEATS).filter(|&seat| self.chicken(seat).is_some()).collect()
    }

    fn unseated(&self) -> Vec<usize> {
        self.racers().into_iter().filter(|&seat| self.chicken(seat).is_some_and(|chicken| chicken.basket.is_none())).collect()
    }

    pub(crate) fn open_baskets(&self) -> usize {
        self.baskets.iter().filter(|&&basket| basket == Basket::Open).count()
    }

    pub(crate) fn basket_col(&self, basket: usize) -> u32 {
        spread_col(self.baskets.len(), basket)
    }

    /// Whoever hit the most chickens, ties and all; nobody if nobody hit any.
    pub(crate) fn most_rotten(&self) -> (u32, Vec<usize>) {
        let hits = |seat: usize| self.players[seat].as_ref().map_or(0, |player| player.hits);
        let most = (0..MAX_PARTY_SEATS).map(hits).max().unwrap_or(0);
        (most, (0..MAX_PARTY_SEATS).filter(|&seat| most > 0 && hits(seat) == most).collect())
    }

    /// Play `seconds` on, with what each seat asks for.
    pub(crate) fn step(&mut self, seconds: f32, inputs: &[SeatInput; MAX_PARTY_SEATS]) -> Vec<RottenEvent> {
        let mut events = Vec::new();
        self.play_time += seconds;
        for (lane, xs) in LANES.iter().zip(&mut self.lanes) {
            let velocity = lane_velocity(lane, self.chaos, self.round);
            for x in xs {
                *x = wrap_lane_x(*x + velocity * seconds);
            }
        }
        if self.winners.is_some() {
            return events;
        }
        self.follow_the_room(inputs);
        self.roll_eggs(seconds, inputs);
        match self.phase {
            Phase::Ready(left) if left > seconds => self.phase = Phase::Ready(left - seconds),
            Phase::Ready(_) => self.phase = Phase::Racing,
            Phase::RoundOver(left) if left > seconds => self.phase = Phase::RoundOver(left - seconds),
            Phase::RoundOver(_) => {
                self.round += 1;
                self.phase = Phase::Ready(READY_SECONDS);
                self.lay_round();
                events.push(RottenEvent::RoundLaid);
            }
            Phase::Racing => self.race(seconds, inputs, &mut events),
        }
        self.judge(&mut events);
        events
    }

    /// Take out whoever left, and bring whoever arrived in as an egg.
    fn follow_the_room(&mut self, inputs: &[SeatInput; MAX_PARTY_SEATS]) {
        for (seat, input) in inputs.iter().enumerate() {
            match (&self.players[seat], input.present) {
                (Some(_), false) => {
                    let was_looking = self.chicken(seat).is_some_and(|chicken| chicken.basket.is_none());
                    self.players[seat] = None;
                    if was_looking && !matches!(self.phase, Phase::RoundOver(_)) {
                        self.take_outermost_basket();
                    }
                }
                (None, true) => {
                    self.players[seat] = Some(Player { role: Role::Egg(self.fresh_egg(seat)), hits: 0 });
                }
                _ => {}
            }
        }
    }

    /// One chicken fewer is looking, so one basket fewer is there to find.
    fn take_outermost_basket(&mut self) {
        let middle = (self.baskets.len() as f32 - 1.0) / 2.0;
        let outermost = (0..self.baskets.len())
            .filter(|&basket| self.baskets[basket] == Basket::Open)
            .max_by(|&one, &other| (one as f32 - middle).abs().total_cmp(&(other as f32 - middle).abs()));
        if let Some(basket) = outermost {
            self.baskets[basket] = Basket::Gone;
        }
    }

    /// A number that is nobody's in particular: it differs by match, round, place and seat.
    fn lot(&self, place: u32, seat: usize) -> u32 {
        [self.match_number, self.round, place, seat as u32].into_iter().fold(0, |mixed, part| {
            let mixed = hash_u32(mixed ^ part.wrapping_add(1));
            hash_u32(mixed ^ (mixed >> 15)) ^ (mixed >> 13)
        })
    }

    fn row_is_free(&self, row: u32) -> bool {
        (0..MAX_PARTY_SEATS).all(|seat| self.egg(seat).is_none_or(|egg| egg.row != row))
    }

    fn fresh_egg(&self, seat: usize) -> Egg {
        let first = self.lot(0, seat) as usize;
        let row = (0..EGG_ROWS.len()).map(|step| EGG_ROWS[(first + step) % EGG_ROWS.len()]).find(|&row| self.row_is_free(row));
        Egg { x: 0.0, row: row.expect("there are more lanes than seats"), splat_for: 0.0 }
    }

    fn roll_eggs(&mut self, seconds: f32, inputs: &[SeatInput; MAX_PARTY_SEATS]) {
        let mut claims: Vec<(usize, u32)> = Vec::new();
        for (seat, input) in inputs.iter().enumerate() {
            let Some(egg) = self.egg_mut(seat) else { continue };
            if egg.splat_for > 0.0 {
                egg.splat_for -= seconds;
                continue;
            }
            let reach = WIN_W / 2.0 - EGG_HALF;
            egg.x = (egg.x + input.roll.clamp(-1.0, 1.0) * EGG_SPEED * seconds).clamp(-reach, reach);
            let row = egg.row;
            let target = match input.hop {
                Some(Hop::Up) => EGG_ROWS.iter().rev().copied().find(|&other| other < row && self.row_is_free(other)),
                Some(Hop::Down) => EGG_ROWS.iter().copied().find(|&other| other > row && self.row_is_free(other)),
                _ => None,
            };
            claims.extend(target.map(|row| (seat, row)));
        }
        for &(seat, row) in &claims {
            let is_outdrawn = claims.iter().any(|&(other, wanted)| wanted == row && self.lot(row, other) > self.lot(row, seat));
            if let (false, Some(egg)) = (is_outdrawn, self.egg_mut(seat)) {
                egg.row = row;
            }
        }
    }

    fn race(&mut self, seconds: f32, inputs: &[SeatInput; MAX_PARTY_SEATS], events: &mut Vec<RottenEvent>) {
        self.seconds_left -= seconds;
        let guests_race = self.unseated().into_iter().any(|seat| !inputs[seat].local);
        let mut entering: Vec<(usize, usize)> = Vec::new();

        for (seat, input) in inputs.iter().enumerate() {
            let Some(chicken) = self.chicken_mut(seat) else { continue };
            if chicken.basket.is_some() {
                continue;
            }
            chicken.immune_for -= seconds;
            if chicken.respawn_in > 0.0 {
                chicken.respawn_in -= seconds;
                if chicken.respawn_in <= 0.0 {
                    let best_row = chicken.best_row;
                    *chicken = Chicken { best_row, ..Chicken::at_start(chicken.start_col) };
                }
                continue;
            }
            let delay = if input.local && guests_race { HOST_HOP_DELAY_SECONDS } else { 0.0 };
            chicken.pending.extend(input.hop.map(|hop| (delay + seconds, hop)));
            for (wait, _) in &mut chicken.pending {
                *wait -= seconds;
            }
            let is_due = chicken.pending.first().is_some_and(|&(wait, _)| wait <= f32::EPSILON);
            let hop = is_due.then(|| chicken.pending.remove(0).1);

            if self.ride(seat, seconds, events) {
                continue;
            }
            if let Some(hop) = hop {
                entering.extend(self.hop(seat, hop, events).map(|basket| (seat, basket)));
            }
        }
        self.settle_baskets(&entering, events);
        self.hit_chickens(events);
    }

    /// Carry a chicken with its raft, and take it if what it stands on kills. True if it died.
    fn ride(&mut self, seat: usize, seconds: f32, events: &mut Vec<RottenEvent>) -> bool {
        let (chaos, round, play_time) = (self.chaos, self.round, self.play_time);
        let Some(&Chicken { x, row, .. }) = self.chicken(seat) else { return false };
        let Some(lane) = LANES.iter().position(|lane| lane.row == row) else { return false };
        let (def, xs) = (&LANES[lane], &self.lanes[lane]);
        let (is_dead, in_soup, drift) = if is_water_row(row) {
            match platform_under(x, def, xs, chaos, round, play_time) {
                Some(velocity) => (swept_off(x + velocity * seconds), true, velocity * seconds),
                None => (true, true, 0.0),
            }
        } else {
            (road_hit(x, def, xs), false, 0.0)
        };
        let Some(chicken) = self.chicken_mut(seat) else { return false };
        chicken.x += drift;
        if is_dead {
            events.push(RottenEvent::Died { seat, at: chicken.position(), in_soup });
            chicken.respawn_in = RESPAWN_DELAY;
            chicken.pending.clear();
        }
        is_dead
    }

    /// Hop a chicken one tile. A hop up from the last lane moves nobody by itself: it returns the
    /// open basket it would reach, and into a wall or a taken one it does not happen at all.
    fn hop(&mut self, seat: usize, hop: Hop, events: &mut Vec<RottenEvent>) -> Option<usize> {
        let &Chicken { x, row, .. } = self.chicken(seat)?;
        let (new_x, new_row) = apply_hop(x, row, hop);
        events.push(RottenEvent::Hopped { seat });
        self.chicken_mut(seat)?.facing = hop.facing();
        if new_row == HOME_ROW {
            let col = nearest_col(new_x);
            return (0..self.baskets.len()).find(|&basket| self.basket_col(basket) == col && self.baskets[basket] == Basket::Open);
        }
        let chicken = self.chicken_mut(seat)?;
        chicken.row = new_row;
        chicken.x = if is_water_row(new_row) { new_x } else { tile_center(nearest_col(new_x), 0).x };
        chicken.best_row = chicken.best_row.min(new_row);
        self.ride(seat, 0.0, events);
        None
    }

    /// Give each basket to the chicken nearest its middle, or by lot between equals. The others
    /// stay where they hopped from.
    fn settle_baskets(&mut self, entering: &[(usize, usize)], events: &mut Vec<RottenEvent>) {
        for basket in 0..self.baskets.len() {
            let center = tile_center(self.basket_col(basket), 0).x;
            let off_center = |seat: usize| self.chicken(seat).map_or(f32::MAX, |chicken| (chicken.x - center).abs());
            let hopefuls: Vec<usize> = entering.iter().filter(|&&(_, wanted)| wanted == basket).map(|&(seat, _)| seat).collect();
            let nearest = hopefuls.iter().map(|&seat| off_center(seat)).fold(f32::MAX, f32::min);
            let winner = hopefuls
                .into_iter()
                .filter(|&seat| off_center(seat) <= nearest + TIE_PIXELS)
                .max_by_key(|&seat| self.lot(basket as u32 + START_ROW, seat));
            let Some(seat) = winner else { continue };
            self.baskets[basket] = Basket::Taken;
            if let Some(chicken) = self.chicken_mut(seat) {
                chicken.basket = Some(basket);
                chicken.row = HOME_ROW;
                chicken.x = center;
                chicken.pending.clear();
            }
            events.push(RottenEvent::Seated { seat, basket });
        }
    }

    /// Every egg that touches a chicken knocks it back a row and splats. What the chicken lands on
    /// has its say on the next frame.
    fn hit_chickens(&mut self, events: &mut Vec<RottenEvent>) {
        for egg_seat in 0..MAX_PARTY_SEATS {
            let Some(&Egg { x: egg_x, row: egg_row, splat_for }) = self.egg(egg_seat) else { continue };
            if splat_for > 0.0 {
                continue;
            }
            let mut hits = 0;
            for seat in 0..MAX_PARTY_SEATS {
                let Some(chicken) = self.chicken_mut(seat) else { continue };
                let is_touching = chicken.row == egg_row && (chicken.x - egg_x).abs() < EGG_HALF + CHICKEN_HALF;
                if !is_touching || !chicken.is_racing() || chicken.immune_for > 0.0 {
                    continue;
                }
                events.push(RottenEvent::Hit { seat, egg: egg_seat, at: chicken.position() });
                chicken.row += 1;
                if !is_water_row(chicken.row) {
                    chicken.x = tile_center(nearest_col(chicken.x), 0).x;
                }
                chicken.immune_for = HIT_IMMUNITY_SECONDS;
                hits += 1;
            }
            if hits > 0 {
                if let Some(egg) = self.egg_mut(egg_seat) {
                    egg.splat_for = EGG_SPLAT_SECONDS;
                }
                if let Some(player) = &mut self.players[egg_seat] {
                    player.hits += hits;
                }
            }
        }
    }

    /// End the round if it is decided, and the match if at most one chicken is left. Baskets
    /// running out, the clock and leavers all come through here.
    fn judge(&mut self, events: &mut Vec<RottenEvent>) {
        let racers = self.racers();
        if racers.len() < 2 {
            self.winners = Some(racers);
            return;
        }
        let is_playing = !matches!(self.phase, Phase::RoundOver(_));
        let is_out_of_time = self.seconds_left <= 0.0;
        if is_playing && (self.open_baskets() == 0 || is_out_of_time) {
            let unseated = self.unseated();
            let nobody_is_seated = unseated.len() == self.racers().len();
            let best = unseated.iter().filter_map(|&seat| self.chicken(seat)).map(|chicken| chicken.best_row).min();
            let leaders: Vec<usize> =
                unseated.iter().copied().filter(|&seat| self.chicken(seat).map(|chicken| chicken.best_row) == best).collect();
            // With no basket reached, whoever came closest stays in, unless nobody came closer
            // than anybody else.
            let stay_in = if nobody_is_seated && leaders.len() < unseated.len() { leaders } else { Vec::new() };
            self.closest_stayed_in = !stay_in.is_empty();
            for seat in unseated.into_iter().filter(|seat| !stay_in.contains(seat)) {
                let egg = self.fresh_egg(seat);
                if let Some(player) = &mut self.players[seat] {
                    player.role = Role::Egg(egg);
                }
                events.push(RottenEvent::TurnedRotten { seat });
            }
            self.phase = Phase::RoundOver(ROUND_OVER_SECONDS);
        }
        let racers = self.racers();
        if racers.len() < 2 {
            self.winners = Some(racers);
        }
    }

    /// Stand every chicken at the start and lay one basket fewer than there are chickens. Who
    /// starts where goes round from one round, and one match, to the next.
    fn lay_round(&mut self) {
        let racers = self.racers();
        for (index, &seat) in racers.iter().enumerate() {
            let place = (index + self.round as usize + self.match_number as usize) % racers.len();
            if let Some(chicken) = self.chicken_mut(seat) {
                *chicken = Chicken::at_start(spread_col(racers.len(), place));
            }
        }
        self.baskets = vec![Basket::Open; racers.len().saturating_sub(1)];
        self.seconds_left = ROUND_SECONDS;
        self.closest_stayed_in = false;
    }
}

#[cfg(test)]
#[path = "sim_tests.rs"]
mod tests;
