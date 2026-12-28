//! Rotten Egg: three to eight chickens, always one basket too few, and the last one there is a
//! rotten egg. A prototype: its eggs are plain drawn shapes until the rules have been played.
//!
//! - [`sim`] — the match, with no engine in it
//! - [`view`] — the board's row of baskets, the chickens, the eggs, the badges and the panels
//! - here — who is in the room, what each seat asks for, and what an event sounds like
//!
//! It shares the classic game's lanes, hazards and hops, and none of its five nests, lives,
//! score, achievements or bun.

mod sim;
#[cfg(test)]
mod tests;
mod view;

use engine_core::prelude::*;

use crate::constants::*;
use crate::effects;
use crate::gameplay::rules::{resolve_hop, LANES};
use crate::gameplay::pose_chicken;
use crate::music::Moment;
use crate::spawning;
use crate::types::*;
use sim::*;
use view::{RottenArt, RottenCast};

/// How long a result stays up before a press may start the next match, so a hop meant for the
/// last basket does not skip it.
const RESULT_SECONDS: f32 = 1.0;

/// Who is in the room, from the lobby on, and the match while there is one.
pub(crate) struct RottenMode {
    pub(crate) seats: PartySeats,
    /// Matches begun, which turns the starts and draws the lots.
    match_number: u32,
    playing: Option<RottenMatch>,
}

struct RottenMatch {
    rules: Rotten,
    cast: RottenCast,
    /// Who won and what everyone was called, once the match is over.
    result: Option<PartyResult>,
    seconds_since_result: f32,
}

impl Default for RottenMode {
    fn default() -> Self {
        Self { seats: PartySeats::new(MAX_PARTY_SEATS), match_number: 0, playing: None }
    }
}

impl RottenMode {
    /// Drop the match after the editor's Stop, and let the local partner go. The restore has
    /// already taken the match's entities, so there is nothing to despawn.
    pub(crate) fn forget_match(&mut self) {
        self.playing = None;
        self.seats.forget_local_partner();
    }

    pub(crate) fn can_start(&self) -> bool {
        self.seats.count() >= ROTTEN_MIN_PLAYERS
    }
}

fn player(seat: usize) -> PlayerId {
    PlayerId(seat as u8)
}

/// What a phone that arrives, returns or is known by something new is told: what it is now, or how
/// the match it missed ended.
fn arrival_cue(identities: &SeatIdentities, guest: PlayerId, playing: &RottenMatch, has_lapsed: bool) -> RoomCue {
    match &playing.result {
        Some(result) => result.cue(identities, guest),
        None if !has_lapsed && playing.rules.chicken(guest.index()).is_some() => identities.room_cue(guest, "Chicken"),
        None => identities.room_cue(guest, "Rotten Egg"),
    }
}

impl FroggerGame {
    pub(crate) fn start_rotten(&mut self, ctx: &mut GameContext) {
        self.leave_rotten_match(ctx.world);
        // The creator may have stood over the lobby while people came and went.
        self.rotten.seats.update(ctx.input, ctx.players, false);
        if !self.rotten.can_start() {
            // A room that emptied after the last match fills up again in the lobby.
            self.state = GameState::ModeSelect { selection: 0 };
            return;
        }
        self.seat_players(ctx);
        let seats: Vec<usize> = self.rotten.seats.present().map(PlayerId::index).collect();
        let rules = Rotten::new(&seats, self.chaos_mode, self.rotten.match_number);
        self.rotten.match_number = self.rotten.match_number.wrapping_add(1);

        self.board_maps = spawning::spawn_board(ctx.world, &self.sheets);
        self.lanes = LANES.iter().map(|&def| spawning::spawn_lane(ctx.world, &self.sheets, def, self.chaos_mode, 0.0)).collect();
        let mut cast = RottenCast::spawn(ctx.world, &self.sheets, &rules);
        cast.lay_baskets(ctx.world, &self.sheets, &self.board_maps, &rules);
        self.rotten.playing = Some(RottenMatch { rules, cast, result: None, seconds_since_result: 0.0 });
        self.show_rotten(ctx);

        self.apply_theme(ctx.world);
        self.state = GameState::Rotten;
        self.rotten.seats.clear_lapses();
        self.music.game.restart(ctx);
        for guest in self.rotten.seats.tell_everyone(ctx.identities) {
            ctx.emit_room_cue(&ctx.identities.room_cue(guest, "Chicken"));
        }
    }

    /// Draw the match as the rules have it, everyone in what they wear. Nothing with no match on.
    pub(crate) fn show_rotten(&mut self, ctx: &mut GameContext) {
        let Some(playing) = &mut self.rotten.playing else { return };
        let identities = PartyResult::shown(&playing.result, ctx.identities);
        let art = RottenArt { sheets: &self.sheets, wardrobe: self.wardrobe.as_ref(), identities };
        playing.cast.follow(ctx.world, &art, &playing.rules, self.music.since_beat);
    }

    /// Put the mode away and let its local partner go. Safe with no match on.
    pub(crate) fn leave_rotten(&mut self, world: &mut World) {
        self.leave_rotten_match(world);
        self.rotten.seats.forget_local_partner();
    }

    fn leave_rotten_match(&mut self, world: &mut World) {
        if let Some(played) = self.rotten.playing.take() {
            played.cast.despawn(world);
        }
    }

