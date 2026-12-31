//! Ten small ASCII games. Pure state machines with deterministic pseudo-random numbers, so every
//! game can be unit-tested and rendered headless.

use crate::tui::theme::*;
use crossterm::event::KeyCode;
use ratatui::style::{Modifier, Style, Stylize};
use ratatui::text::{Line, Span};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Outcome {
    Playing,
    Won,
    Lost,
}

pub struct GameInfo {
    pub key: &'static str,
    pub name: &'static str,
    pub about: &'static str,
    pub keys: &'static str,
}

pub const GAMES: [GameInfo; 10] = [
    GameInfo {
        key: "snake",
        name: "Dust snake",
        about: "Eat dust, grow longer, do not bite yourself or the walls.",
        keys: "Arrows / WASD",
    },
    GameInfo { key: "2048", name: "2048", about: "Slide and merge equal numbers until a 2048 tile appears.", keys: "Arrows / WASD" },
    GameInfo { key: "ttt", name: "Tic-tac-toe", about: "Beat Broom at three in a row.", keys: "1-9" },
    GameInfo {
        key: "mines",
        name: "Minesweeper",
        about: "Clear a 9x9 field with 10 hidden mines. The first field you open is always safe.",
        keys: "Arrows, Space, f",
    },
    GameInfo { key: "pong", name: "Pong", about: "First to 5 points against Broom's paddle.", keys: "Up / Down" },
    GameInfo { key: "breakout", name: "Breakout", about: "Bounce the ball and break every brick. Three lives.", keys: "Left / Right" },
    GameInfo { key: "simon", name: "Simon", about: "Watch the A S D F pattern, repeat it and reach level 12.", keys: "A S D F / 1-4" },
    GameInfo { key: "whack", name: "Dust whack", about: "Hit the mole with keys 1-9 before the timer runs out. 12 hits win.", keys: "1-9" },
    GameInfo {
        key: "flappy",
        name: "Flappy broom",
        about: "Flap through the gaps without touching pipes or the ground.",
        keys: "Space / Up",
    },
    GameInfo { key: "sokoban", name: "Tidy boxes", about: "Push both boxes onto the two dots.", keys: "Arrows / WASD" },
];

/// Small deterministic xorshift generator.
pub struct Rng(u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        Rng(seed | 1)
    }
    fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    fn below(&mut self, n: u32) -> u32 {
        self.next() % n.max(1)
    }
}

fn dir_of(code: KeyCode) -> Option<(i32, i32)> {
    match code {
        KeyCode::Up | KeyCode::Char('w') | KeyCode::Char('W') => Some((0, -1)),
        KeyCode::Down | KeyCode::Char('s') | KeyCode::Char('S') => Some((0, 1)),
        KeyCode::Left | KeyCode::Char('a') | KeyCode::Char('A') => Some((-1, 0)),
        KeyCode::Right | KeyCode::Char('d') | KeyCode::Char('D') => Some((1, 0)),
        _ => None,
    }
}

#[allow(clippy::large_enum_variant)]
pub enum Kind {
    Snake(Snake),
    Tiles(Tiles),
    Ttt(Ttt),
    Mines(Mines),
    Pong(Pong),
    Breakout(Breakout),
    Simon(Simon),
    Whack(Whack),
    Flappy(Flappy),
    Sokoban(Sokoban),
}

pub struct Game {
    pub key: &'static str,
    pub kind: Kind,
}

