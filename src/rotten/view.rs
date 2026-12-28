//! Rotten Egg on screen: the row of baskets, the chickens, the placeholder eggs, and the badges
//! and panels over them.

use engine_core::prelude::*;

use super::{player, RottenMatch};
use super::sim::*;
use crate::board::Terrain;
use crate::constants::*;
use crate::gameplay::pose_chicken;
use crate::gameplay::poses::{headbang_pose, write_pose};
use crate::hud::Board;
use crate::spawning;
use crate::types::*;
use crate::wardrobe::{dress, Bird};

/// The colored pad each chicken stands on: over the lanes and the baskets, under the chicken.
const PAD_DEPTH: f32 = 0.5;
const PAD_SIZE: Vec2 = Vec2::new(40.0, 10.0);
/// How far under a chicken's middle its pad lies.
const PAD_DROP: f32 = 18.0;
const BADGE_TEXT: f32 = 12.0;
/// How far over a chicken's or an egg's middle its badge floats: clear of the tallest hat.
const BADGE_LIFT: f32 = 30.0;
const HUD_TEXT: f32 = 14.0;
/// The row of badges, below the board.
const HUD_ROW_Y: f32 = WIN_H - BAND + 22.0;
const NOTICE_Y: f32 = WIN_H - BAND + 46.0;

const EGG_SHELL: Color = Color::new(0.93, 0.95, 0.72, 1.0);
const EGG_INK: Color = Color::new(0.16, 0.2, 0.08, 1.0);
const EGG_SPOT: Color = Color::new(0.47, 0.62, 0.25, 1.0);
const FADED: Color = Color::new(0.6, 0.58, 0.65, 1.0);
const CREAM: Color = Color::new(1.0, 0.96, 0.82, 1.0);

/// What everyone in the match is drawn with.
pub(super) struct RottenArt<'a> {
    pub(super) sheets: &'a Sheets,
    pub(super) wardrobe: Option<&'a engine_core::players_menu::Wardrobe<Bird>>,
    pub(super) identities: &'a SeatIdentities,
}

impl RottenArt<'_> {
    /// The player's own bird, or one of the two as they come, turn about.
    fn bird(&self, seat: usize) -> &Bird {
        let own = self.wardrobe.and_then(|wardrobe| wardrobe.worn_by(player(seat), self.identities));
        own.unwrap_or(&self.sheets.plain_chickens[seat % 2])
    }

    fn pad_color(&self, seat: usize) -> Vec4 {
        let color = self.identities.color(player(seat)).color();
        Vec4::new(color.r, color.g, color.b, 1.0)
    }
}

/// The entities of one match that the classic board does not already own.
pub(super) struct RottenCast {
    pub(super) chickens: [Option<EntityId>; MAX_PARTY_SEATS],
    pub(super) pads: [Option<EntityId>; MAX_PARTY_SEATS],
    /// The build of the bird in each seat: the tall one sits deeper in a basket.
    builds: [&'static SheetSpec; MAX_PARTY_SEATS],
    baskets: Vec<EntityId>,
}

impl RottenCast {
    /// The entities, plain until [`follow`](Self::follow) dresses them.
    pub(super) fn spawn(world: &mut World, sheets: &Sheets, rules: &Rotten) -> Self {
        let mut cast = Self { chickens: [None; MAX_PARTY_SEATS], pads: [None; MAX_PARTY_SEATS], builds: [&CHICKEN_ROUND; MAX_PARTY_SEATS], baskets: Vec::new() };
        for seat in rules.racers() {
            cast.chickens[seat] = Some(spawning::spawn_chicken(world, &sheets.plain_chickens[0], seat));
            let pad = world
                .spawn()
                .with(Name::new(format!("Pad {}", seat + 1)))
                .with(Transform2D::from_parts(Vec2::ZERO, 0.0, PAD_SIZE / RENDER_UNIT))
                .with(Sprite::new(sheets.white).with_depth(PAD_DEPTH))
                .id();
            cast.pads[seat] = Some(pad);
        }
        cast
    }

    pub(super) fn despawn(self, world: &mut World) {
        for entity in self.chickens.into_iter().chain(self.pads).flatten().chain(self.baskets) {
            world.remove_entity(&entity).ok();
        }
    }

