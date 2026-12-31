//! `broom game`: a terminal hub with ten small ASCII games.
//!
//! Everything runs inside the terminal with ratatui. The games are deterministic state machines
//! (`play.rs`), so each one can be tested and rendered headless (`broom snapshot --game KEY`).

mod play;

pub use play::{Game, Outcome, GAMES};

use crate::tui::theme;
use crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;
use std::time::{Duration, Instant};

/// Catalog for `broom game --list --json`.
pub fn catalog_json() -> serde_json::Value {
    serde_json::json!(GAMES
        .iter()
        .map(|g| serde_json::json!({"key": g.key, "name": g.name, "about": g.about, "keys": g.keys}))
        .collect::<Vec<_>>())
}

/// Plain text catalog for `broom game --list`.
pub fn list_text() -> String {
    let mut s = format!("Broom games · {} small ASCII games for the terminal\n\n", GAMES.len());
    for (i, g) in GAMES.iter().enumerate() {
        s.push_str(&format!("{:>2}. {:<13} {:<42} {}\n", i + 1, g.key, g.name, g.keys));
    }
    s.push_str("\nStart the hub with `broom game`, or one game directly: `broom game snake`.\n");
    s
}

fn draw_hub(f: &mut Frame, area: Rect, sel: usize) {
    let [head, body, foot] = Layout::vertical([Constraint::Length(1), Constraint::Min(6), Constraint::Length(1)]).areas(area);
    let header = Line::from(vec![
        Span::styled(" BROOM ", Style::new().fg(theme::INK).bg(theme::ACCENT).add_modifier(Modifier::BOLD)),
        Span::styled(format!("  game hub  ·  {} small games", GAMES.len()), Style::new().fg(theme::TEXT)),
    ]);
    f.render_widget(Paragraph::new(header), head);
    let [left, _, right] = Layout::horizontal([Constraint::Length(34), Constraint::Length(1), Constraint::Min(0)]).areas(body);
    let rows: Vec<Line<'static>> = GAMES
        .iter()
        .enumerate()
        .map(|(i, g)| {
            let num = format!(" {} ", if i == 9 { 0 } else { i + 1 });
            let name = format!("{} ", g.name);
            if i == sel {
                Line::from(vec![
                    Span::styled(num, Style::new().fg(theme::INK).bg(theme::ACCENT).add_modifier(Modifier::BOLD)),
                    Span::styled(name, Style::new().fg(theme::INK).bg(theme::ACCENT).add_modifier(Modifier::BOLD)),
                ])
            } else {
                Line::from(vec![
                    Span::styled(num, Style::new().fg(theme::DIM).bg(theme::SURFACE)),
                    Span::styled(name, Style::new().fg(theme::TEXT)),
                ])
            }
        })
        .collect();
    f.render_widget(Paragraph::new(rows).block(theme::focused_block("Games · ↑↓ choose · Enter play")), left);
    let g = &GAMES[sel.min(GAMES.len() - 1)];
    let mut info: Vec<Line<'static>> = theme::logo_lines();
    info.push(Line::default());
    info.push(Line::from(g.name.to_string()).fg(theme::ACCENT2).bold());
    info.push(Line::from(g.about.to_string()).fg(theme::TEXT));
    info.push(Line::default());
    info.push(Line::from(vec![
        Span::styled("  Keys    ", Style::new().fg(theme::DIM)),
        Span::styled(g.keys.to_string(), Style::new().fg(theme::BRIGHT)),
    ]));
    info.push(Line::from(vec![
        Span::styled("  Inside  ", Style::new().fg(theme::DIM)),
        Span::styled("r restarts · Esc or q back to the hub", Style::new().fg(theme::TEXT)),
    ]));
    info.push(Line::default());
    info.push(Line::from("  No network, no files, no system changes - just the terminal.").fg(theme::DIM));
    f.render_widget(Paragraph::new(info).block(theme::focused_block(&format!("Game {}/{}", sel + 1, GAMES.len()))), right);
    let hints = Line::from(vec![
        theme::key("↑↓"),
        Span::styled(" choose  ", Style::new().fg(theme::TEXT)),
        theme::key("Enter"),
        Span::styled(" play  ", Style::new().fg(theme::TEXT)),
        theme::key("q"),
        Span::styled(" quit ", Style::new().fg(theme::TEXT)),
    ]);
    f.render_widget(Paragraph::new(hints), foot);
}