impl Game {
    pub fn info(&self) -> &'static GameInfo {
        GAMES.iter().find(|g| g.key == self.key).expect("game key is in GAMES")
    }

    pub fn new(key: &str) -> Option<Game> {
        let lower = key.trim().to_ascii_lowercase();
        let info = GAMES.iter().find(|g| g.key == lower || g.name.eq_ignore_ascii_case(key.trim()))?;
        let k = info.key;
        let kind = match k {
            "snake" => Kind::Snake(Snake::new(7)),
            "2048" => Kind::Tiles(Tiles::new(11)),
            "ttt" => Kind::Ttt(Ttt::new()),
            "mines" => Kind::Mines(Mines::new(23)),
            "pong" => Kind::Pong(Pong::new(31)),
            "breakout" => Kind::Breakout(Breakout::new()),
            "simon" => Kind::Simon(Simon::new(41)),
            "whack" => Kind::Whack(Whack::new(53)),
            "flappy" => Kind::Flappy(Flappy::new(61)),
            _ => Kind::Sokoban(Sokoban::new()),
        };
        Some(Game { key: k, kind })
    }

    pub fn outcome(&self) -> Outcome {
        match &self.kind {
            Kind::Snake(g) => g.outcome,
            Kind::Tiles(g) => g.outcome,
            Kind::Ttt(g) => g.outcome,
            Kind::Mines(g) => g.outcome,
            Kind::Pong(g) => g.outcome,
            Kind::Breakout(g) => g.outcome,
            Kind::Simon(g) => g.outcome,
            Kind::Whack(g) => g.outcome,
            Kind::Flappy(g) => g.outcome,
            Kind::Sokoban(g) => g.outcome,
        }
    }

    pub fn tick_ms(&self) -> u64 {
        match &self.kind {
            Kind::Snake(_) => 130,
            Kind::Pong(_) => 70,
            Kind::Breakout(_) => 55,
            Kind::Simon(_) => 450,
            Kind::Whack(_) => 450,
            Kind::Flappy(_) => 110,
            _ => 0,
        }
    }

    pub fn status(&self) -> String {
        match &self.kind {
            Kind::Snake(g) => format!("score {}", g.score),
            Kind::Tiles(g) => format!("score {}", g.score),
            Kind::Ttt(g) => g.msg.clone(),
            Kind::Mines(g) => format!("{} safe left · {} flag(s)", g.left(), g.flag.iter().filter(|f| **f).count()),
            Kind::Pong(g) => format!("you {} : {} broom", g.you, g.cpu),
            Kind::Breakout(g) => format!("score {} · {} lives", g.score, g.lives),
            Kind::Simon(g) => {
                format!("level {}/{} · {}", g.seq.len().min(Simon::TARGET), Simon::TARGET, if g.show { "watch" } else { "your turn" })
            }
            Kind::Whack(g) => format!("{}/{} hits · {} ticks left", g.score, Whack::TARGET, Whack::TICKS.saturating_sub(g.ticks)),
            Kind::Flappy(g) => format!("score {}", g.score),
            Kind::Sokoban(_) => "push every box onto a dot".to_string(),
        }
    }

    pub fn tick(&mut self) {
        match &mut self.kind {
            Kind::Snake(g) => g.tick(),
            Kind::Pong(g) => g.tick(),
            Kind::Breakout(g) => g.tick(),
            Kind::Simon(g) => g.tick(),
            Kind::Whack(g) => g.tick(),
            Kind::Flappy(g) => g.tick(),
            _ => {}
        }
    }

    /// Handle a gameplay key. `r` restarts the current game; quit/back keys are handled by the hub.
    pub fn key(&mut self, code: KeyCode) {
        if code == KeyCode::Char('r') || code == KeyCode::Char('R') {
            if let Some(g) = Game::new(self.key) {
                *self = g;
            }
            return;
        }
        match &mut self.kind {
            Kind::Snake(g) => g.key(code),
            Kind::Tiles(g) => g.key(code),
            Kind::Ttt(g) => g.key(code),
            Kind::Mines(g) => g.key(code),
            Kind::Pong(g) => g.key(code),
            Kind::Breakout(g) => g.key(code),
            Kind::Simon(g) => g.key(code),
            Kind::Whack(g) => g.key(code),
            Kind::Flappy(g) => g.key(code),
            Kind::Sokoban(g) => g.key(code),
        }
    }

    pub fn lines(&self) -> Vec<Line<'static>> {
        match &self.kind {
            Kind::Snake(g) => g.lines(),
            Kind::Tiles(g) => g.lines(),
            Kind::Ttt(g) => g.lines(),
            Kind::Mines(g) => g.lines(),
            Kind::Pong(g) => g.lines(),
            Kind::Breakout(g) => g.lines(),
            Kind::Simon(g) => g.lines(),
            Kind::Whack(g) => g.lines(),
            Kind::Flappy(g) => g.lines(),
            Kind::Sokoban(g) => g.lines(),
        }
    }
}

// ---------------------------------------------------------------- 1. Dust snake

pub struct Snake {
    body: Vec<(i32, i32)>,
    dir: (i32, i32),
    food: (i32, i32),
    rng: Rng,
    outcome: Outcome,
    score: u32,
}
const SW: i32 = 28;
const SH: i32 = 12;

impl Snake {
    fn new(seed: u32) -> Self {
        let mut s = Snake {
            body: vec![(6, 6), (5, 6), (4, 6)],
            dir: (1, 0),
            food: (0, 0),
            rng: Rng::new(seed),
            outcome: Outcome::Playing,
            score: 0,
        };
        s.place_food();
        s
    }
    fn place_food(&mut self) {
        for _ in 0..200 {
            let p = (self.rng.below(SW as u32) as i32, self.rng.below(SH as u32) as i32);
            if !self.body.contains(&p) {
                self.food = p;
                return;
            }
        }
    }
    fn key(&mut self, code: KeyCode) {
        if self.outcome != Outcome::Playing {
            return;
        }
        if let Some(d) = dir_of(code) {
            if d != (-self.dir.0, -self.dir.1) && d != self.dir {
                self.dir = d;
            }
        }
    }
    fn tick(&mut self) {
        if self.outcome != Outcome::Playing {
            return;
        }
        let head = self.body[0];
        let next = (head.0 + self.dir.0, head.1 + self.dir.1);
        let tail = *self.body.last().unwrap();
        if next.0 < 0 || next.1 < 0 || next.0 >= SW || next.1 >= SH {
            self.outcome = Outcome::Lost;
            return;
        }
        if next != tail && self.body.contains(&next) {
            self.outcome = Outcome::Lost;
            return;
        }
        self.body.insert(0, next);
        if next == self.food {
            self.score += 1;
            self.place_food();
        } else {
            self.body.pop();
        }
    }
    fn lines(&self) -> Vec<Line<'static>> {
        let mut out = Vec::new();
        let edge = format!("+{}+", "-".repeat(SW as usize));
        out.push(Line::from(edge.clone()).fg(DIM));
        for y in 0..SH {
            let mut row = String::from("|");
            for x in 0..SW {
                let ch = if self.body.first() == Some(&(x, y)) {
                    '@'
                } else if self.body.contains(&(x, y)) {
                    'o'
                } else if self.food == (x, y) {
                    '*'
                } else {
                    ' '
                };
                row.push(ch);
            }
            row.push('|');
            out.push(Line::from(row).fg(TEXT));
        }
        out.push(Line::from(edge).fg(DIM));
        out
    }
}