    /// Stand this round's baskets on the home row, with the wall closed between them.
    pub(super) fn lay_baskets(&mut self, world: &mut World, sheets: &Sheets, maps: &[BoardMap], rules: &Rotten) {
        for basket in self.baskets.drain(..) {
            world.remove_entity(&basket).ok();
        }
        let cols: Vec<u32> = (0..rules.baskets.len()).map(|basket| rules.basket_col(basket)).collect();
        self.baskets = cols
            .iter()
            .enumerate()
            .map(|(basket, &col)| spawning::spawn_nest(world, sheets, &format!("Basket {basket}"), spawning::nest_center_at(col)))
            .collect();
        for map in maps {
            let holds_baskets = match map.terrain {
                Terrain::Floor => true,
                Terrain::Wall => false,
                Terrain::Soup | Terrain::Belt => continue,
            };
            if let Some(tiles) = world.get_mut::<Tilemap>(map.entity) {
                for col in 0..COLS {
                    tiles.set_tile(col, HOME_ROW, u32::from(cols.contains(&col) == holds_baskets));
                }
            }
        }
    }

    /// Draw every chicken and basket where the rules say it is. The eggs are drawn with the badges.
    pub(super) fn follow(&mut self, world: &mut World, art: &RottenArt<'_>, rules: &Rotten, since_beat: f32) {
        for seat in 0..MAX_PARTY_SEATS {
            if let Some(entity) = self.chickens[seat] {
                let bird = art.bird(seat);
                self.builds[seat] = bird.spec;
                dress(world, entity, bird, bird.spec.sprite_offset());
            }
            if let Some(sprite) = self.pads[seat].and_then(|pad| world.get_mut::<Sprite>(pad)) {
                sprite.color = art.pad_color(seat);
            }
            let chicken = rules.chicken(seat).filter(|chicken| chicken.respawn_in <= 0.0);
            for (entity, drop) in [(self.chickens[seat], 0.0), (self.pads[seat], PAD_DROP)] {
                let Some(entity) = entity else { continue };
                if let Some(sprite) = world.get_mut::<Sprite>(entity) {
                    sprite.visible = chicken.is_some();
                }
                if let (Some(chicken), Some(transform)) = (chicken, world.get_mut::<Transform2D>(entity)) {
                    transform.position = drawn_at(chicken, self.builds[seat]) - Vec2::new(0.0, drop);
                }
            }
            if let (Some(chicken), Some(entity)) = (chicken, self.chickens[seat]) {
                if chicken.basket.is_some() {
                    if let Some(machine) = world.get_mut::<ClipStateMachine>(entity) {
                        let _ = machine.transition_to(HEADBANG_CLIP);
                    }
                    // The machine starts the clip over on the frame it enters; from the next this holds.
                    write_pose(world, entity, headbang_pose(since_beat));
                } else if chicken.row == START_ROW && chicken.facing == Facing::START {
                    let is_posed = world.get::<ClipStateMachine>(entity).is_some_and(|machine| machine.state() == Facing::START.idle_state());
                    if !is_posed {
                        pose_chicken(world, entity, Facing::START, false);
                    }
                }
            }
        }
        for (basket, &entity) in self.baskets.iter().enumerate() {
            let state = rules.baskets[basket];
            if let Some(sprite) = world.get_mut::<Sprite>(entity) {
                sprite.visible = state != Basket::Gone;
            }
            if let Some(machine) = world.get_mut::<ClipStateMachine>(entity) {
                if state == Basket::Taken && machine.state() == NEST_EMPTY {
                    let _ = machine.transition_to(NEST_ARRIVAL);
                }
            }
        }
    }
}

/// Where a chicken is drawn: on its tile, or on the straw of its basket.
fn drawn_at(chicken: &Chicken, build: &SheetSpec) -> Vec2 {
    match chicken.basket {
        Some(_) => {
            let nest = Vec2::new(chicken.x, NEST_Y);
            spawning::composition_at(nest, build)
        }
        None => chicken.position(),
    }
}

impl FroggerGame {
    /// Who is in, how to join, and what the match still waits for.
    pub(crate) fn draw_rotten_lobby(&self, ctx: &mut GameContext) {
        let binding = |action| ctx.players.prompt_label(PlayerId::P2, action);
        let join = ctx
            .strings
            .tr(ctx.touch.wording("rotten.join", "rotten.join_touch"))
            .replace("{p2_left}", &binding(GameAction::MoveLeft))
            .replace("{p2_right}", &binding(GameAction::MoveRight));
        let wait = ctx.strings.tr(if self.rotten.can_start() { "rotten.rule" } else { "rotten.wait" }).to_string();
        draw_party_lobby(ctx.ui, ctx.window_size, ctx.touch.menu_scale(), &self.rotten.seats, ctx.identities, [&join, &wait], self.player_font.handle());
    }

