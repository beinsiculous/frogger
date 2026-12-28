//! UI text and HUD: menus, the top score band, the bottom timer band, and
//! the game-over overlay. Every player-facing string goes through
//! `ctx.strings.tr(...)` (en + pirate locales; the title's Language item
//! cycles). World rendering is sprites + the board tilemap (drawn by the
//! engine's default render path).

use engine_core::prelude::*;

use crate::achievements::DISPLAY_SECTIONS;
use crate::gameplay::rules::attempt_timer;
use crate::hud;
use crate::menu::{
    achievements_panel, chaos_label_key, chaos_panel, mode_hint_key, TitleItem, TITLE_ITEMS,
};
use crate::types::*;

/// The localized line under `key` with both players' `Action1` keys, as now bound, in it.
fn action_prompt(ctx: &GameContext, players: &InputSettings, key: &str) -> String {
    ctx.strings
        .tr(key)
        .replace("{p1}", &players.prompt_label(PlayerId::P1, GameAction::Action1))
        .replace("{p2}", &players.prompt_label(PlayerId::P2, GameAction::Action1))
}

impl FroggerGame {
    pub(crate) fn menu_style(&self) -> MenuStyle {
        MenuStyle::from_theme(&ChaosTheme::for_mode(self.chaos_mode))
    }

    pub(crate) fn draw_ui(&self, ctx: &mut GameContext) {
        if let Some(players) = self.wardrobe.as_ref().filter(|players| players.is_open()) {
            players.draw(ctx, crate::wardrobe::preview);
        } else {
            self.draw_current_screen(ctx);
        }
        #[cfg(not(feature = "editor"))]
        {
            use engine_core::players_menu::{route_page_tab, TabUse};
            let controls = match self.state {
                GameState::Playing | GameState::GameOver => {
                    TabUse::Actions(&[PlayerId::P1, PlayerId::P2])
                }
                GameState::Rotten => TabUse::Actions(self.rotten.seats.local_players()),
                GameState::ModeSelect { .. } if self.mode == GameMode::RottenEgg => {
                    self.rotten.seats.lobby_tab_use(ctx.players)
                }
                _ => TabUse::Menu,
            };
            route_page_tab(ctx, &self.settings_menu, &self.pause, controls);
        }
    }

    fn draw_current_screen(&self, ctx: &mut GameContext) {
        match &self.state {
            GameState::TitleScreen { selection } => self.draw_title(ctx, *selection),
            GameState::ModeSelect { selection } => self.draw_mode_select(ctx, *selection),
            GameState::Achievements => self.draw_achievements(ctx),
            GameState::Rotten => self.draw_rotten(ctx),
            _ => self.draw_gameplay(ctx),
        }
    }

    fn draw_title(&self, ctx: &mut GameContext, selection: u8) {
        let style = self.menu_style();
        let strings = &ctx.strings;
        let title = strings.tr("title.window").to_string();
        // Rows come from the same TITLE_ITEMS list the input half hit-tests
        // against, so the drawn panel and the click geometry always agree.
        let items: Vec<String> = TITLE_ITEMS
            .iter()
            .map(|item| match item {
                TitleItem::Single => strings.tr("title.single").to_string(),
                TitleItem::Coop => strings.tr("title.coop").to_string(),
                TitleItem::Rotten => strings.tr("title.rotten").to_string(),
                TitleItem::Achievements => strings.tr("title.achievements").to_string(),
                TitleItem::Players => strings.tr("players.title").to_string(),
                TitleItem::Settings => strings.tr("title.settings").to_string(),
                TitleItem::Language => format!(
                    "{}: {}",
                    strings.tr("title.language"),
                    strings.current_display_name()
                ),
                TitleItem::Exit => strings.tr("title.exit").to_string(),
            })
            .collect();
        let hint = strings.tr("title.hint").to_string();
        let hop_keys = |player: PlayerId| {
            [GameAction::MoveUp, GameAction::MoveLeft, GameAction::MoveDown, GameAction::MoveRight]
                .map(|action| ctx.players.prompt_label(player, action))
                .join("/")
        };
        let controls = strings
            .tr("title.controls")
            .replace("{p1}", &hop_keys(PlayerId::P1))
            .replace("{p2}", &hop_keys(PlayerId::P2));
        let tagline = strings.tr("title.tagline").to_string();

        let layout = title_layout(&title, ctx.window_size, self.title_art.as_ref(), &crate::constants::TITLE_MENU, ctx.touch.menu_scale());
        draw_title_art(ctx.ui, ctx.window_size, &layout, self.title_art.as_ref());
        let panel = layout.panel;
        let mut y = panel.begin(ctx.ui, &style);
        for (i, item) in items.iter().enumerate() {
            y = panel.item(ctx.ui, y, item, i as u8 == selection, &style);
        }
        panel.hint(ctx.ui, ctx.touch.wording(&hint, ""), &style);

        let rect = panel.panel_rect();
        let cx = ctx.window_size.x / 2.0;
        if !ctx.touch.is_shown() {
            ctx.ui.label_centered(&controls, Vec2::new(cx, rect.y + rect.height + 24.0));
            ctx.ui.label_centered(&tagline, Vec2::new(cx, rect.y + rect.height + 48.0));
        }
        if self.settings_menu.is_open() {
            self.settings_menu.draw_in_context(ctx, &style);
        }
    }