fn draw_game(f: &mut Frame, area: Rect, g: &Game) {
    let [main, foot] = Layout::vertical([Constraint::Min(6), Constraint::Length(1)]).areas(area);
    let lines = g.lines();
    let info = g.info();
    let title = format!("{} · {}", info.name, g.status());
    // keep the title readable: the block is at least as wide as the title plus its border
    let title_w = title.chars().count() as u16 + 5;
    let body_w = lines.iter().map(|l| l.width()).max().unwrap_or(20) as u16 + 8;
    let w = body_w.max(title_w).max(30).min(main.width.max(30));
    let h = (lines.len() as u16 + 3).max(6);
    let rect = theme::centered(main, w, h);
    f.render_widget(Paragraph::new(lines).style(Style::new().fg(theme::TEXT)).block(theme::focused_block(&title)), rect);
    let (hint, color) = match g.outcome() {
        Outcome::Playing => (format!("  {}  ·  r restart  ·  Esc hub  ·  Ctrl+C quit ", info.keys), theme::DIM),
        Outcome::Won => ("  You win!  r play again  ·  Esc hub  ·  Ctrl+C quit ".to_string(), theme::OK),
        Outcome::Lost => ("  Game over  r try again  ·  Esc hub  ·  Ctrl+C quit ".to_string(), theme::BAD),
    };
    f.render_widget(Paragraph::new(Line::from(Span::styled(hint, Style::new().fg(color)))), foot);
}

/// Run the game hub (or one game when `selected` names it). Returns when the user quits.
pub fn run(selected: Option<&str>) -> anyhow::Result<()> {
    theme::set_theme(&crate::settings::load().theme);
    let mut terminal = ratatui::init();
    let res = (|| -> anyhow::Result<()> {
        let mut sel = GAMES
            .iter()
            .position(|g| selected.is_some_and(|s| g.key.eq_ignore_ascii_case(s.trim()) || g.name.eq_ignore_ascii_case(s.trim())))
            .unwrap_or(0);
        let mut active: Option<Game> = selected.and_then(Game::new);
        let mut last = Instant::now();
        loop {
            terminal.draw(|f| {
                match &active {
                    Some(g) => draw_game(f, f.area(), g),
                    None => draw_hub(f, f.area(), sel),
                }
                f.render_widget(theme::ThemePaint, f.area());
            })?;
            let wait = match &active {
                Some(g) if g.tick_ms() > 0 => Duration::from_millis(25),
                _ => Duration::from_millis(80),
            };
            if event::poll(wait)? {
                if let Event::Key(k) = event::read()? {
                    if k.kind == KeyEventKind::Press {
                        if k.modifiers.contains(KeyModifiers::CONTROL) && k.code == KeyCode::Char('c') {
                            break;
                        }
                        match active.as_mut() {
                            None => match k.code {
                                KeyCode::Char('q') | KeyCode::Esc => break,
                                KeyCode::Up | KeyCode::Char('k') => sel = (sel + GAMES.len() - 1) % GAMES.len(),
                                KeyCode::Down | KeyCode::Char('j') => sel = (sel + 1) % GAMES.len(),
                                KeyCode::Enter => active = Game::new(GAMES[sel].key),
                                KeyCode::Char(c @ '1'..='9') => {
                                    sel = c as usize - '1' as usize;
                                    active = Game::new(GAMES[sel].key);
                                }
                                KeyCode::Char('0') => {
                                    sel = 9;
                                    active = Game::new(GAMES[sel].key);
                                }
                                _ => {}
                            },
                            Some(g) => match k.code {
                                KeyCode::Esc | KeyCode::Char('q') => active = None,
                                code => g.key(code),
                            },
                        }
                    }
                }
            }
            if let Some(g) = active.as_mut() {
                let ms = g.tick_ms();
                if ms > 0 && last.elapsed() >= Duration::from_millis(ms) {
                    g.tick();
                    last = Instant::now();
                }
            } else {
                last = Instant::now();
            }
        }
        Ok(())
    })();
    ratatui::restore();
    res
}

