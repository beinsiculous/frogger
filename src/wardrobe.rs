//! What the two birds wear: a piece on the body, one round the neck and one on the head, each its own
//! sheet laid over the bare bird. A nesting bird is a separate entity, so a later change only dresses
//! the bird still in play.
use crate::{
    constants::{CHICKEN_ROUND, CHICKEN_TALL, STARTING_LIVES},
    types::{FroggerGame, GameMode, GameState},
};
use engine_core::{
    players::{GearSlot, Outfit, Roster, Seat},
    players_menu::{matching_sheet, wear, Base, Choice, Entry, GearRules, ListedGear, ListedLayer, ListedLook, Preview, Slot, Wardrobe, WardrobeListing},
    prelude::*,
};

/// A bird and what it wears, in the order that is laid over it.
#[derive(Clone)]
pub(crate) struct Bird {
    pub(crate) spec: &'static SheetSpec,
    pub(crate) sheet: SpriteSheet,
    pub(crate) worn: WornSprites,
}

impl Bird {
    pub(crate) fn placeholder() -> Self {
        Self { spec: &CHICKEN_ROUND, sheet: SpriteSheet::placeholder(), worn: WornSprites::default() }
    }
}

/// Each bird's saved name, which its sheets are named by too, and its bare sheet.
const BIRDS: [(Choice, &SheetSpec); 2] = [
    (Choice::new("speckle", "players.look.speckle", "Speckled"), &CHICKEN_ROUND),
    (Choice::new("barred", "players.look.barred", "Barred"), &CHICKEN_TALL),
];

const GEAR: [Choice; 12] = [
    Choice::new("vest", "players.gear.vest", "Studded vest"),
    Choice::new("apron", "players.gear.apron", "Apron"),
    Choice::new("overalls", "players.gear.overalls", "Overalls"),
    Choice::new("suit", "players.gear.suit", "Suit"),
    Choice::new("chain", "players.gear.chain", "Chain"),
    Choice::new("bandana", "players.gear.bandana", "Bandana"),
    Choice::new("tie", "players.gear.tie", "Tie"),
    Choice::new("chef", "players.gear.chef", "Chef hat"),
    Choice::new("shell", "players.gear.shell", "Eggshell"),
    Choice::new("mohawk", "players.gear.mohawk", "Pink mohawk"),
    Choice::new("straw", "players.gear.straw", "Straw hat"),
    Choice::new("bowler", "players.gear.bowler", "Bowler"),
];
const SLOTS: [Slot; 3] = [
    Slot { worn_on: GearSlot::Head, name: Choice::new("head", "players.slot.head", "Hat"), gear: &["chef", "shell", "mohawk", "straw", "bowler"] },
    Slot { worn_on: GearSlot::Neck, name: Choice::new("neck", "players.slot.neck", "Neckwear"), gear: &["chain", "bandana", "tie"] },
    Slot { worn_on: GearSlot::Body, name: Choice::new("body", "players.slot.body", "Clothes"), gear: &["vest", "apron", "overalls", "suit"] },
];
const RULES: GearRules = GearRules { slots: &SLOTS, clashes: &[] };
/// What a bird has round its neck and on its head until a player picks something else.
const STUDS: &str = "studs";
const CREST: &str = "crest";

const POSES: [Choice; 5] = [
    Choice::new("idle_south", "players.pose.roost", "Roost"),
    Choice::new("jump_north", "players.pose.north", "Hop up"),
    Choice::new("jump_east", "players.pose.east", "Hop right"),
    Choice::new("jump_south", "players.pose.south", "Hop down"),
    Choice::new("jump_west", "players.pose.west", "Hop left"),
];

fn gear_path(bird: &str, piece: &str) -> String {
    format!("sprites/ai_chicken_{bird}_gear_{piece}_3d.png")
}

/// Every bird and piece, pictured at rest.
pub(crate) fn listing() -> WardrobeListing {
    let looks = BIRDS.iter().map(|(choice, spec)| {
        let layer = |piece| ListedLayer { sheet: gear_path(choice.id, piece), corner: [0, 0], dyes: Vec::new() };
        ListedLook {
            choice: *choice,
            sheet: spec.path.to_owned(),
            bare: None,
            usual: vec![(GearSlot::Neck, layer(STUDS)), (GearSlot::Head, layer(CREST))],
            gear: GEAR.iter().map(|gear| (*gear, ListedGear::Layer(layer(gear.id)))).collect(),
        }
    });
    WardrobeListing { looks: looks.collect(), cells: WardrobeListing::one_cell(POSES[0].id), rules: RULES }
}