// ---------------------------------------------------------------- 2. 2048

pub struct Tiles {
    b: [u32; 16],
    rng: Rng,
    outcome: Outcome,
    score: u32,
}

impl Tiles {
    fn new(seed: u32) -> Self {
        let mut t = Tiles { b: [0; 16], rng: Rng::new(seed), outcome: Outcome::Playing, score: 0 };
        t.spawn();
        t.spawn();
        t
    }
    fn spawn(&mut self) {
        let empty: Vec<usize> = (0..16).filter(|&i| self.b[i] == 0).collect();
        if empty.is_empty() {
            return;
        }
        let i = empty[self.rng.below(empty.len() as u32) as usize];
        self.b[i] = if self.rng.below(10) == 0 { 4 } else { 2 };
    }
    fn key(&mut self, code: KeyCode) {
        if self.outcome != Outcome::Playing {
            return;
        }
        let Some((dx, dy)) = dir_of(code) else { return };
        let mut moved = false;
        // build the four lines in movement order, merge, write back
        let lines: Vec<[usize; 4]> = if dx != 0 {
            (0..4)
                .map(|row| {
                    let cols: Vec<usize> = if dx > 0 { vec![0, 1, 2, 3] } else { vec![3, 2, 1, 0] };
                    [row * 4 + cols[0], row * 4 + cols[1], row * 4 + cols[2], row * 4 + cols[3]]
                })
                .collect()
        } else {
            (0..4)
                .map(|col| {
                    let rows: Vec<usize> = if dy > 0 { vec![0, 1, 2, 3] } else { vec![3, 2, 1, 0] };
                    [rows[0] * 4 + col, rows[1] * 4 + col, rows[2] * 4 + col, rows[3] * 4 + col]
                })
                .collect()
        };
        for line in lines {
            let vals: Vec<u32> = line.iter().map(|&i| self.b[i]).filter(|&v| v != 0).collect();
            let mut merged: Vec<u32> = Vec::new();
            let mut i = 0;
            while i < vals.len() {
                if i + 1 < vals.len() && vals[i] == vals[i + 1] {
                    merged.push(vals[i] * 2);
                    self.score += vals[i] * 2;
                    i += 2;
                } else {
                    merged.push(vals[i]);
                    i += 1;
                }
            }
            merged.resize(4, 0);
            for (k, &idx) in line.iter().enumerate() {
                if self.b[idx] != merged[k] {
                    moved = true;
                }
                self.b[idx] = merged[k];
            }
        }
        if moved {
            self.spawn();
            if self.b.contains(&2048) {
                self.outcome = Outcome::Won;
            } else if !self.can_move() {
                self.outcome = Outcome::Lost;
            }
        }
    }
    fn can_move(&self) -> bool {
        if self.b.contains(&0) {
            return true;
        }
        for r in 0..4 {
            for c in 0..4 {
                let v = self.b[r * 4 + c];
                if (c < 3 && self.b[r * 4 + c + 1] == v) || (r < 3 && self.b[(r + 1) * 4 + c] == v) {
                    return true;
                }
            }
        }
        false
    }
    fn lines(&self) -> Vec<Line<'static>> {
        let sep = format!("+{}", "------+".repeat(4));
        let mut out = vec![Line::from(sep.clone()).fg(DIM)];
        for r in 0..4 {
            let mut row = String::from("|");
            for c in 0..4 {
                let v = self.b[r * 4 + c];
                let txt = if v == 0 { ".".to_string() } else { v.to_string() };
                row.push_str(&format!("{txt:^6}|"));
            }
            out.push(Line::from(row).fg(TEXT));
            out.push(Line::from(sep.clone()).fg(DIM));
        }
        out
    }
}

// ---------------------------------------------------------------- 3. Tic-tac-toe

pub struct Ttt {
    b: [char; 9],
    outcome: Outcome,
    msg: String,
}