    fn draw_mode_select(&self, ctx: &mut GameContext, selection: u8) {
        let style = self.menu_style();
        let title = ctx.strings.tr("chaos.window").to_string();
        let labels: Vec<String> = ChaosMode::ALL
            .iter()
            .map(|&m| ctx.strings.tr(chaos_label_key(m)).to_string())
            .collect();
        let hint_mode = ChaosMode::ALL[selection as usize % ChaosMode::ALL.len()];
        let hint = ctx.strings.tr(mode_hint_key(hint_mode)).to_string();

        let panel = chaos_panel(&title, self.chaos_menu_window(ctx), ctx.touch.menu_scale());
        let mut y = panel.begin(ctx.ui, &style);
        for (i, &mode) in ChaosMode::ALL.iter().enumerate() {
            let c = ChaosTheme::for_mode(mode).banner_color;
            y = panel.item_colored(ctx.ui, y, &labels[i], c, i as u8 == selection, &style);
        }
        panel.hint(ctx.ui, &hint, &style);
        if self.mode == GameMode::RottenEgg {
            self.draw_rotten_lobby(ctx);
        }
    }

    fn draw_achievements(&self, ctx: &mut GameContext) {
        let style = self.menu_style();
        let cx = ctx.window_size.x / 2.0;
        let total = ctx.achievements.total();
        let unlocked = ctx.achievements.unlocked_count();
        let window_title = ctx.strings.tr("ach.window").to_string();
        let unlocked_word = ctx.strings.tr("ach.unlocked").to_string();
        let hint = ctx.strings.tr(ctx.touch.wording("ach.hint", "touch.back")).to_string();

        let panel = achievements_panel(&window_title, ctx.window_size);
        let first_y = panel.begin(ctx.ui, &style);
        let rect = panel.panel_rect();
        ctx.ui.label_centered(
            &format!("{unlocked} / {total} {unlocked_word}"),
            Vec2::new(cx, first_y - 8.0),
        );

        let left = rect.x + 28.0;
        let mut y = first_y + 18.0;

        let locked_color = Color::new(0.45, 0.45, 0.5, 1.0);
        let unlocked_color = Color::new(1.0, 0.85, 0.25, 1.0);
        let desc_color = Color::new(0.75, 0.75, 0.8, 1.0);
        let header_color = Color::new(0.6, 0.75, 1.0, 1.0);

        for (section_key, ids) in DISPLAY_SECTIONS {
            let section = ctx.strings.tr(section_key).to_string();
            ctx.ui.label_styled(&section, Vec2::new(left, y), header_color, 16.0);
            y += 22.0;
            for id in *ids {
                let is_unlocked = ctx.achievements.is_unlocked(id);
                let Some(ach) = ctx.achievements.get(id) else { continue };

                let (marker, name_color) = if is_unlocked {
                    ("[X]", unlocked_color)
                } else {
                    ("[ ]", locked_color)
                };

                let name_line = format!("{marker} {}", ach.name);
                let desc = ach.description.clone();
                ctx.ui.label_styled(&name_line, Vec2::new(left + 8.0, y), name_color, 14.0);
                ctx.ui.label_styled(&desc, Vec2::new(left + 52.0, y + 16.0), desc_color, 12.0);
                y += 36.0;
            }
            y += 6.0;
        }

        panel.hint(ctx.ui, &hint, &style);
    }

    fn draw_gameplay(&self, ctx: &mut GameContext) {
        let cx = ctx.window_size.x / 2.0;
        let cy = ctx.window_size.y / 2.0;

        let board = hud::Board::projected(&ctx.game_ui_camera());
        self.draw_hud(ctx, board);
        self.draw_timer_bars(ctx, board);
        self.player_font.draw(ctx, |ctx| self.draw_players(ctx, board));

        let theme = ChaosTheme::for_mode(self.chaos_mode);
        if let Some(banner) = theme.banner_text {
            let color = Color::new(
                theme.banner_color.x, theme.banner_color.y, theme.banner_color.z, theme.banner_color.w,
            );
            let banner_size = ctx.touch.hud_font_size(14.0, 12.0) * board.zoom;
            ctx.ui
                .label_centered_styled(banner, board.chaos_banner(), color, banner_size);
        }

        if self.state == GameState::GameOver {
            let style = self.menu_style();
            let title = ctx.strings.tr("over.window").to_string();
            let players = ctx.players.for_match(self.mode == GameMode::SinglePlayer);
            let again = match ctx.touch.label(GameAction::Action1) {
                Some(button) => ctx.strings.tr("touch.again").replace("{button}", button),
                None => action_prompt(ctx, &players, "over.again"),
            };
            let hint = ctx.strings.tr(ctx.touch.wording("over.hint", "touch.over_hint")).to_string();
            let score_line = self.final_score_line(ctx);
            let panel = MenuPanel::new(&title, Vec2::new(cx, cy), 400.0, 2).scaled(ctx.touch.menu_scale());
            let mut y = panel.begin(ctx.ui, &style);
            y = panel.line(ctx.ui, y, &score_line, &style);
            panel.line(ctx.ui, y, &again, &style);
            panel.hint(ctx.ui, &hint, &style);
        }

        if self.pause.is_active() {
            self.draw_pause(ctx);
        }
    }