/// The pieces `outfit` shows, innermost first.
fn pieces(outfit: &Outfit) -> impl Iterator<Item = &str> {
    let neck = outfit.piece(GearSlot::Neck).unwrap_or(STUDS);
    let head = outfit.piece(GearSlot::Head).unwrap_or(CREST);
    outfit.piece(GearSlot::Body).into_iter().chain([neck, head])
}

/// Whether the game still starts without `path`: the bare speckled bird is all it needs.
#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn optional_asset(path: &str) -> bool {
    path.starts_with("sprites/ai_chicken_")
        && (path.contains("_gear_") || path.contains("_bare_"))
        && !path.starts_with(CHICKEN_ROUND.path.trim_end_matches("png"))
}

fn matching(assets: &mut AssetManager, reference: &SpriteSheet, path: &str) -> Option<SpriteSheet> {
    match assets.load_sprite_sheet(path) {
        Ok(sheet) if matching_sheet(assets, reference, &sheet) => Some(sheet),
        Ok(_) => {
            log::warn!("Incompatible chicken sheet {path}");
            None
        }
        Err(error) => {
            log::warn!("Cannot load optional chicken sheet {path}: {error}");
            None
        }
    }
}

/// The bird `outfit` describes, or nothing if the sheet of the bird or of a chosen piece is missing.
/// Studs or a crest that are missing are left off: nobody chose them, and a bird refused for want of
/// one would take every outfit of its kind with it.
fn dressed(assets: &mut AssetManager, reference: &SpriteSheet, outfit: &Outfit) -> Option<Bird> {
    let (choice, spec) = BIRDS.iter().find(|(choice, _)| choice.id == outfit.base)?;
    let sheet = matching(assets, reference, spec.path)?;
    let worn = pieces(outfit)
        .filter_map(|piece| match matching(assets, reference, &gear_path(choice.id, piece)) {
            None if [STUDS, CREST].contains(&piece) => None,
            gear => Some(gear.map(|gear| WornSprite::new(gear.texture.id, gear.grid, spec.cell, sheet.grid, spec.cell, Vec2::ZERO))),
        })
        .collect::<Option<_>>()?;
    Some(Bird { spec, sheet, worn })
}

/// The two birds as they come. The second is the first again where the barred bird's art is missing.
pub(crate) fn plain_birds(assets: &mut AssetManager, reference: &SpriteSheet) -> [Bird; 2] {
    let [first, second] = BIRDS.map(|(choice, _)| dressed(assets, reference, &Outfit::new(choice.id, None)));
    let first = first.expect("the speckled bird");
    let second = second.unwrap_or_else(|| first.clone());
    [first, second]
}

pub(crate) fn load(ctx: &mut GameContext, reference: &SpriteSheet) -> Wardrobe<Bird> {
    let roster = if cfg!(any(test, feature = "editor")) || !ctx.settings.has_game_slot() {
        Roster::default()
    } else {
        Roster::for_player_profiles("chicken-coop")
    };
    load_for_roster(ctx, reference, roster)
}

pub(crate) fn load_for_roster(ctx: &mut GameContext, reference: &SpriteSheet, roster: Roster) -> Wardrobe<Bird> {
    let bases = BIRDS.map(|(choice, _)| Base { choice, gear: GEAR.to_vec() });
    Wardrobe::load_with_rules(roster, bases, &POSES, RULES, |outfit| dressed(ctx.assets, reference, outfit))
        .expect("the default speckled bird")
        .with_guest_base(Seat::Two, BIRDS[1].0)
        .with_codes()
}

/// The part of his cell a resting bird and his tallest hat stay within.
const BIRD_IN_CELL: Rect = Rect { x: 8.0, y: 5.0, width: 32.0, height: 39.0 };

pub(crate) fn preview(ui: &mut UIContext, preview: Preview<'_>, bird: &Bird) {
    preview.close_up(ui, BIRD_IN_CELL, bird.spec.cell).draw_dressed(ui, &bird.sheet, &bird.worn, preview.pose.id, bird.spec.cell);
}

/// Put `bird` and all it wears on a sprite that shows another, without touching the clip it is in.
pub(crate) fn dress(world: &mut World, entity: EntityId, bird: &Bird, offset: Vec2) {
    if let Some(sprite) = world.get_mut::<Sprite>(entity) {
        wear(sprite, &bird.sheet);
        sprite.offset = offset;
    }
    world.add_component(&entity, bird.worn.clone()).ok();
}

impl FroggerGame {
    pub(crate) fn human_seats(&self) -> [bool; 2] {
        match self.mode {
            GameMode::RottenEgg => self.rotten.seats.local_humans(),
            _ => [true, self.mode == GameMode::TwoPlayerCoop],
        }
    }