    pub(crate) fn draw_rotten(&self, ctx: &mut GameContext) {
        let Some(playing) = &self.rotten.playing else { return };
        let rules = &playing.rules;
        let camera = ctx.game_ui_camera();
        let board = Board::projected(&camera);
        // Every egg before any badge: one a row up would cover the badge under it.
        for egg in (0..MAX_PARTY_SEATS).filter_map(|seat| rules.egg(seat)) {
            draw_egg(ctx.ui, camera.world_to_screen(egg.position()), camera.zoom, egg.splat_for > 0.0);
        }
        for (seat, build) in playing.cast.builds.iter().enumerate() {
            let at = match (rules.chicken(seat), rules.egg(seat)) {
                (Some(chicken), _) if chicken.respawn_in <= 0.0 => drawn_at(chicken, build),
                (_, Some(egg)) => egg.position(),
                _ => continue,
            };
            // A seated chicken's badge would sit on the round's line, so it hangs below instead.
            let is_seated = rules.chicken(seat).is_some_and(|chicken| chicken.basket.is_some());
            let lift = if is_seated { -BADGE_LIFT } else { BADGE_LIFT };
            let badge = PartyResult::shown(&playing.result, ctx.identities).badge(player(seat));
            let size = BADGE_TEXT * camera.zoom;
            let half = badge_size(ctx.ui, &badge.label, size, self.player_font.handle()).x / 2.0;
            // At the board's edge a wide badge would be cut off.
            let (left, right) = (board.point(Vec2::ZERO).x + half, board.point(Vec2::new(WIN_W, 0.0)).x - half);
            let mut center = camera.world_to_screen(at + Vec2::new(0.0, lift));
            center.x = center.x.clamp(left, right.max(left));
            draw_seat_badge(ctx.ui, center, &badge, size, self.player_font.handle());
        }
        self.draw_rotten_hud(ctx, board, playing);
        if let Some(result) = &playing.result {
            self.draw_rotten_result(ctx, playing, result);
        }
        if self.pause.is_active() {
            self.draw_pause(ctx);
        }
    }

    /// The round, the open baskets and the clock on top; everyone's badge and what they are below.
    fn draw_rotten_hud(&self, ctx: &mut GameContext, board: Board, playing: &RottenMatch) {
        let rules = &playing.rules;
        let identities = PartyResult::shown(&playing.result, ctx.identities);
        let line = ctx
            .strings
            .tr("rotten.round")
            .replace("{round}", &rules.round.to_string())
            .replace("{baskets}", &rules.open_baskets().to_string())
            .replace("{seconds}", &rules.seconds_left.max(0.0).ceil().to_string());
        let size = ctx.ui.theme().text.font_size * board.zoom;
        ctx.ui.label_centered_styled(&line, board.round_line(), ctx.ui.theme().text.color, size);

        let zoom = board.zoom;
        let here: Vec<usize> = (0..MAX_PARTY_SEATS).filter(|&seat| rules.players[seat].is_some()).collect();
        let step = WIN_W / MAX_PARTY_SEATS as f32;
        let first = (WIN_W - step * (here.len() as f32 - 1.0)) / 2.0;
        for (index, &seat) in here.iter().enumerate() {
            let center = board.point(Vec2::new(first + step * index as f32 - 14.0, HUD_ROW_Y));
            let badge = draw_seat_badge(ctx.ui, center, &identities.badge(player(seat)), HUD_TEXT * zoom, self.player_font.handle());
            let beside = Vec2::new(badge.x + badge.width + 16.0 * zoom, center.y);
            match (rules.chicken(seat), &rules.players[seat]) {
                (Some(chicken), _) if chicken.basket.is_some() => {
                    // Home: a tick.
                    ctx.ui.line(beside + Vec2::new(-7.0, 0.0) * zoom, beside + Vec2::new(-2.0, 6.0) * zoom, CREAM, 3.0 * zoom);
                    ctx.ui.line(beside + Vec2::new(-2.0, 6.0) * zoom, beside + Vec2::new(8.0, -7.0) * zoom, CREAM, 3.0 * zoom);
                }
                (None, Some(egg)) => {
                    ctx.ui.circle(beside, 10.0 * zoom, EGG_INK);
                    ctx.ui.circle(beside, 8.0 * zoom, EGG_SHELL);
                    let hits = Rect::centered(beside, Vec2::new(20.0, 16.0) * zoom);
                    self.plain_number(ctx.ui, egg.hits, hits, EGG_INK, 12.0 * zoom);
                }
                _ => {}
            }
        }

        let (notice, color) = match rules.phase {
            Phase::Ready(seconds) => {
                (ctx.strings.tr("rotten.ready").replace("{seconds}", &seconds.ceil().to_string()), CREAM)
            }
            Phase::RoundOver(_) if rules.closest_stayed_in => (ctx.strings.tr("rotten.closest").to_string(), CREAM),
            Phase::RoundOver(_) => (ctx.strings.tr("rotten.round_over").to_string(), CREAM),
            Phase::Racing => (ctx.strings.tr("rotten.rule").to_string(), FADED),
        };
        let row = board.rect(Rect::new(0.0, NOTICE_Y - 9.0, WIN_W, 18.0));
        ctx.ui.label_in_bounds_styled(&notice, row, TextAlign::Center, color, HUD_TEXT * zoom, 0.0);
    }

