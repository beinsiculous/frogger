//! Menu screens: navigation and selection. Match lifecycle lives in
//! `gameplay`. Every player-facing string is a locale key resolved through
//! `ctx.strings` at draw time.

use engine_core::prelude::*;
use crate::types::*;

// Panel layouts shared by the input half (mouse hit-testing here) and the
// drawing half (`drawing.rs`) — the geometry must match or clicks land
// beside the drawn rows. Titles only affect the label, never the layout. The
// title screen's own layout is the engine's `title_layout`, shared the same way.
pub(crate) fn chaos_panel(title: &str, window_size: Vec2, menu_scale: f32) -> MenuPanel {
    MenuPanel::new(title, window_size / 2.0, 400.0, ChaosMode::ALL.len()).scaled(menu_scale)
}
pub(crate) fn achievements_panel(title: &str, window_size: Vec2) -> MenuPanel {
    // Clamp so a shrunken window can't drive the panel width negative.
    let width = (window_size.x - 120.0).max(320.0);
    MenuPanel::new(title, window_size / 2.0, width, 13)
}

/// A row on the title screen. Both halves derive from [`TITLE_ITEMS`]: the
/// input half (navigation bounds, mouse hit-testing, confirm dispatch) and
/// the drawing half (row labels) — so keyboard, mouse, and the drawn panel
/// can never disagree on row count or order.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum TitleItem {
    Single,
    Coop,
    Rotten,
    Achievements,
    Players,
    Settings,
    Language,
    Exit,
}

/// The title rows for this build. The wasm build drops the Achievements
/// row (the game page on the site shows the achievements board instead);
/// the `GameState::Achievements` screen itself stays compiled everywhere.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) const TITLE_ITEMS: &[TitleItem] = &[
    TitleItem::Single,
    TitleItem::Coop,
    TitleItem::Rotten,
    TitleItem::Achievements,
    TitleItem::Players,
    TitleItem::Settings,
    TitleItem::Language,
    TitleItem::Exit,
];
#[cfg(target_arch = "wasm32")]
pub(crate) const TITLE_ITEMS: &[TitleItem] = &[
    TitleItem::Single,
    TitleItem::Coop,
    TitleItem::Rotten,
    TitleItem::Players,
    TitleItem::Settings,
    TitleItem::Language,
    TitleItem::Exit,
];

/// Selection index of `item` on this build's title menu (0 for a row this
/// build doesn't show).
pub(crate) fn title_index(item: TitleItem) -> u8 {
    TITLE_ITEMS.iter().position(|i| *i == item).unwrap_or(0) as u8
}

/// Locale key for a chaos mode's menu label.
pub(crate) fn chaos_label_key(mode: ChaosMode) -> &'static str {
    match mode {
        ChaosMode::Normal => "chaos.normal",
        ChaosMode::Insane => "chaos.insane",
        ChaosMode::Ridiculous => "chaos.ridiculous",
        ChaosMode::Insiculous => "chaos.insiculous",
    }
}

/// Locale key for the one-line description of what each chaos mode means.
pub(crate) fn mode_hint_key(mode: ChaosMode) -> &'static str {
    match mode {
        ChaosMode::Normal => "chaos.normal.desc",
        ChaosMode::Insane => "chaos.insane.desc",
        ChaosMode::Ridiculous => "chaos.ridiculous.desc",
        ChaosMode::Insiculous => "chaos.insiculous.desc",
    }
}

/// What the shared Settings menu shows for Chicken Coop, from the title and from the pause menu.
pub(crate) fn settings_descriptor() -> SettingsDescriptor {
    SettingsDescriptor::new().with_player_count(2).with_actions([
        ActionLabel::new(GameAction::MoveUp, "settings.action.hop_up", "Hop Up"),
        ActionLabel::new(GameAction::MoveDown, "settings.action.hop_down", "Hop Down"),
        ActionLabel::new(GameAction::MoveLeft, "settings.action.hop_left", "Hop Left"),
        ActionLabel::new(GameAction::MoveRight, "settings.action.hop_right", "Hop Right"),
        ActionLabel::new(GameAction::Action1, "settings.action.play_again", "Play Again"),
    ])
}

