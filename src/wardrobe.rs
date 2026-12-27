//! Match a bird with the head on its life counter. A nesting bird gets a
//! separate sprite, so a later change only dresses the bird still in play.
use crate::{
    constants::{CHICKEN_ROUND, CHICKEN_TALL, STARTING_LIVES},
    types::{FroggerGame, GameMode},
};
use engine_core::{
    players::{Roster, Seat},
    players_menu::{wear, Choice, Entry, Preview, SheetLook, Wardrobe},
    prelude::*,
};

pub(crate) struct Plumage {
    pub(crate) spec: SheetSpec,
    pub(crate) icon: &'static str,
}

const CHEF: Choice = Choice::new("chef", "players.gear.chef", "Chef hat");
const SHELL: Choice = Choice::new("shell", "players.gear.shell", "Eggshell");

const SPECKLED: [Plumage; 3] = [
    Plumage {
        spec: CHICKEN_ROUND,
        icon: "round",
    },
    Plumage {
        spec: SheetSpec {
            path: "sprites/ai_chicken_speckle_chef_overhead_3d.png",
            ..CHICKEN_ROUND
        },
        icon: "round_chef",
    },
    Plumage {
        spec: SheetSpec {
            path: "sprites/ai_chicken_speckle_shell_overhead_3d.png",
            ..CHICKEN_ROUND
        },
        icon: "round_shell",
    },
];
const BARRED: [Plumage; 3] = [
    Plumage {
        spec: CHICKEN_TALL,
        icon: "tall",
    },
    Plumage {
        spec: SheetSpec {
            path: "sprites/ai_chicken_barred_chef_overhead_3d.png",
            ..CHICKEN_TALL
        },
        icon: "tall_chef",
    },
    Plumage {
        spec: SheetSpec {
            path: "sprites/ai_chicken_barred_shell_overhead_3d.png",
            ..CHICKEN_TALL
        },
        icon: "tall_shell",
    },
];

const BIRDS: [SheetLook; 2] = [
    SheetLook {
        choice: Choice::new("speckle", "players.look.speckle", "Speckled"),
        bare: SPECKLED[0].spec,
        gear: &[(CHEF, SPECKLED[1].spec), (SHELL, SPECKLED[2].spec)],
    },
    SheetLook {
        choice: Choice::new("barred", "players.look.barred", "Barred"),
        bare: BARRED[0].spec,
        gear: &[(CHEF, BARRED[1].spec), (SHELL, BARRED[2].spec)],
    },
];

const POSES: [Choice; 5] = [
    Choice::new("idle_south", "players.pose.roost", "Roost"),
    Choice::new("jump_north", "players.pose.north", "Hop up"),
    Choice::new("jump_east", "players.pose.east", "Hop right"),
    Choice::new("jump_south", "players.pose.south", "Hop down"),
    Choice::new("jump_west", "players.pose.west", "Hop left"),
];

pub(crate) fn plumage(sheet: &SpriteSheet) -> &'static Plumage {
    SPECKLED
        .iter()
        .chain(&BARRED)
        .find(|bird| bird.spec.path == sheet.path)
        .unwrap_or(&SPECKLED[0])
}

#[cfg(any(test, target_arch = "wasm32"))]
pub(crate) fn optional_asset(path: &str) -> bool {
    SheetLook::optional_asset(&BIRDS, path)
}

pub(crate) fn load(ctx: &mut GameContext, fallback: &SpriteSheet) -> Wardrobe<SpriteSheet> {
    let roster = if cfg!(any(test, feature = "editor")) || !ctx.settings.has_game_slot() {
        Roster::default()
    } else {
        Roster::for_game("chicken-coop")
    };
    load_for_roster(ctx, fallback, roster)
}

pub(crate) fn load_for_roster(
    ctx: &mut GameContext,
    fallback: &SpriteSheet,
    roster: Roster,
) -> Wardrobe<SpriteSheet> {
    Wardrobe::load_sheets(roster, ctx.assets, fallback, &BIRDS, &POSES)
        .expect("the default speckled bird")
        .with_guest_base(Seat::Two, BIRDS[1].choice)
}

pub(crate) fn preview(ui: &mut UIContext, preview: Preview<'_>, sheet: &SpriteSheet) {
    preview.draw(ui, sheet, preview.pose.id, CHICKEN_ROUND.cell);
}

impl FroggerGame {
    pub(crate) fn human_seats(&self) -> [bool; 2] {
        [true, self.mode == GameMode::TwoPlayerCoop]
    }

    pub(crate) fn open_players(&mut self, ctx: &mut GameContext, entry: Entry) {
        if let Some(players) = &mut self.wardrobe {
            players.open(ctx, entry);
        }
    }

    pub(crate) fn update_players(&mut self, ctx: &mut GameContext) -> bool {
        let local = self.human_seats();
        let Some(players) = &mut self.wardrobe else {
            return false;
        };
        let update = players.update(ctx, local);
        if update.refresh {
            for (index, sheet) in self.sheets.chickens.iter_mut().enumerate() {
                sheet.clone_from(players.equipped(index));
                let outfit = plumage(sheet);
                if let Some(entity) = self.chickens.get(index).and_then(|bird| bird.entity) {
                    if let Some(sprite) = ctx.world.get_mut::<Sprite>(entity) {
                        wear(sprite, sheet);
                        // The two builds have different centers in the same cell.
                        sprite.offset = outfit.spec.sprite_offset();
                    }
                }
                if let Some(icons) = self.life_icons.chunks(STARTING_LIVES as usize).nth(index) {
                    for &icon in icons {
                        if let Some(animation) = ctx.world.get_mut::<SpriteAnimation>(icon) {
                            let _ = animation.play(outfit.icon);
                        }
                    }
                }
            }
        }
        update.consumed
    }
}

#[test]
fn each_costume_has_the_same_hops_and_a_matching_life_icon() {
    use crate::{constants::LIFE_ICON, test_support::sidecar};
    let reference = sidecar(&CHICKEN_ROUND);
    let icons = sidecar(&LIFE_ICON);
    assert!(!optional_asset(LIFE_ICON.path));
    let names = [
        "round",
        "tall",
        "round_chef",
        "tall_chef",
        "round_shell",
        "tall_shell",
    ];
    assert_eq!(icons.sheet.clips.len(), names.len());
    for (frame, expected) in names.into_iter().enumerate() {
        let (_, clip) = icons
            .sheet
            .clips
            .iter()
            .find(|(name, _)| name == expected)
            .unwrap();
        assert_eq!(clip.frame_indices.as_slice(), [frame as u32], "{expected}");
    }
    for bird in SPECKLED.iter().chain(&BARRED) {
        let spec = &bird.spec;
        let candidate = sidecar(spec);
        assert_eq!(reference.sheet.grid, candidate.sheet.grid);
        assert_eq!(reference.sheet.clips, candidate.sheet.clips);
        assert_eq!(reference.filter, candidate.filter);
        assert!(icons.sheet.clips.iter().any(|(name, _)| name == bird.icon));
        let optional = spec.path != CHICKEN_ROUND.path;
        assert_eq!(optional_asset(spec.path), optional);
        assert_eq!(
            optional_asset(&spec.path.replace(".png", ".sheet.ron")),
            optional
        );
        for pose in POSES {
            assert!(candidate
                .sheet
                .clips
                .iter()
                .any(|(name, _)| name == pose.id));
        }
    }
}