impl Ttt {
    fn new() -> Self {
        Ttt { b: [' '; 9], outcome: Outcome::Playing, msg: "your turn (X) · press 1-9".into() }
    }
    fn winner(b: &[char; 9]) -> Option<char> {
        const LINES: [[usize; 3]; 8] = [[0, 1, 2], [3, 4, 5], [6, 7, 8], [0, 3, 6], [1, 4, 7], [2, 5, 8], [0, 4, 8], [2, 4, 6]];
        LINES.iter().find_map(|l| {
            let c = b[l[0]];
            (c != ' ' && b[l[1]] == c && b[l[2]] == c).then_some(c)
        })
    }
    fn full(b: &[char; 9]) -> bool {
        b.iter().all(|c| *c != ' ')
    }
    fn key(&mut self, code: KeyCode) {
        if self.outcome != Outcome::Playing {
            return;
        }
        let idx = match code {
            KeyCode::Char(c @ '1'..='9') => c as usize - '1' as usize,
            _ => return,
        };
        if self.b[idx] != ' ' {
            self.msg = "that field is taken".into();
            return;
        }
        self.b[idx] = 'X';
        if Self::winner(&self.b) == Some('X') {
            self.outcome = Outcome::Won;
            self.msg = "you win!".into();
            return;
        }
        if Self::full(&self.b) {
            self.outcome = Outcome::Lost;
            self.msg = "draw".into();
            return;
        }
        self.cpu();
        match Self::winner(&self.b) {
            Some('O') => {
                self.outcome = Outcome::Lost;
                self.msg = "Broom wins".into();
            }
            _ if Self::full(&self.b) => {
                self.outcome = Outcome::Lost;
                self.msg = "draw".into();
            }
            _ => self.msg = "your turn (X) · press 1-9".into(),
        }
    }
    fn cpu(&mut self) {
        let empty: Vec<usize> = (0..9).filter(|&i| self.b[i] == ' ').collect();
        if empty.is_empty() {
            return;
        }
        let pick = |b: &[char; 9], mark: char| -> Option<usize> {
            empty.iter().copied().find(|&i| {
                let mut t = *b;
                t[i] = mark;
                Self::winner(&t) == Some(mark)
            })
        };
        let idx = pick(&self.b, 'O')
            .or_else(|| pick(&self.b, 'X'))
            .or_else(|| (self.b[4] == ' ').then_some(4))
            .or_else(|| [0usize, 2, 6, 8].into_iter().find(|&i| self.b[i] == ' '))
            .unwrap_or(empty[0]);
        self.b[idx] = 'O';
    }
    fn lines(&self) -> Vec<Line<'static>> {
        let mut out = Vec::new();
        for r in 0..3 {
            let row = format!("  {}   {}   {}", self.b[r * 3], self.b[r * 3 + 1], self.b[r * 3 + 2]);
            out.push(Line::from(row).fg(TEXT));
            if r < 2 {
                out.push(Line::from(" ---+---+---").fg(DIM));
            }
        }
        out
    }
}

// ---------------------------------------------------------------- 4. Minesweeper

pub struct Mines {
    mine: [bool; 81],
    open: [bool; 81],
    flag: [bool; 81],
    count: [u8; 81],
    cursor: usize,
    placed: bool,
    rng: Rng,
    outcome: Outcome,
}
const MW: usize = 9;
const MH: usize = 9;
const MINES: usize = 10;

impl Mines {
    fn new(seed: u32) -> Self {
        Mines {
            mine: [false; 81],
            open: [false; 81],
            flag: [false; 81],
            count: [0; 81],
            cursor: 40,
            placed: false,
            rng: Rng::new(seed),
            outcome: Outcome::Playing,
        }
    }
    fn left(&self) -> usize {
        (0..81).filter(|&i| !self.open[i] && !self.mine[i]).count()
    }
    fn place(&mut self, first: usize) {
        let mut cells: Vec<usize> = (0..81).collect();
        for i in (1..cells.len()).rev() {
            let j = self.rng.below(i as u32 + 1) as usize;
            cells.swap(i, j);
        }
        let (fx, fy) = ((first % MW) as i32, (first / MW) as i32);
        let mut placed = 0;
        for c in cells {
            if placed == MINES {
                break;
            }
            let (cx, cy) = ((c % MW) as i32, (c / MW) as i32);
            if (cx - fx).abs() <= 1 && (cy - fy).abs() <= 1 {
                continue;
            }
            self.mine[c] = true;
            placed += 1;
        }
        for i in 0..81 {
            let (x, y) = ((i % MW) as i32, (i / MW) as i32);
            let mut n = 0u8;
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if (dx != 0 || dy != 0)
                        && nx >= 0
                        && ny >= 0
                        && nx < MW as i32
                        && ny < MH as i32
                        && self.mine[ny as usize * MW + nx as usize]
                    {
                        n += 1;
                    }
                }
            }
            self.count[i] = n;
        }
        self.placed = true;
    }
    fn reveal(&mut self, start: usize) {
        if self.open[start] || self.flag[start] {
            return;
        }
        if !self.placed {
            self.place(start);
        }
        if self.mine[start] {
            for i in 0..81 {
                if self.mine[i] {
                    self.open[i] = true;
                }
            }
            self.outcome = Outcome::Lost;
            return;
        }
        let mut stack = vec![start];
        while let Some(i) = stack.pop() {
            if self.open[i] || self.flag[i] {
                continue;
            }
            self.open[i] = true;
            if self.count[i] == 0 {
                let (x, y) = ((i % MW) as i32, (i / MW) as i32);
                for dy in -1..=1 {
                    for dx in -1..=1 {
                        let (nx, ny) = (x + dx, y + dy);
                        if (dx != 0 || dy != 0) && nx >= 0 && ny >= 0 && nx < MW as i32 && ny < MH as i32 {
                            let ni = ny as usize * MW + nx as usize;
                            if !self.open[ni] && !self.mine[ni] && !self.flag[ni] {
                                stack.push(ni);
                            }
                        }
                    }
                }
            }
        }
        if self.left() == 0 {
            self.outcome = Outcome::Won;
        }
    }
    fn key(&mut self, code: KeyCode) {
        if self.outcome != Outcome::Playing {
            return;
        }
        let (mut x, mut y) = ((self.cursor % MW) as i32, (self.cursor / MW) as i32);
        match code {
            KeyCode::Up | KeyCode::Char('k') => y -= 1,
            KeyCode::Down | KeyCode::Char('j') => y += 1,
            KeyCode::Left | KeyCode::Char('h') => x -= 1,
            KeyCode::Right | KeyCode::Char('l') => x += 1,
            KeyCode::Char(' ') | KeyCode::Enter => {
                self.reveal(self.cursor);
                return;
            }
            KeyCode::Char('f') | KeyCode::Char('F') => {
                if !self.open[self.cursor] {
                    self.flag[self.cursor] = !self.flag[self.cursor];
                }
                return;
            }
            _ => return,
        }
        x = x.clamp(0, MW as i32 - 1);
        y = y.clamp(0, MH as i32 - 1);
        self.cursor = y as usize * MW + x as usize;
    }
    fn lines(&self) -> Vec<Line<'static>> {
        let mut out = Vec::new();
        for y in 0..MH {
            let mut spans: Vec<Span<'static>> = vec![Span::raw("  ")];
            for x in 0..MW {
                let i = y * MW + x;
                let (ch, color) = if self.open[i] {
                    if self.mine[i] {
                        ('*', BAD)
                    } else {
                        let c = self.count[i];
                        (
                            if c == 0 { ' ' } else { (b'0' + c) as char },
                            match c {
                                0 => DIM,
                                1 => TEXT,
                                2 => OK,
                                3 => WARN,
                                _ => BAD,
                            },
                        )
                    }
                } else if self.flag[i] {
                    ('F', ACCENT2)
                } else {
                    ('#', BORDER)
                };
                let style =
                    if i == self.cursor { Style::new().fg(INK).bg(ACCENT).add_modifier(Modifier::BOLD) } else { Style::new().fg(color) };
                spans.push(Span::styled(format!(" {ch} "), style));
            }
            out.push(Line::from(spans));
        }
        out
    }
}