impl FroggerGame {
    pub(crate) fn update_title_input(&mut self, ctx: &mut GameContext, selection: u8) {
        if self.settings_menu.is_open() {
            if self.settings_menu.update(ctx).locale_changed {
                crate::achievements::register_all(ctx.achievements, ctx.strings);
            }
            return;
        }
        let input = MenuInput::read_first_seats(ctx.input, CLASSIC_SEATS);
        let mouse = title_layout("", ctx.window_size, self.title_art.as_ref(), &crate::constants::TITLE_MENU, ctx.touch.menu_scale())
            .panel
            .mouse_select(ctx.input);
        let selection = mouse.hovered.unwrap_or(selection);
        let mut selection = input.navigate(selection, TITLE_ITEMS.len() as u8);
        if let Some(row) = mouse.clicked {
            selection = row;
        }
        self.state = GameState::TitleScreen { selection };

        if input.confirm || mouse.clicked.is_some() {
            // A Party Room guest steers these menus too, but the host's own preferences
            // answer to the devices on this machine only.
            let local_confirm = MenuInput::read_local_title_confirm(ctx.input) || mouse.clicked.is_some();
            match TITLE_ITEMS[selection as usize % TITLE_ITEMS.len()] {
                TitleItem::Single => {
                    self.mode = GameMode::SinglePlayer;
                    self.state = GameState::ModeSelect { selection: 0 };
                }
                TitleItem::Coop => {
                    self.mode = GameMode::TwoPlayerCoop;
                    self.state = GameState::ModeSelect { selection: 0 };
                }
                TitleItem::Rotten => {
                    self.mode = GameMode::RottenEgg;
                    self.state = GameState::ModeSelect { selection: 0 };
                }
                TitleItem::Achievements => self.state = GameState::Achievements,
                TitleItem::Players if local_confirm => {
                    self.open_players(ctx, engine_core::players_menu::Entry::Title);
                }
                TitleItem::Players => {}
                TitleItem::Settings if local_confirm => {
                    self.settings_menu.open();
                    // From this frame on, so the editor's own shortcuts never act behind it.
                    ctx.request_modal_input_capture();
                }
                TitleItem::Language if local_confirm => {
                    // Language: cycle locale, then re-register achievements
                    // so their names/descriptions pick up the new language
                    // (id-keyed insert — unlock state is untouched).
                    ctx.strings.cycle_locale();
                    ctx.settings.set_preferred_locale(Some(ctx.strings.current_locale().to_string()));
                    crate::achievements::register_all(ctx.achievements, ctx.strings);
                }
                TitleItem::Settings | TitleItem::Language => {}
                TitleItem::Exit => ctx.request_exit(),
            }
        }
    }

    pub(crate) fn update_achievements_input(&mut self, ctx: &mut GameContext) {
        let input = MenuInput::read_first_seats(ctx.input, CLASSIC_SEATS);
        // The page is one big non-selectable list: any click on it dismisses,
        // same as confirm/back.
        // Whole-window dismiss: clicks on headers/margins count too, not
        // just the row bands (the page is one big info sheet).
        let click_dismiss = achievements_panel("", ctx.window_size).clicked_inside(ctx.input);
        if input.back || input.confirm || click_dismiss {
            self.state = GameState::TitleScreen {
                selection: title_index(TitleItem::Achievements),
            };
        }
    }

    /// The window the chaos menu is laid out in: all of it, or what Rotten Egg's lobby leaves.
    pub(crate) fn chaos_menu_window(&self, ctx: &GameContext) -> Vec2 {
        match self.mode {
            GameMode::RottenEgg => window_above_party_lobby(ctx.window_size, ctx.touch.menu_scale()),
            _ => ctx.window_size,
        }
    }

    pub(crate) fn update_mode_select_input(&mut self, ctx: &mut GameContext, selection: u8) {
        let is_lobby = self.mode == GameMode::RottenEgg;
        if is_lobby {
            self.rotten.seats.update(ctx.input, ctx.players, true);
        }
        // A party's room is filling here, so one guest's early press must not start or leave it.
        let input = if is_lobby { MenuInput::read_local(ctx.input) } else { MenuInput::read_first_seats(ctx.input, CLASSIC_SEATS) };
        let mouse = chaos_panel("", self.chaos_menu_window(ctx), ctx.touch.menu_scale()).mouse_select(ctx.input);
        let count = ChaosMode::ALL.len() as u8;
        let selection = mouse.hovered.unwrap_or(selection);
        let mut selection = input.navigate(selection, count);
        if let Some(row) = mouse.clicked {
            selection = row;
        }
        self.state = GameState::ModeSelect { selection };

        if input.back {
            self.rotten.seats.forget_local_partner();
            self.state = GameState::TitleScreen { selection: 0 };
        } else if is_lobby && !self.rotten.can_start() {
            // The lobby says what it waits for.
        } else if input.confirm || mouse.clicked.is_some() {
            self.chaos_mode = ChaosMode::ALL[selection as usize];
            // Mirror the runtime selection into the engine context so any
            // code reading ctx.chaos_mode agrees with self.chaos_mode.
            ctx.chaos_mode = self.chaos_mode;
            self.start_when_players_are_ready(ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_mode_has_label_and_hint_keys_in_en() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/locales");
        let strings = Strings::load_dir(&dir);
        let en = strings.locale_keys("en").expect("en.ron loads");
        for mode in ChaosMode::ALL {
            assert!(en.contains(&chaos_label_key(mode)), "{} missing", chaos_label_key(mode));
            assert!(en.contains(&mode_hint_key(mode)), "{} missing", mode_hint_key(mode));
        }
    }
}