    pub(crate) fn draw_pause(&self, ctx: &mut GameContext) {
        let style = self.menu_style();
        let text = |key: &str| ctx.strings.tr(key).to_string();
        let title = text("pause.title");
        let items = ["pause.resume", "pause.restart", "pause.quit_title", "pause.exit_game"].map(text);
        let hint = text("pause.hint");
        let labels = PauseMenuLabels {
            title: &title,
            items: items.each_ref().map(String::as_str),
            hint: &hint,
        };
        self.pause.draw_labeled_with_settings(ctx, &style, &labels);
    }

    /// Top band: pooled score left, round + nests center. The nests rise into
    /// this band, so its first text row is the only one clear of their roofs.
    /// The lives are world sprites now, down in the bottom band.
    fn draw_hud(&self, ctx: &mut GameContext, board: hud::Board) {
        let score_word = ctx.strings.tr("hud.score").to_string();
        let round_word = ctx.strings.tr("hud.round").to_string();
        let homes_word = ctx.strings.tr("hud.homes").to_string();
        let color = ctx.ui.theme().text.color;
        let base_size = ctx.ui.theme().text.font_size;
        let size = ctx.touch.hud_font_size(base_size, 12.0) * board.zoom;
        let baseline_drop = ((size - base_size * board.zoom) * 0.7).max(0.0);
        ctx.ui.label_styled(
            &format!("{score_word} {}", self.score),
            board.score() + Vec2::new(0.0, baseline_drop),
            color,
            size,
        );
        ctx.ui.label_centered_styled(
            &format!(
                "{round_word} {}  -  {homes_word} {}/5",
                self.round,
                self.homes.iter().filter(|&&h| h).count()
            ),
            board.round_line() + Vec2::new(0.0, baseline_drop),
            color,
            size,
        );
        if self.state == GameState::Playing && !ctx.touch.is_shown() {
            let pause_hint = ctx.strings.tr("hud.pause_hint").to_string();
            ctx.ui.label_styled(
                &pause_hint,
                board.pause_hint(),
                Color::new(0.6, 0.6, 0.65, 1.0),
                12.0 * board.zoom,
            );
        }
    }

    /// Bottom band: one attempt-timer bar per chicken (P1 left, P2 right),
    /// with that player's birds standing behind it. Every position comes
    /// from `hud`, so the bars stay on the board however the window is sized.
    fn draw_timer_bars(&self, ctx: &mut GameContext, board: hud::Board) {
        let full = attempt_timer(self.chaos_mode);
        let count = self.chickens.len().max(1);
        let player_words = [
            ctx.strings.tr("hud.p1").to_string(),
            ctx.strings.tr("hud.p2").to_string(),
        ];

        for (i, chicken) in self.chickens.iter().enumerate() {
            let bar = board.timer_bar(i, count);
            let frac = (chicken.timer / full).clamp(0.0, 1.0);
            let color = if chicken.retired {
                Color::new(0.3, 0.3, 0.35, 1.0)
            } else if frac < 0.25 {
                Color::new(1.0, 0.3, 0.25, 1.0)
            } else {
                Color::new(0.4, 0.95, 0.5, 1.0)
            };
            // Solid, so that the birds of the life row stay behind it as it empties.
            ctx.ui.rect(bar, crate::constants::TIMER_TRACK);
            ctx.ui.rect_border(
                bar,
                Color::new(0.5, 0.5, 0.55, 1.0),
                board.zoom,
                2.0 * board.zoom,
            );
            if !chicken.retired && frac > 0.0 {
                let inner = bar.expand(-2.0 * board.zoom);
                ctx.ui.rect(
                    Rect::new(inner.x, inner.y, inner.width * frac, inner.height),
                    color,
                );
            }
            ctx.ui.label_styled(
                &player_words[i.min(1)],
                board.timer_label(i, count),
                Color::new(0.7, 0.7, 0.75, 1.0),
                12.0 * board.zoom,
            );
        }
    }

    fn final_score_line(&self, ctx: &GameContext) -> String {
        format!(
            "{} {}  -  {} {}  -  {} {}",
            ctx.strings.tr("over.score"), self.score,
            ctx.strings.tr("over.round"), self.round,
            ctx.strings.tr("over.homes"), self.total_homes,
        )
    }
}