// ---------------------------------------------------------------- 5. Pong

pub struct Pong {
    py: i32,
    cy: i32,
    bx: f32,
    by: f32,
    vx: f32,
    vy: f32,
    you: u8,
    cpu: u8,
    parity: bool,
    rng: Rng,
    outcome: Outcome,
}
const PW: i32 = 42;
const PH: i32 = 13;

impl Pong {
    fn new(seed: u32) -> Self {
        Pong {
            py: 5,
            cy: 5,
            bx: 21.0,
            by: 6.0,
            vx: 0.9,
            vy: 0.5,
            you: 0,
            cpu: 0,
            parity: false,
            rng: Rng::new(seed),
            outcome: Outcome::Playing,
        }
    }
    fn serve(&mut self, dir: f32) {
        self.bx = PW as f32 / 2.0;
        self.by = PH as f32 / 2.0;
        self.vx = 0.9 * dir;
        self.vy = if self.rng.below(2) == 0 { 0.5 } else { -0.5 };
    }
    fn key(&mut self, code: KeyCode) {
        if self.outcome != Outcome::Playing {
            return;
        }
        match code {
            KeyCode::Up | KeyCode::Char('w') | KeyCode::Char('W') => self.py = (self.py - 1).max(0),
            KeyCode::Down | KeyCode::Char('s') | KeyCode::Char('S') => self.py = (self.py + 1).min(PH - 3),
            _ => {}
        }
    }
    fn tick(&mut self) {
        if self.outcome != Outcome::Playing {
            return;
        }
        self.parity = !self.parity;
        if self.parity {
            if self.by < self.cy as f32 + 1.0 {
                self.cy -= 1;
            } else if self.by > self.cy as f32 + 2.0 {
                self.cy += 1;
            }
            self.cy = self.cy.clamp(0, PH - 3);
        }
        self.bx += self.vx;
        self.by += self.vy;
        if self.by < 0.5 {
            self.by = 0.5;
            self.vy = self.vy.abs();
        }
        if self.by > PH as f32 - 1.5 {
            self.by = PH as f32 - 1.5;
            self.vy = -self.vy.abs();
        }
        if self.bx <= 2.0 && self.vx < 0.0 && self.by >= self.py as f32 - 0.5 && self.by <= self.py as f32 + 3.0 {
            self.vx = self.vx.abs();
            self.bx = 2.0;
        }
        if self.bx >= (PW - 3) as f32 && self.vx > 0.0 && self.by >= self.cy as f32 - 0.5 && self.by <= self.cy as f32 + 3.0 {
            self.vx = -self.vx.abs();
            self.bx = (PW - 3) as f32;
        }
        if self.bx < 0.0 {
            self.cpu += 1;
            self.serve(-1.0);
        } else if self.bx > (PW - 1) as f32 {
            self.you += 1;
            self.serve(1.0);
        }
        if self.you >= 5 {
            self.outcome = Outcome::Won;
        } else if self.cpu >= 5 {
            self.outcome = Outcome::Lost;
        }
    }
    fn lines(&self) -> Vec<Line<'static>> {
        let bx = self.bx.round() as i32;
        let by = self.by.round() as i32;
        let mut out = vec![Line::from(format!("  you {} : {} broom", self.you, self.cpu)).fg(BRIGHT)];
        for y in 0..PH {
            let mut row = String::from("  ");
            for x in 0..PW {
                let paddle = (x == 1 && y >= self.py && y < self.py + 3) || (x == PW - 2 && y >= self.cy && y < self.cy + 3);
                let ch = if paddle {
                    '#'
                } else if bx == x && by == y {
                    'o'
                } else if x == PW / 2 && y % 2 == 0 {
                    ':'
                } else {
                    ' '
                };
                row.push(ch);
            }
            out.push(Line::from(row).fg(TEXT));
        }
        out
    }
}