    pub(crate) fn update_rotten(&mut self, ctx: &mut GameContext) {
        self.rotten.seats.update(ctx.input, ctx.players, false);
        let Some(playing) = &self.rotten.playing else {
            self.reset_to_title(ctx);
            return;
        };
        for guest in self.rotten.seats.to_tell(ctx.identities) {
            ctx.emit_room_cue(&arrival_cue(ctx.identities, guest, playing, self.rotten.seats.has_lapsed(guest)));
        }
        let is_over = playing.result.is_some();
        if is_over {
            self.update_rotten_result(ctx);
        } else if self.pause_holds(ctx, MAX_PARTY_SEATS) {
            self.show_rotten(ctx);
            return;
        }

        let Some(playing) = &mut self.rotten.playing else { return };
        let seats = &self.rotten.seats;
        let inputs = std::array::from_fn(|seat| read_seat(seats, player(seat), ctx));
        let events = playing.rules.step(ctx.delta_time, &inputs);
        self.rotten.seats.clear_lapses();
        for event in &events {
            if *event == RottenEvent::RoundLaid {
                playing.cast.lay_baskets(ctx.world, &self.sheets, &self.board_maps, &playing.rules);
            }
        }
        let play_time = playing.rules.play_time;
        for (lane, xs) in self.lanes.iter_mut().zip(&playing.rules.lanes) {
            lane.xs.clone_from(xs);
        }
        self.show_rotten(ctx);
        self.sync_lanes(ctx.world, play_time);
        crate::board::animate(ctx.world, &self.board_maps, &self.sheets, play_time);
        for event in events {
            self.show_rotten_event(ctx, event);
        }
        if is_over {
            return;
        }
        let Some(playing) = &mut self.rotten.playing else { return };
        if let Some(winners) = &playing.rules.winners {
            let result = PartyResult::new(ctx.identities, winners.iter().copied().map(player));
            for cue in result.cues(ctx.identities, &self.rotten.seats) {
                ctx.emit_room_cue(&cue);
            }
            playing.result = Some(result);
        }
    }

    fn update_rotten_result(&mut self, ctx: &mut GameContext) {
        let input = MenuInput::read_local(ctx.input);
        let Some(playing) = &mut self.rotten.playing else { return };
        playing.seconds_since_result += ctx.delta_time;
        if playing.seconds_since_result < RESULT_SECONDS {
            return;
        }
        if input.back || ctx.players.just_activated_locally(GameAction::Menu, ctx.input) {
            self.reset_to_title(ctx);
        } else if ctx.players.just_activated_locally(GameAction::Action1, ctx.input) {
            self.start_game(ctx);
        }
    }

    /// The burst, the note and the phones' buzz each event has.
    fn show_rotten_event(&mut self, ctx: &mut GameContext, event: RottenEvent) {
        let theme = ChaosTheme::for_mode(self.chaos_mode);
        let white = self.sheets.white;
        let Some(playing) = &self.rotten.playing else { return };
        match event {
            RottenEvent::Hopped { seat } => {
                let (Some(chicken), Some(entity)) = (playing.rules.chicken(seat), playing.cast.chickens[seat]) else { return };
                // A hop into a basket ends in its headbang, which is posed already.
                if chicken.basket.is_none() {
                    pose_chicken(ctx.world, entity, chicken.facing, true);
                }
                ctx.particles.spawn_burst(chicken.position(), &effects::hop_puff(&theme, white));
                self.music.play(ctx, Moment::Hop { chicken: entity, index: seat % 2 });
            }
            RottenEvent::Died { seat, at, in_soup } => {
                if in_soup {
                    ctx.particles.spawn_burst(at, &effects::soup_splash(&theme, white));
                }
                self.show_poof(ctx.world, at);
                self.music.play(ctx, Moment::Death);
                ctx.emit_room_cue(&RoomCue::haptic(player(seat), "hit"));
            }
            RottenEvent::Seated { seat, basket } => {
                let at = spawning::nest_center_at(playing.rules.basket_col(basket));
                let burst = spawning::spawn_oneshot(ctx.world, "Arrival burst", &ARRIVAL_BURST, &self.sheets.arrival_burst, at, CELEBRATE_CLIP);
                self.transient_visuals.push(burst);
                self.music.play(ctx, Moment::Home);
                ctx.emit_room_cue(&RoomCue::haptic(player(seat), "score"));
            }
            RottenEvent::Hit { seat, egg, at } => {
                ctx.particles.spawn_burst(at, &effects::egg_splat(&theme, white));
                self.music.play(ctx, Moment::Death);
                ctx.emit_room_cue(&RoomCue::haptic(player(seat), "hit"));
                ctx.emit_room_cue(&RoomCue::haptic(player(egg), "score"));
            }
            RottenEvent::TurnedRotten { seat } => {
                ctx.emit_room_cue(&RoomCue::haptic(player(seat), "eliminate"));
                if player(seat) != PlayerId::P1 {
                    ctx.emit_room_cue(&ctx.identities.room_cue(player(seat), "Rotten Egg"));
                }
            }
            RottenEvent::RoundLaid => self.music.play(ctx, Moment::Clear),
        }
    }
}

fn read_seat(seats: &PartySeats, seat: PlayerId, ctx: &GameContext) -> SeatInput {
    let pressed = |action| seats.just_activated(seat, action, ctx.input, ctx.players);
    SeatInput {
        // Someone who left and came back in a pause has still left; they arrive a frame later.
        present: seats.is_present(seat) && !seats.has_lapsed(seat),
        local: seats.is_local(seat),
        hop: resolve_hop(
            pressed(GameAction::MoveUp),
            pressed(GameAction::MoveDown),
            pressed(GameAction::MoveLeft),
            pressed(GameAction::MoveRight),
        ),
        roll: seats.movement(seat, ctx.input, ctx.players).x,
    }
}