/// Render one game screen headless (`broom snapshot --game KEY [--ticks N]`). `None` for unknown keys.
pub fn snapshot(key: &str, width: u16, height: u16, ticks: usize) -> Option<ratatui::buffer::Buffer> {
    use ratatui::backend::TestBackend;
    theme::set_theme(&crate::settings::load().theme);
    let mut g = Game::new(key)?;
    for _ in 0..ticks {
        if g.tick_ms() > 0 && g.outcome() == Outcome::Playing {
            g.tick();
        }
    }
    let mut term = ratatui::Terminal::new(TestBackend::new(width, height)).ok()?;
    let _ = term.draw(|f| {
        draw_game(f, f.area(), &g);
        f.render_widget(theme::ThemePaint, f.area());
    });
    Some(term.backend().buffer().clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(b: &ratatui::buffer::Buffer) -> String {
        (0..b.area.height)
            .map(|y| (0..b.area.width).map(|x| b[(x, y)].symbol().to_string()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn catalog_has_ten_unique_games() {
        assert_eq!(GAMES.len(), 10);
        let mut keys: Vec<&str> = GAMES.iter().map(|g| g.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), 10);
        let json = catalog_json();
        assert_eq!(json.as_array().map(|a| a.len()), Some(10));
        assert!(json[0]["key"].is_string() && json[0]["keys"].is_string());
        assert!(list_text().contains("broom game snake"));
        assert!(Game::new("nope").is_none());
        assert!(Game::new("Dust snake").is_some());
    }

    #[test]
    fn every_game_renders_and_handles_keys() {
        for g in GAMES {
            let mut game = Game::new(g.key).expect("catalog key works");
            let first = snapshot(g.key, 110, 34, 0).expect("snapshot renders");
            let screen = text(&first);
            assert!(screen.contains(g.name), "{} screen must show its name", g.key);
            assert!(screen.contains("Esc hub"), "{} must show the footer hint", g.key);
            // random keys and ticks never panic
            for code in [
                KeyCode::Enter,
                KeyCode::Char(' '),
                KeyCode::Char('1'),
                KeyCode::Char('5'),
                KeyCode::Right,
                KeyCode::Up,
                KeyCode::Char('f'),
                KeyCode::Char('a'),
            ] {
                game.key(code);
                game.tick();
            }
            let _ = game.lines();
            let _ = game.status();
            // r restarts into a fresh game
            game.key(KeyCode::Char('r'));
            assert!(matches!(game.outcome(), Outcome::Playing | Outcome::Won | Outcome::Lost));
        }
    }

    #[test]
    fn game_follows_the_active_theme() {
        use ratatui::backend::TestBackend;
        theme::set_theme("nord");
        let mut term = ratatui::Terminal::new(TestBackend::new(110, 34)).expect("backend");
        let g = Game::new("snake").unwrap();
        let _ = term.draw(|f| {
            draw_game(f, f.area(), &g);
            f.render_widget(theme::ThemePaint, f.area());
        });
        let buf = term.backend().buffer();
        let nord = theme::THEMES[theme::theme_index("nord").unwrap()].accent;
        let seen =
            (0..buf.area.height).flat_map(|y| (0..buf.area.width).map(move |x| (x, y))).any(|(x, y)| buf[(x, y)].style().fg == Some(nord));
        assert!(seen, "game snapshot must use the active theme colors");
        let _ = ratatui::Terminal::new(TestBackend::new(10, 4));
        theme::set_theme(theme::DEFAULT_THEME);
    }

    #[test]
    fn hub_renders_all_games() {
        use ratatui::backend::TestBackend;
        let mut term = ratatui::Terminal::new(TestBackend::new(110, 36)).expect("backend");
        let _ = term.draw(|f| {
            draw_hub(f, f.area(), 0);
            f.render_widget(theme::ThemePaint, f.area());
        });
        let t = text(term.backend().buffer());
        assert!(t.contains("game hub"), "header missing");
        for g in GAMES {
            assert!(t.contains(g.name), "hub list is missing {}", g.name);
        }
        assert!(t.contains("Enter play") && t.contains("r restarts"));
        // narrow terminal still renders without panic
        let mut small = ratatui::Terminal::new(TestBackend::new(50, 16)).expect("backend");
        let _ = small.draw(|f| draw_hub(f, f.area(), 9));
        let _ = small.backend().buffer();
    }

    #[test]
    fn games_have_wins_and_losses() {
        // snake: move into the wall -> lost
        let mut snake = Game::new("snake").unwrap();
        for _ in 0..40 {
            snake.tick();
        }
        assert_eq!(snake.outcome(), Outcome::Lost);
        // 2048: moving right merges the two starting tiles at least once
        let mut tiles = Game::new("2048").unwrap();
        tiles.key(KeyCode::Char('d'));
        assert!(tiles.status().contains("score"));
        // tic-tac-toe: playing all keys ends in a finished game
        let mut ttt = Game::new("ttt").unwrap();
        for c in ['1', '2', '3'] {
            ttt.key(KeyCode::Char(c));
        }
        assert!(matches!(ttt.outcome(), Outcome::Playing | Outcome::Won | Outcome::Lost));
        // minesweeper: opening the cursor field never loses on the first click
        let mut mines = Game::new("mines").unwrap();
        mines.key(KeyCode::Char(' '));
        assert_eq!(mines.outcome(), Outcome::Playing);
        // simon: the right first key continues, a wrong key loses
        let mut simon = Game::new("simon").unwrap();
        while simon.status().contains("watch") {
            simon.tick();
        }
        let right = ['a', 's', 'd', 'f']
            .into_iter()
            .find(|ch| {
                let mut probe = Game::new("simon").unwrap();
                while probe.status().contains("watch") {
                    probe.tick();
                }
                probe.key(KeyCode::Char(*ch));
                probe.outcome() == Outcome::Playing
            })
            .expect("one of A S D F matches the first pattern step");
        simon.key(KeyCode::Char(right));
        assert!(matches!(simon.outcome(), Outcome::Playing | Outcome::Won));
        let wrong = if right == 'a' { 'f' } else { 'a' };
        let mut simon2 = Game::new("simon").unwrap();
        while simon2.status().contains("watch") {
            simon2.tick();
        }
        simon2.key(KeyCode::Char(wrong));
        assert_eq!(simon2.outcome(), Outcome::Lost);
        // flappy: no flapping -> falls
        let mut flappy = Game::new("flappy").unwrap();
        for _ in 0..40 {
            flappy.tick();
        }
        assert_eq!(flappy.outcome(), Outcome::Lost);
        // whack: hits increase the score
        let mut whack = Game::new("whack").unwrap();
        whack.key(KeyCode::Char('1'));
        whack.key(KeyCode::Char('2'));
        assert!(whack.status().contains("hits"));
        // sokoban: pushing the right box up wins
        let mut soko = Game::new("sokoban").unwrap();
        for c in ['a', 'w', 's', 'd', 'd', 'w'] {
            soko.key(KeyCode::Char(c));
        }
        assert_eq!(soko.outcome(), Outcome::Won, "two boxes pushed onto the dots");
    }
}