    /// A number in the plain font, whatever the language's own.
    fn plain_number(&self, ui: &mut UIContext, number: u32, bounds: Rect, color: Color, size: f32) {
        match self.player_font.handle() {
            Some(font) => ui.label_in_bounds_with_font(&number.to_string(), bounds, TextAlign::Center, color, font, size),
            None => ui.label_in_bounds_styled(&number.to_string(), bounds, TextAlign::Center, color, size, 0.0),
        }
    }

    fn draw_rotten_result(&self, ctx: &mut GameContext, playing: &RottenMatch, result: &PartyResult) {
        let rules = &playing.rules;
        let text = |key: &str| ctx.strings.tr(key).to_string();
        let title = match rules.winners.as_deref().unwrap_or_default() {
            &[seat] => text("rotten.wins").replace("{player}", &result.label(player(seat))),
            _ => text("rotten.nobody"),
        };
        let most = match rules.most_rotten() {
            (0, _) => text("rotten.no_hits"),
            (hits, seats) => text("rotten.most").replace("{names}", &seats.iter().map(|&seat| result.label(player(seat))).collect::<Vec<_>>().join(", ")).replace("{hits}", &hits.to_string()),
        };
        let again = match ctx.touch.label(GameAction::Action1) {
            Some(button) => text("touch.again").replace("{button}", button),
            None => text("rotten.again").replace("{p1}", &ctx.players.prompt_label(PlayerId::P1, GameAction::Action1)),
        };
        let hint = text(ctx.touch.wording("over.hint", "touch.over_hint"));
        let style = self.menu_style();
        let panel = MenuPanel::new(&title, ctx.game_ui_bounds().center(), 440.0, 2 + usize::from(rules.closest_stayed_in)).scaled(ctx.touch.menu_scale());
        let closest = rules.closest_stayed_in.then(|| text("rotten.closest"));
        // Pirate's own font draws some letters of a code as others, so a line that names someone is
        // in the plain one.
        let mut y = 0.0;
        let mut begin = |ctx: &mut GameContext| y = panel.begin(ctx.ui, &style);
        match rules.winners.as_deref() {
            Some([_]) => self.player_font.draw(ctx, begin),
            _ => begin(ctx),
        }
        let mut line = |ctx: &mut GameContext| y = panel.line(ctx.ui, y, &most, &style);
        match rules.most_rotten() {
            (0, _) => line(ctx),
            _ => self.player_font.draw(ctx, line),
        }
        if let Some(closest) = &closest {
            y = panel.line(ctx.ui, y, closest, &style);
        }
        panel.line(ctx.ui, y, &again, &style);
        panel.hint(ctx.ui, &hint, &style);
    }
}

/// A placeholder egg: an off-white egg with green spots, or the puddle it leaves.
fn draw_egg(ui: &mut UIContext, at: Vec2, zoom: f32, is_splatted: bool) {
    let spot_at = |offset: Vec2| at + offset * zoom;
    if is_splatted {
        for (size, color) in [(Vec2::new(48.0, 14.0), EGG_INK), (Vec2::new(44.0, 10.0), EGG_SHELL)] {
            ui.rect_rounded(Rect::centered(spot_at(Vec2::new(0.0, 9.0)), size * zoom), color, size.y * zoom / 2.0);
        }
        ui.circle(spot_at(Vec2::new(0.0, 8.0)), 5.0 * zoom, EGG_SPOT);
        return;
    }
    for (radius, color) in [(EGG_HALF, EGG_INK), (EGG_HALF - 2.0, EGG_SHELL)] {
        ui.circle(spot_at(Vec2::new(0.0, 3.0)), radius * zoom, color);
        ui.circle(spot_at(Vec2::new(0.0, -6.0)), (radius - 4.0) * zoom, color);
    }
    for spot in [Vec2::new(-6.0, -4.0), Vec2::new(6.0, 2.0), Vec2::new(-3.0, 9.0)] {
        ui.circle(spot_at(spot), 3.0 * zoom, EGG_SPOT);
    }
}