// ---------------------------------------------------------------- 6. Breakout

pub struct Breakout {
    px: i32,
    bx: f32,
    by: f32,
    vx: f32,
    vy: f32,
    bricks: [bool; 50],
    score: u32,
    lives: u8,
    outcome: Outcome,
}
const BW: i32 = 40;
const BH: i32 = 15;
const BROWS: i32 = 5;
const BCOLS: i32 = 10;

impl Breakout {
    fn new() -> Self {
        let mut b =
            Breakout { px: 17, bx: 20.0, by: 11.0, vx: 0.6, vy: -0.7, bricks: [true; 50], score: 0, lives: 3, outcome: Outcome::Playing };
        b.reset_ball();
        b
    }
    fn reset_ball(&mut self) {
        self.px = BW / 2 - 3;
        self.bx = self.px as f32 + 3.0;
        self.by = (BH - 4) as f32;
        self.vx = if self.vx >= 0.0 { 0.6 } else { -0.6 };
        self.vy = -0.7;
    }
    fn key(&mut self, code: KeyCode) {
        if self.outcome != Outcome::Playing {
            return;
        }
        match code {
            KeyCode::Left | KeyCode::Char('a') | KeyCode::Char('A') => self.px = (self.px - 2).max(0),
            KeyCode::Right | KeyCode::Char('d') | KeyCode::Char('D') => self.px = (self.px + 2).min(BW - 6),
            _ => {}
        }
    }
    fn tick(&mut self) {
        if self.outcome != Outcome::Playing {
            return;
        }
        self.bx += self.vx;
        self.by += self.vy;
        if self.bx < 0.5 {
            self.bx = 0.5;
            self.vx = self.vx.abs();
        }
        if self.bx > BW as f32 - 1.5 {
            self.bx = BW as f32 - 1.5;
            self.vx = -self.vx.abs();
        }
        if self.by < 0.5 {
            self.by = 0.5;
            self.vy = self.vy.abs();
        }
        let cx = (self.bx / 4.0).floor() as i32;
        let cy = self.by.floor() as i32;
        if (1..=BROWS).contains(&cy) && (0..BCOLS).contains(&cx) {
            let idx = ((cy - 1) * BCOLS + cx) as usize;
            if self.bricks[idx] {
                self.bricks[idx] = false;
                self.score += 10;
                self.vy = -self.vy;
                if !self.bricks.iter().any(|b| *b) {
                    self.outcome = Outcome::Won;
                    return;
                }
            }
        }
        if self.vy > 0.0
            && self.by >= (BH - 2) as f32
            && self.by <= BH as f32
            && self.bx >= self.px as f32
            && self.bx <= (self.px + 6) as f32
        {
            self.vy = -self.vy.abs();
            self.by = (BH - 2) as f32 - 0.1;
        }
        if self.by >= BH as f32 {
            self.lives = self.lives.saturating_sub(1);
            if self.lives == 0 {
                self.outcome = Outcome::Lost;
            } else {
                self.reset_ball();
            }
        }
    }
    fn lines(&self) -> Vec<Line<'static>> {
        let mut grid = vec![vec![' '; BW as usize]; BH as usize];
        for r in 0..BROWS {
            for c in 0..BCOLS {
                if self.bricks[(r * BCOLS + c) as usize] {
                    for k in 0..4 {
                        grid[(r + 1) as usize][(c * 4 + k) as usize] = '=';
                    }
                }
            }
        }
        for k in 0..6 {
            let x = self.px + k;
            if (0..BW).contains(&x) {
                grid[(BH - 1) as usize][x as usize] = '#';
            }
        }
        let (bx, by) = (self.bx.round() as i32, self.by.round() as i32);
        if (0..BW).contains(&bx) && (0..BH).contains(&by) {
            grid[by as usize][bx as usize] = 'o';
        }
        grid.into_iter().map(|row| Line::from(format!("  {}", row.into_iter().collect::<String>())).fg(TEXT)).collect()
    }
}

// ---------------------------------------------------------------- 7. Simon

pub struct Simon {
    seq: Vec<u8>,
    show: bool,
    pos: usize,
    input: usize,
    rng: Rng,
    outcome: Outcome,
}