    pub(crate) fn open_players(&mut self, ctx: &mut GameContext, entry: Entry) {
        if let Some(players) = &mut self.wardrobe {
            players.open(ctx, entry);
        }
    }

    /// Start the chosen mode, first asking whoever is at this machine and has no code or color yet.
    pub(crate) fn start_when_players_are_ready(&mut self, ctx: &mut GameContext) {
        let humans = self.human_seats();
        if self.wardrobe.as_mut().is_none_or(|players| players.ready_to_play(ctx, humans)) {
            self.start_game(ctx);
        }
    }

    /// Seat the players of the match that is starting, as their own birds.
    pub(crate) fn seat_players(&mut self, ctx: &mut GameContext) {
        let humans = self.human_seats();
        if let Some(players) = &mut self.wardrobe {
            players.begin_match(ctx, humans);
            for (index, bird) in self.sheets.chickens.iter_mut().enumerate() {
                bird.clone_from(players.equipped(index));
            }
        }
    }

    pub(crate) fn update_players(&mut self, ctx: &mut GameContext) -> bool {
        let local = self.human_seats();
        let Some(players) = &mut self.wardrobe else {
            return false;
        };
        let update = players.update(ctx, local);
        if update.refresh {
            for (index, bird) in self.sheets.chickens.iter_mut().enumerate() {
                bird.clone_from(players.equipped(index));
                let icons = self.life_icons.chunks(STARTING_LIVES as usize).nth(index).unwrap_or_default();
                let actor = self.chickens.get(index).and_then(|chicken| chicken.entity);
                for &entity in icons.iter().chain(&actor) {
                    // The two builds have different centers in the same cell.
                    let offset = if Some(entity) == actor { bird.spec.sprite_offset() } else { Vec2::ZERO };
                    dress(ctx.world, entity, bird, offset);
                }
            }
            self.show_rotten(ctx);
        }
        if update.begin {
            self.start_game(ctx);
        }
        // The match waits while someone changes, but the room does not: whoever leaves now has left.
        if update.consumed && self.state == GameState::Rotten {
            self.rotten.seats.update(ctx.input, ctx.players, false);
        }
        update.consumed
    }
}

#[test]
fn every_piece_has_a_slot_a_name_and_the_same_hops_on_both_birds() {
    use crate::test_support::sidecar;
    let reference = sidecar(&CHICKEN_ROUND);
    // Every other sheet is measured against this one, so this one is measured against the picture.
    let (width, height) = image::image_dimensions(crate::test_support::asset_base().join(CHICKEN_ROUND.path)).unwrap();
    let cell = CHICKEN_ROUND.cell;
    assert_eq!(reference.sheet.grid, SheetGrid::from_cell_size(width, height, cell.x as u32, cell.y as u32));
    assert!(!optional_asset(CHICKEN_ROUND.path) && !optional_asset("sprites/ai_chicken_coop_title_480x288.png"));
    for (bird, bare) in BIRDS {
        for piece in GEAR.iter().map(|gear| gear.id).chain([STUDS, CREST]) {
            let path = gear_path(bird.id, piece);
            let gear = sidecar(&SheetSpec { path: path.clone().leak(), ..*bare });
            assert_eq!((&gear.sheet.grid, &gear.sheet.clips), (&reference.sheet.grid, &reference.sheet.clips), "{path}");
            assert_eq!(gear.filter, reference.filter);
            assert!(optional_asset(&path) && optional_asset(&path.replace(".png", ".sheet.ron")), "{path}");
        }
    }
    for pose in POSES {
        assert!(reference.sheet.clips.iter().any(|(name, _)| name == pose.id));
    }
    for gear in GEAR {
        assert_eq!(SLOTS.iter().filter(|slot| slot.gear.contains(&gear.id)).count(), 1, "{}", gear.id);
    }
}

#[test]
fn a_bird_keeps_its_crest_and_studs_until_something_takes_their_place() {
    let bird = || Outfit::new("speckle", None);
    let shown = |outfit: Outfit| pieces(&outfit).map(str::to_owned).collect::<Vec<_>>();
    assert_eq!(shown(bird()), ["studs", "crest"]);
    assert_eq!(shown(bird().with(GearSlot::Body, Some("suit"))), ["suit", "studs", "crest"]);
    let all = bird().with(GearSlot::Head, Some("bowler")).with(GearSlot::Body, Some("suit")).with(GearSlot::Neck, Some("tie"));
    assert_eq!(shown(all), ["suit", "tie", "bowler"]);
}