impl Simon {
    const TARGET: usize = 12;
    fn new(seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let first = rng.below(4) as u8;
        Simon { seq: vec![first], show: true, pos: 0, input: 0, rng, outcome: Outcome::Playing }
    }
    fn tick(&mut self) {
        if self.outcome != Outcome::Playing || !self.show {
            return;
        }
        self.pos += 1;
        if self.pos >= self.seq.len() {
            self.show = false;
            self.input = 0;
        }
    }
    fn key(&mut self, code: KeyCode) {
        if self.outcome != Outcome::Playing || self.show {
            return;
        }
        let val = match code {
            KeyCode::Char('a') | KeyCode::Char('A') | KeyCode::Char('1') => 0,
            KeyCode::Char('s') | KeyCode::Char('S') | KeyCode::Char('2') => 1,
            KeyCode::Char('d') | KeyCode::Char('D') | KeyCode::Char('3') => 2,
            KeyCode::Char('f') | KeyCode::Char('F') | KeyCode::Char('4') => 3,
            _ => return,
        };
        if self.seq[self.input] == val {
            self.input += 1;
            if self.input >= self.seq.len() {
                if self.seq.len() >= Self::TARGET {
                    self.outcome = Outcome::Won;
                } else {
                    let next = self.rng.below(4) as u8;
                    self.seq.push(next);
                    self.show = true;
                    self.pos = 0;
                }
            }
        } else {
            self.outcome = Outcome::Lost;
        }
    }
    fn lines(&self) -> Vec<Line<'static>> {
        let active = if self.show { self.seq.get(self.pos.min(self.seq.len().saturating_sub(1))).copied() } else { None };
        let mut spans = vec![Span::raw("  ")];
        for i in 0..4u8 {
            let label = ["A", "S", "D", "F"][i as usize];
            let style =
                if active == Some(i) { Style::new().fg(INK).bg(ACCENT).add_modifier(Modifier::BOLD) } else { Style::new().fg(ACCENT2) };
            spans.push(Span::styled(format!(" [{}] ", label), style));
            spans.push(Span::raw(" "));
        }
        vec![
            Line::from(spans),
            Line::from("  [A] [S] [D] [F]  =  1  2  3  4".to_string()).fg(DIM),
            Line::from(format!("  pattern length {} of {}", self.seq.len(), Self::TARGET)).fg(DIM),
        ]
    }
}

// ---------------------------------------------------------------- 8. Dust whack

pub struct Whack {
    mole: usize,
    score: u32,
    ticks: u32,
    rng: Rng,
    outcome: Outcome,
}

impl Whack {
    const TICKS: u32 = 40;
    const TARGET: u32 = 12;
    fn new(seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let mole = rng.below(9) as usize;
        Whack { mole, score: 0, ticks: 0, rng, outcome: Outcome::Playing }
    }
    fn tick(&mut self) {
        if self.outcome != Outcome::Playing {
            return;
        }
        self.ticks += 1;
        self.mole = self.rng.below(9) as usize;
        if self.ticks >= Self::TICKS {
            self.outcome = if self.score >= Self::TARGET { Outcome::Won } else { Outcome::Lost };
        }
    }
    fn key(&mut self, code: KeyCode) {
        if self.outcome != Outcome::Playing {
            return;
        }
        if let KeyCode::Char(c @ '1'..='9') = code {
            let idx = c as usize - '1' as usize;
            if idx == self.mole {
                self.score += 1;
                self.mole = self.rng.below(9) as usize;
            }
        }
    }
    fn lines(&self) -> Vec<Line<'static>> {
        let mut out = Vec::new();
        for r in 0..3 {
            let mut spans: Vec<Span<'static>> = vec![Span::raw("  ")];
            for c in 0..3 {
                let i = r * 3 + c;
                let txt = format!(" [{} {}] ", i + 1, if i == self.mole { "O" } else { "." });
                let style = if i == self.mole { Style::new().fg(ACCENT2).add_modifier(Modifier::BOLD) } else { Style::new().fg(TEXT) };
                spans.push(Span::styled(txt, style));
            }
            out.push(Line::from(spans));
        }
        let remaining = Self::TICKS.saturating_sub(self.ticks);
        out.push(Line::from(""));
        out.push(Line::from(vec![
            Span::styled("  time  ", Style::new().fg(DIM)),
            Span::styled(bar(remaining as f64 / Self::TICKS as f64, 20), Style::new().fg(ACCENT)),
            Span::styled(format!("  {remaining:>2} ticks"), Style::new().fg(DIM)),
        ]));
        out
    }
}

// ---------------------------------------------------------------- 9. Flappy broom

pub struct Flappy {
    y: i32,
    vy: i32,
    pipes: Vec<(i32, i32, bool)>,
    score: u32,
    rng: Rng,
    outcome: Outcome,
}
const FW: i32 = 32;
const FH: i32 = 14;

impl Flappy {
    fn new(seed: u32) -> Self {
        let mut rng = Rng::new(seed);
        let gap = 4 + rng.below((FH - 8) as u32) as i32;
        Flappy { y: FH / 2 - 1, vy: 0, pipes: vec![(FW - 4, gap, false)], score: 0, rng, outcome: Outcome::Playing }
    }
    fn key(&mut self, code: KeyCode) {
        if self.outcome != Outcome::Playing {
            return;
        }
        if matches!(code, KeyCode::Char(' ') | KeyCode::Up | KeyCode::Char('w') | KeyCode::Char('W')) {
            self.vy = -2;
        }
    }
    fn tick(&mut self) {
        if self.outcome != Outcome::Playing {
            return;
        }
        self.y += self.vy;
        self.vy = (self.vy + 1).min(2);
        if self.y < 0 || self.y >= FH - 1 {
            self.outcome = Outcome::Lost;
            return;
        }
        for p in self.pipes.iter_mut() {
            p.0 -= 1;
            if p.0 == 3 && !p.2 {
                p.2 = true;
                self.score += 1;
            }
        }
        if self.pipes.iter().any(|p| p.0 == 4 && (self.y < p.1 - 2 || self.y > p.1 + 1)) {
            self.outcome = Outcome::Lost;
            return;
        }
        self.pipes.retain(|p| p.0 >= -1);
        if self.pipes.last().is_none_or(|p| p.0 <= FW - 13) {
            let gap = 4 + self.rng.below((FH - 8) as u32) as i32;
            self.pipes.push((FW - 1, gap, false));
        }
    }
    fn lines(&self) -> Vec<Line<'static>> {
        let mut grid = vec![vec![' '; FW as usize]; FH as usize];
        for p in &self.pipes {
            if p.0 >= 0 && p.0 < FW {
                for (y, row) in grid.iter_mut().enumerate() {
                    if (y as i32) < FH - 1 && ((y as i32) < p.1 - 2 || (y as i32) > p.1 + 1) {
                        row[p.0 as usize] = '#';
                    }
                }
            }
        }
        for cell in grid[(FH - 1) as usize].iter_mut() {
            *cell = '=';
        }
        let bx = 4usize;
        if self.y >= 0 && self.y < FH - 1 {
            grid[self.y as usize][bx] = '>';
        }
        grid.into_iter().map(|row| Line::from(format!("  {}", row.into_iter().collect::<String>())).fg(TEXT)).collect()
    }
}

// ---------------------------------------------------------------- 10. Tidy boxes (Sokoban)

pub struct Sokoban {
    px: i32,
    py: i32,
    boxes: Vec<(i32, i32)>,
    targets: Vec<(i32, i32)>,
    outcome: Outcome,
}
const MAP: [&str; 7] = ["#########", "#       #", "#  . .  #", "#  $ $  #", "#   @   #", "#       #", "#########"];

impl Sokoban {
    fn new() -> Self {
        let mut px = 0;
        let mut py = 0;
        let mut boxes = Vec::new();
        let mut targets = Vec::new();
        for (y, row) in MAP.iter().enumerate() {
            for (x, ch) in row.chars().enumerate() {
                match ch {
                    '@' => {
                        px = x as i32;
                        py = y as i32;
                    }
                    '$' => boxes.push((x as i32, y as i32)),
                    '.' => targets.push((x as i32, y as i32)),
                    _ => {}
                }
            }
        }
        Sokoban { px, py, boxes, targets, outcome: Outcome::Playing }
    }
    fn wall(x: i32, y: i32) -> bool {
        if x < 0 || y < 0 {
            return true;
        }
        MAP.get(y as usize).and_then(|r| r.as_bytes().get(x as usize)) == Some(&b'#')
    }
    fn key(&mut self, code: KeyCode) {
        if self.outcome != Outcome::Playing {
            return;
        }
        let Some((dx, dy)) = dir_of(code) else { return };
        let (nx, ny) = (self.px + dx, self.py + dy);
        if Self::wall(nx, ny) {
            return;
        }
        if let Some(bi) = self.boxes.iter().position(|&b| b == (nx, ny)) {
            let (bx, by) = (nx + dx, ny + dy);
            if Self::wall(bx, by) || self.boxes.contains(&(bx, by)) {
                return;
            }
            self.boxes[bi] = (bx, by);
        }
        self.px = nx;
        self.py = ny;
        if self.boxes.iter().all(|b| self.targets.contains(b)) {
            self.outcome = Outcome::Won;
        }
    }
    fn lines(&self) -> Vec<Line<'static>> {
        let mut out = Vec::new();
        for (y, row) in MAP.iter().enumerate() {
            let mut line = String::from("  ");
            for (x, ch) in row.chars().enumerate() {
                let p = (x as i32, y as i32);
                let c = if ch == '#' {
                    '#'
                } else if self.boxes.contains(&p) {
                    if self.targets.contains(&p) {
                        '*'
                    } else {
                        '$'
                    }
                } else if (self.px, self.py) == p {
                    if self.targets.contains(&p) {
                        '+'
                    } else {
                        '@'
                    }
                } else if self.targets.contains(&p) {
                    '.'
                } else {
                    ' '
                };
                line.push(c);
            }
            out.push(Line::from(line).fg(if row.starts_with('#') { BORDER } else { TEXT }));
        }
        out
    }
}
