//! The screens for making and playing your own games. The rules are in maker.rs.

use crate::look::*;
use crate::maker::{self, BOSS_HEALTH, Event, HATS, HEIGHT, HEROES, Level, MOST_LEVELS, Made, Moves, Run, STEP, State, Style, TILES, Tile, WIDTHS, WORLDS};
use eframe::egui::*;
use std::path::Path;

const WORLD_NAMES: [&str; WORLDS] = ["Meadow", "Night", "Desert", "Ice", "Candy", "Cave", "Space", "Jungle", "Lava"];
const HAT_NAMES: [&str; HATS] = ["No hat", "Cap", "Crown", "Top hat", "Bow", "Antenna"];
/// Sky at the top and bottom, hills, ground, and what grows on the ground.
const WORLD: [[Color32; 5]; WORLDS] = {
    const fn c(v: u32) -> Color32 {
        Color32::from_rgb((v >> 16) as u8, (v >> 8) as u8, v as u8)
    }
    [
        [c(0x6FC3F0), c(0xD6F0FA), c(0x8FCB9B), c(0x8A5A3B), c(0x5DB04C)],
        [c(0x0E1230), c(0x33336B), c(0x232654), c(0x3B3F6B), c(0x7A7FD1)],
        [c(0xF7B267), c(0xFCE5B8), c(0xE0A458), c(0xB5743C), c(0xE9C46A)],
        [c(0x8EC9E8), c(0xF0FAFF), c(0xBFE0EE), c(0x6E9FBF), c(0xF4FBFF)],
        [c(0xF7A6C8), c(0xFFE3EE), c(0xF2C0DA), c(0xA8577E), c(0xFF7BAC)],
        [c(0x17151C), c(0x2C2833), c(0x231F29), c(0x574E5F), c(0x7C7187)],
        [c(0x05060F), c(0x1B1440), c(0x2A1F5C), c(0x5A5F78), c(0xB9C0D8)],
        [c(0x2E8B7A), c(0xBFE8C2), c(0x3F9A5E), c(0x6B4A2F), c(0x2FA84F)],
        [c(0x2A0D12), c(0x7A2A1C), c(0x4A171A), c(0x3A2A30), c(0xF0642B)],
    ]
};
const HERO: [Color32; HEROES] = [
    Color32::from_rgb(230, 75, 70), Color32::from_rgb(70, 140, 235), Color32::from_rgb(70, 185, 105),
    Color32::from_rgb(245, 180, 50), Color32::from_rgb(165, 95, 220), Color32::from_rgb(240, 240, 245),
];
const GOLD: Color32 = Color32::from_rgb(255, 205, 60);
const DARK: Color32 = Color32::from_rgb(28, 28, 36);

type Told = Option<(String, Color32)>;

#[derive(Default)]
pub struct Studio {
    games: Option<Vec<Made>>,
    screen: Screen,
    /// A friend's code being pasted in. None while that box is closed.
    code: Option<String>,
    /// The game whose Delete was pressed once.
    sure: Option<String>,
    choosing: bool,
}

#[derive(Default)]
enum Screen {
    #[default]
    List,
    Edit(Box<Edit>),
    Play(Box<Play>),
}

struct Edit {
    game: Made,
    level: usize,
    tile: Tile,
    /// The first column in view.
    cam: f32,
    undo: Vec<(usize, Level)>,
    redo: Vec<(usize, Level)>,
    /// The level as it was before the line being drawn now.
    before: Option<Level>,
    last: Option<(i32, i32)>,
    sure: bool,
}

impl Edit {
    fn new(game: Made, level: usize) -> Edit {
        Edit { game, level, tile: Tile::Ground, cam: 0.0, undo: vec![], redo: vec![], before: None, last: None, sure: false }
    }
    fn remember(&mut self, old: Level) {
        self.undo.push((self.level, old));
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }
    /// Steps back, or forward again. Returns whether there was anything to do.
    fn step(&mut self, back: bool) -> bool {
        let (from, to) = if back { (&mut self.undo, &mut self.redo) } else { (&mut self.redo, &mut self.undo) };
        let Some((n, level)) = from.pop() else { return false };
        let Some(now) = self.game.levels.get_mut(n) else { return false };
        to.push((n, std::mem::replace(now, level)));
        self.level = n;
        true
    }
}

struct Bit {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    left: f32,
    color: Color32,
}

struct Play {
    game: Made,
    level: usize,
    run: Run,
    /// Time not yet played, shorter than one step.
    rest: f32,
    /// Time spent in the levels before this one.
    spent: f32,
    /// Trying out one level from the editor.
    trying: bool,
    /// From the first level to the last without starting over, so the time counts.
    whole: bool,
    bits: Vec<Bit>,
    say: (String, f32),
    paused: bool,
    /// Seconds since the level ended.
    ended: f32,
    record: bool,
    cam: f32,
}

impl Play {
    fn new(game: Made, level: usize, trying: bool) -> Play {
        let run = Run::new(&game, level, game.lives);
        let say = if !trying && game.levels.len() > 1 { (format!("Level {}", level + 1), 1.6) } else { (String::new(), 0.0) };
        Play { level, run, rest: 0.0, spent: 0.0, trying, whole: !trying && level == 0, bits: vec![], say, paused: false, ended: 0.0, record: false, cam: 0.0, game }
    }

    fn last(&self) -> bool {
        self.trying || self.level + 1 >= self.game.levels.len()
    }

    /// The button that goes on once a level has ended.
    fn go_on(&mut self) {
        match self.run.state {
            State::Playing => self.paused = false,
            State::Won if !self.last() => {
                self.spent += self.run.time;
                self.level += 1;
                self.run = Run::new(&self.game, self.level, self.run.lives);
                (self.say, self.ended, self.bits) = ((format!("Level {}", self.level + 1), 1.6), 0.0, vec![]);
            }
            State::Won => *self = Play::new(self.game.clone(), if self.trying { self.level } else { 0 }, self.trying),
            State::Over => {
                let (spent, trying) = (self.spent + self.run.time, self.trying);
                *self = Play { spent, whole: false, ..Play::new(self.game.clone(), self.level, trying) };
            }
        }
    }

    fn advance(&mut self, dt: f32, moves: Moves) {
        self.say.1 -= dt;
        self.bits.retain_mut(|b| {
            (b.x, b.y, b.vy, b.left) = (b.x + b.vx * dt, b.y + b.vy * dt, b.vy + 20.0 * dt, b.left - dt);
            b.left > 0.0
        });
        if self.run.state != State::Playing {
            self.ended += dt;
            return;
        }
        // After a hiccup the game slows down for a moment instead of jumping ahead.
        self.rest += dt.min(0.05);
        while self.rest >= STEP {
            self.rest -= STEP;
            self.run.step(moves);
        }
        for (event, x, y) in std::mem::take(&mut self.run.events) {
            let (color, many, force) = match event {
                Event::Coin => (GOLD, 7, 4.0),
                Event::Pick => (Color32::WHITE, 9, 5.0),
                Event::Beat => (Color32::from_rgb(190, 110, 200), 14, 6.0),
                Event::Hurt => (HERO[self.game.hero as usize], 18, 8.0),
                Event::Bounce | Event::Jump => (Color32::from_white_alpha(190), 5, 2.5),
                Event::NotYet => {
                    let left = self.run.total - self.run.coins;
                    self.say = (format!("Collect {} first", crate::core::plural(left, "more coin")), 1.0);
                    continue;
                }
                Event::BossFirst => {
                    self.say = ("Beat the boss first".into(), 1.0);
                    continue;
                }
                Event::Hit => (Color32::from_rgb(255, 150, 60), 16, 7.0),
            };
            for i in 0..many {
                let way = i as f32 / many as f32 * std::f32::consts::TAU + x;
                self.bits.push(Bit { x, y, vx: way.cos() * force, vy: way.sin() * force - 3.0, left: 0.5, color });
            }
        }
    }
}

impl Studio {
    /// Something of its own is open, so Escape goes back there and not to the library.
    pub fn inside(&self) -> bool {
        !matches!(self.screen, Screen::List)
    }
    pub fn playing(&self) -> bool {
        matches!(self.screen, Screen::Play(_))
    }

    pub fn back(&mut self) {
        self.screen = match std::mem::take(&mut self.screen) {
            Screen::Play(p) if p.trying => Screen::Edit(Box::new(Edit::new(p.game, p.level))),
            _ => Screen::List,
        };
        self.games = None;
    }

    /// The controller's Start or A button. While playing, Start holds the game.
    pub fn press(&mut self, start: bool) {
        if let Screen::Play(p) = &mut self.screen {
            if p.run.state != State::Playing || p.paused {
                if p.paused || p.ended > 0.5 {
                    p.go_on();
                }
            } else if start {
                p.paused = true;
            }
        }
    }

    #[cfg(feature = "shots")]
    pub fn test(&mut self, what: &str, data: &Path) {
        let (what, more) = what.split_once(':').unwrap_or((what, ""));
        match what {
            "new" => self.choosing = true,
            "paste" => self.code = Some(more.into()),
            "jump" | "explore" => {
                let mut g = Made { name: format!("Test {what}"), by: "Tester".into(), ..maker::starter(if what == "jump" { Style::Jump } else { Style::Explore }) };
                g.levels.push(Level::blank(g.style, 40));
                maker::save(data, &mut g).unwrap();
                self.screen = Screen::Edit(Box::new(Edit::new(g, 0)));
            }
            "level" => if let Screen::Edit(e) = &mut self.screen { e.level = more.parse().unwrap() },
            "hat" => if let Screen::Edit(e) = &mut self.screen { e.game.hat = more.parse().unwrap() },
            "limit" => if let Screen::Edit(e) = &mut self.screen { e.game.limit = more.parse().unwrap() },
            "world" => if let Screen::Edit(e) = &mut self.screen { e.game.world = more.parse().unwrap() },
            "play" => self.screen = match std::mem::take(&mut self.screen) {
                Screen::Edit(e) => Screen::Play(Box::new(Play::new(e.game, e.level, more == "try"))),
                s => s,
            },
            "win" => if let Screen::Play(p) = &mut self.screen { p.run.state = State::Won },
            "lose" => if let Screen::Play(p) = &mut self.screen { p.run.state = State::Over },
            "on" => self.press(true),
            _ => self.back(),
        }
    }

    pub fn show(&mut self, ui: &mut Ui, data: &Path, pad: Option<Moves>) -> Told {
        let mut told = None;
        match &mut self.screen {
            Screen::List => told = self.list(ui, data),
            Screen::Edit(e) => {
                let next = edit(ui, e, data, &mut told);
                match next {
                    Next::Stay => {}
                    Next::Back => self.back(),
                    Next::Try => self.screen = Screen::Play(Box::new(Play::new(e.game.clone(), e.level, true))),
                }
            }
            Screen::Play(p) => {
                if play(ui, p, data, pad, &mut told) {
                    self.back();
                }
            }
        }
        told
    }

    fn list(&mut self, ui: &mut Ui, data: &Path) -> Told {
        let mut told = None;
        let mut open = None;
        let games = self.games.get_or_insert_with(|| maker::load(data)).clone();
        ScrollArea::vertical().id_salt("made").auto_shrink(false).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 4.0);
            ui.label(RichText::new("Make a game").font(title(26.0)));
            ui.add(Label::new(RichText::new("Draw your own levels, play them here and send them to your friends. Games are only drawings and rules, so a game from someone else can't harm your PC.").color(dim_color())).wrap());
            ui.add_space(4.0);
            ui.horizontal_wrapped(|ui| {
                if button(ui, icon::ADD, "New game", Kind::Primary).clicked() {
                    (self.choosing, self.code) = (!self.choosing, None);
                }
                if button(ui, icon::DOWNLOAD, "Add a friend's game", Kind::Plain).clicked() {
                    (self.code, self.choosing) = (if self.code.is_some() { None } else { Some(String::new()) }, false);
                }
            });
            if self.choosing {
                ui.add_space(6.0);
                ui.label(RichText::new("What kind of game?").font(title(20.0)));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing = vec2(16.0, 14.0);
                    for (style, name, about) in [
                        (Style::Jump, "Jump and run", "Seen from the side. Jump over gaps and onto enemies."),
                        (Style::Explore, "Explore", "Seen from above. Find keys and open doors."),
                    ] {
                        let mut g = maker::starter(style);
                        let (rect, resp) = ui.allocate_exact_size(vec2(300.0, 206.0), Sense::click());
                        card(ui, rect, &resp, &g, 132.0);
                        ui.painter().text(rect.min + vec2(14.0, 142.0), Align2::LEFT_TOP, name, bold(15.0), ink_color());
                        let about = clipped(ui.painter(), about, body(12.5), dim_color(), 272.0, 2);
                        ui.painter().galley(rect.min + vec2(14.0, 163.0), about, dim_color());
                        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
                        if resp.on_hover_cursor(CursorIcon::PointingHand).clicked() {
                            let taken = |n: &str| games.iter().any(|g| g.name == n);
                            g.name = (1..).map(|n| if n == 1 { "My game".to_string() } else { format!("My game {n}") }).find(|n| !taken(n)).unwrap_or_default();
                            g.by = games.iter().find(|g| !g.received).map(|g| g.by.clone()).unwrap_or_default();
                            match maker::save(data, &mut g) {
                                Ok(()) => open = Some(Screen::Edit(Box::new(Edit::new(g, 0)))),
                                Err(e) => told = Some((e, BAD)),
                            }
                        }
                    }
                });
            }
            if let Some(code) = &mut self.code {
                ui.add_space(6.0);
                let mut add = false;
                ui.horizontal(|ui| {
                    if button(ui, icon::COPY, "Paste", Kind::Plain).clicked() {
                        code.clear();
                        ui.memory_mut(|m| m.request_focus(Id::unique("game-code")));
                        ui.ctx().send_viewport_cmd(ViewportCommand::RequestPaste);
                    }
                    let resp = field(ui, icon::GAME, "game-code", code, "Paste the code your friend sent you", (ui.available_width() - 90.0).min(560.0), 600_000);
                    let enter = resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                    add = ui.add_enabled_ui(!code.trim().is_empty(), |ui| button(ui, icon::ADD, "Add", Kind::Primary).clicked()).inner || enter && !code.trim().is_empty();
                });
                if add {
                    match Made::from_code(code).and_then(|mut g| maker::save(data, &mut g).map(|_| g)) {
                        Ok(g) => {
                            told = Some((format!("{} is added.", g.name), GOOD));
                            (self.code, self.games) = (None, None);
                        }
                        Err(e) => told = Some((e, BAD)),
                    }
                }
            }
            for (head, received) in [("Your games", false), ("From friends", true)] {
                let some: Vec<&Made> = games.iter().filter(|g| g.received == received).collect();
                if some.is_empty() {
                    if !received && !self.choosing {
                        ui.add_space(10.0);
                        note(ui, icon::TIP, accent_color(), "Press New game to start. You get a small finished game that you can change however you like.");
                    }
                    continue;
                }
                ui.add_space(12.0);
                ui.label(RichText::new(head).font(title(20.0)));
                let (gap, room) = (16.0, ui.available_width());
                let columns = ((room + gap) / (300.0 + gap)).floor().max(1.0);
                let width = (room - gap * (columns - 1.0)) / columns;
                ui.scope(|ui| {
                    ui.spacing_mut().item_spacing = vec2(gap, 14.0);
                    for row in some.chunks(columns as usize) {
                        ui.horizontal(|ui| {
                            for g in row {
                                if let Some(s) = self.made_card(ui, g, width, data, &mut told) {
                                    open = Some(s);
                                }
                            }
                        });
                    }
                });
            }
            ui.add_space(20.0);
        });
        if let Some(s) = open {
            (self.screen, self.choosing, self.code, self.sure) = (s, false, None, None);
        }
        told
    }

    fn made_card(&mut self, ui: &mut Ui, g: &Made, width: f32, data: &Path, told: &mut Told) -> Option<Screen> {
        let art = (width * 0.46).round();
        let (rect, resp) = ui.allocate_exact_size(vec2(width, art + 98.0), Sense::hover());
        if !ui.is_rect_visible(rect) {
            return None;
        }
        card(ui, rect, &resp, g, art);
        let x = rect.left() + 12.0;
        let name = clipped(ui.painter(), &g.name, bold(14.5), ink_color(), width - 24.0, 1);
        ui.painter().galley(pos2(x, rect.top() + art + 9.0), name, ink_color());
        let mut about = crate::core::plural(g.levels.len(), "level");
        if !g.by.is_empty() {
            about = format!("by {}  ·  {about}", g.by);
        }
        if let Some(b) = g.best {
            about = format!("{about}  ·  best {}", clock(b));
        }
        let about = clipped(ui.painter(), &about, body(12.5), dim_color(), width - 24.0, 1);
        ui.painter().galley(pos2(x, rect.top() + art + 30.0), about, dim_color());
        let spot = Rect::from_min_max(pos2(x, rect.bottom() - 44.0), rect.max - vec2(8.0, 9.0));
        let mut ui = ui.new_child(UiBuilder::new().id_salt(&g.id).max_rect(spot).layout(Layout::left_to_right(Align::Center)));
        ui.spacing_mut().item_spacing.x = 6.0;
        if self.sure.as_ref() == Some(&g.id) {
            if button(&mut ui, icon::DELETE, "Delete for good", Kind::Danger).clicked() {
                *told = Some(match maker::delete(data, &g.id) {
                    Ok(()) => (format!("{} is deleted.", g.name), GOOD),
                    Err(e) => (e, BAD),
                });
                (self.sure, self.games) = (None, None);
            }
            if button(&mut ui, "", "Keep it", Kind::Plain).clicked() {
                self.sure = None;
            }
            return None;
        }
        if button(&mut ui, icon::PLAY, "Play", Kind::Primary).clicked() {
            return Some(Screen::Play(Box::new(Play::new(g.clone(), 0, false))));
        }
        if button(&mut ui, icon::EDIT, "Edit", Kind::Plain).clicked() {
            return Some(Screen::Edit(Box::new(Edit::new(g.clone(), 0))));
        }
        if button(&mut ui, icon::COPY, "", Kind::Plain).on_hover_text("Copy its code to send to a friend").clicked() {
            *told = Some(share(&ui, g));
        }
        if button(&mut ui, icon::DELETE, "", Kind::Danger).on_hover_text("Delete this game").clicked() {
            self.sure = Some(g.id.clone());
        }
        None
    }
}

fn share(ui: &Ui, g: &Made) -> (String, Color32) {
    let code = g.code();
    let long = code.len() > 1900;
    ui.ctx().copy_text(code);
    let how = "Your friend pastes it under Add a friend's game.";
    (if long { format!("Copied. The code is long, so Discord sends it as a text file. {how}") } else { format!("Copied. Paste it in a chat. {how}") }, GOOD)
}

fn clock(seconds: f32) -> String {
    let tenths = (seconds * 10.0) as u32;
    format!("{}:{:02}.{}", tenths / 600, tenths / 10 % 60, tenths % 10)
}

fn card(ui: &Ui, rect: Rect, resp: &Response, g: &Made, art: f32) {
    let line = if resp.hovered() { accent_color() } else { line_color() };
    ui.painter().rect_filled(rect, 8.0, card_color());
    let room = Rect::from_min_size(rect.min + vec2(1.0, 1.0), vec2(rect.width() - 2.0, art));
    let size = art / HEIGHT as f32;
    let start = (0..g.levels[0].width).find(|x| (0..HEIGHT).any(|y| g.levels[0].at(*x, y) == Tile::Start)).unwrap_or(0) as f32;
    let cam = (start - 4.0).clamp(0.0, (g.levels[0].width as f32 - room.width() / size).max(0.0));
    scene(&ui.painter().with_clip_rect(room.intersect(ui.clip_rect())), room, &g.levels[0], g, cam, size, 0.0, true);
    ui.painter().rect_stroke(rect, 8.0, Stroke::new(1.0, line), StrokeKind::Inside);
    focus_ring(ui, resp, rect);
}

// -------------------------------------------------------------------------- the editor

enum Next {
    Stay,
    Back,
    Try,
}

fn edit(ui: &mut Ui, e: &mut Edit, data: &Path, told: &mut Told) -> Next {
    let mut next = Next::Stay;
    let mut changed = false;
    let was = e.game.clone();
    ui.horizontal(|ui| {
        if button(ui, icon::BACK, "My games", Kind::Plain).clicked() {
            next = Next::Back;
        }
        let room = (ui.available_width() - 330.0).clamp(120.0, 380.0);
        field(ui, icon::EDIT, "game-name", &mut e.game.name, "Name your game", room, 40);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if button(ui, icon::PLAY, "Try it", Kind::Primary).clicked() {
                next = Next::Try;
            }
            if button(ui, icon::COPY, "Share", Kind::Plain).on_hover_text("Copy its code to send to a friend").clicked() {
                *told = Some(share(ui, &e.game));
            }
        });
    });
    ui.add_space(4.0);
    let typing = ui.ctx().text_edit_focused();
    let (undo, redo) = ui.input(|i| {
        let ctrl = i.modifiers.command && !typing;
        (ctrl && !i.modifiers.shift && i.key_pressed(Key::Z), ctrl && (i.key_pressed(Key::Y) || i.modifiers.shift && i.key_pressed(Key::Z)))
    });
    if undo || redo {
        changed |= e.step(undo);
    }

    let all = ui.available_rect_before_wrap();
    let side = Rect::from_min_max(pos2(all.right() - 236.0, all.top()), all.max - vec2(0.0, 8.0));
    let left = Rect::from_min_max(all.min, pos2(side.left() - 14.0, all.bottom() - 8.0));

    // The pieces to draw with, below the level.
    let (cell, gap) = (42.0, 5.0);
    let row = (((left.width() + gap) / (cell + gap)).floor() as usize).max(1);
    let style = e.game.style;
    let pieces: Vec<(Tile, &str, &str)> = std::iter::once((Tile::Empty, "Eraser", "Takes a piece away. The right mouse button always erases."))
        .chain(TILES.iter().filter(|t| t.0.fits(style)).map(|t| (t.0, t.2, t.3))).collect();
    let rows = pieces.len().div_ceil(row);
    let tools = rows as f32 * (cell + gap) + 26.0;
    let map = 30.0;
    let size = ((left.height() - tools - map - 12.0) / HEIGHT as f32).clamp(12.0, 46.0).floor();
    let canvas = Rect::from_min_size(left.min, vec2(left.width(), size * HEIGHT as f32));
    let seen = canvas.width() / size;
    let width = e.game.levels[e.level].width as f32;
    let furthest = (width - seen).max(0.0);

    let resp = ui.interact(canvas, Id::unique("level"), Sense::click_and_drag());
    // Asked before reading the input: egui locks up when one question is inside another.
    let (over, idle) = (resp.contains_pointer(), ui.memory(|m| m.focused()).is_none());
    let (wheel, keys) = ui.input(|i| {
        let wheel = if over { i.smooth_scroll_delta().x + i.smooth_scroll_delta().y } else { 0.0 };
        let held = |a, b| (i.key_down(a) || i.key_down(b)) as i32 as f32;
        let keys = if typing || i.modifiers.command || !idle { 0.0 } else { held(Key::ArrowRight, Key::D) - held(Key::ArrowLeft, Key::A) };
        (wheel, keys * i.stable_dt.min(0.05))
    });
    if keys != 0.0 {
        ui.ctx().request_repaint();
    }
    e.cam = (e.cam - wheel / size + keys * 28.0).clamp(0.0, furthest);

    // Drawing. A fast mouse skips squares, so the ones in between are filled in.
    let erase = resp.dragged_by(PointerButton::Secondary) || resp.clicked_by(PointerButton::Secondary);
    let down = ui.input(|i| i.pointer.any_down());
    let spot = |p: Pos2, cam: f32| (((p.x - canvas.left()) / size + cam).floor() as i32, ((p.y - canvas.top()) / size).floor() as i32);
    let drawing = resp.is_pointer_button_down_on() || resp.dragged() || resp.clicked() || erase;
    if let Some(p) = resp.interact_pointer_pos().filter(|_| drawing) {
        let erase = erase || ui.input(|i| i.pointer.secondary_down());
        let to = spot(p, e.cam);
        let from = e.last.unwrap_or(to);
        let steps = (to.0 - from.0).abs().max((to.1 - from.1).abs()).max(1);
        let tile = if erase { Tile::Empty } else { e.tile };
        for i in 0..=steps {
            let at = |a: i32, b: i32| a + ((b - a) as f32 * i as f32 / steps as f32).round() as i32;
            let (x, y) = (at(from.0, to.0), at(from.1, to.1));
            if x >= 0 && y >= 0 {
                let before = e.before.is_none().then(|| e.game.levels[e.level].clone());
                if e.game.levels[e.level].draw(x as usize, y as usize, tile) && before.is_some() {
                    e.before = before;
                }
            }
        }
        e.last = Some(to);
        // Drawing at the edge moves the level along.
        let push = if p.x > canvas.right() - size { 1.0 } else if p.x < canvas.left() + size { -1.0 } else { 0.0 };
        if resp.dragged() && push != 0.0 && furthest > 0.0 {
            e.cam = (e.cam + push * ui.input(|i| i.stable_dt).min(0.05) * 14.0).clamp(0.0, furthest);
            ui.ctx().request_repaint();
        }
    }
    if !down {
        e.last = None;
        if let Some(old) = e.before.take() {
            e.remember(old);
            changed = true;
        }
    }

    let painter = ui.painter().with_clip_rect(canvas.intersect(ui.clip_rect()));
    let time = ui.input(|i| i.time) as f32;
    let level = &e.game.levels[e.level];
    scene(&painter, canvas, level, &e.game, e.cam, size, time, true);
    let faint = Stroke::new(1.0, Color32::from_black_alpha(26));
    for i in 0..=seen.ceil() as i32 {
        let x = canvas.left() + (i as f32 - e.cam.fract()) * size;
        painter.vline(x, canvas.y_range(), faint);
    }
    for y in 0..=HEIGHT {
        painter.hline(canvas.x_range(), canvas.top() + y as f32 * size, faint);
    }
    if let Some(p) = resp.hover_pos() {
        let (x, y) = spot(p, e.cam);
        if x < level.width as i32 && (0..HEIGHT as i32).contains(&y) {
            let r = Rect::from_min_size(pos2(canvas.left() + (x as f32 - e.cam) * size, canvas.top() + y as f32 * size), Vec2::splat(size));
            painter.rect(r, 2.0, Color32::from_white_alpha(50), Stroke::new(2.0, Color32::WHITE), StrokeKind::Inside);
        }
        ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
    }
    ui.painter().rect_stroke(canvas, 4.0, Stroke::new(1.0, line_color()), StrokeKind::Outside);
    ui.ctx().request_repaint_after_secs(0.05);

    // The whole level, small. Press it to go there.
    let strip = Rect::from_min_size(canvas.left_bottom() + vec2(0.0, 7.0), vec2(left.width(), map - 6.0));
    ui.painter().rect_filled(strip, 4.0, card_color());
    let (sx, sy) = (strip.width() / width, strip.height() / HEIGHT as f32);
    for x in 0..level.width {
        for y in 0..HEIGHT {
            let color = match level.at(x, y) {
                Tile::Empty => continue,
                Tile::Ground | Tile::Platform | Tile::Door | Tile::Mover | Tile::Lift => dim_color(),
                Tile::Start => HERO[e.game.hero as usize],
                Tile::Goal => GOOD,
                Tile::Coin | Tile::Key => GOLD,
                _ => BAD,
            };
            ui.painter().rect_filled(Rect::from_min_size(strip.min + vec2(x as f32 * sx, y as f32 * sy), vec2(sx, sy)), 0.0, color);
        }
    }
    if furthest > 0.0 {
        let window = Rect::from_min_size(strip.min + vec2(e.cam * sx, 0.0), vec2(seen * sx, strip.height()));
        ui.painter().rect_stroke(window, 3.0, Stroke::new(2.0, ink_color()), StrokeKind::Inside);
        let drag = ui.interact(strip, Id::unique("level-map"), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
        if let Some(p) = drag.interact_pointer_pos() {
            e.cam = ((p.x - strip.left()) / sx - seen / 2.0).clamp(0.0, furthest);
        }
    }

    let top = strip.bottom() + 8.0;
    for (i, (tile, name, _)) in pieces.iter().copied().enumerate() {
        let r = Rect::from_min_size(pos2(left.left() + (i % row) as f32 * (cell + gap), top + (i / row) as f32 * (cell + gap)), Vec2::splat(cell));
        let resp = ui.interact(r, Id::unique(("piece", i)), Sense::click());
        let on = e.tile == tile;
        ui.painter().rect(r, 6.0, if on || resp.hovered() { raised_color() } else { card_color() }, Stroke::new(if on { 2.0 } else { 1.0 }, if on { accent_color() } else { line_color() }), StrokeKind::Inside);
        let inner = Rect::from_center_size(r.center(), Vec2::splat(26.0));
        if tile == Tile::Empty {
            ui.painter().text(r.center(), Align2::CENTER_CENTER, icon::DELETE, icons(16.0), ink_color());
        } else {
            piece(ui.painter(), tile, inner, &e.game, 0.0, false);
        }
        focus_ring(ui, &resp, r);
        resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
        if resp.on_hover_text(name).on_hover_cursor(CursorIcon::PointingHand).clicked() {
            e.tile = tile;
        }
    }
    if let Some((_, name, about)) = pieces.iter().find(|p| p.0 == e.tile) {
        let text = clipped(ui.painter(), &format!("{name}: {about}"), body(13.0), dim_color(), left.width(), 1);
        ui.painter().galley(pos2(left.left(), top + rows as f32 * (cell + gap)), text, dim_color());
    }

    ui.scope_builder(UiBuilder::new().max_rect(side), |ui| {
        ScrollArea::vertical().id_salt("game-settings").auto_shrink(false).show(ui, |ui| changed |= settings(ui, e));
    });
    // Everything is kept at once, so there is nothing to forget.
    if changed || (e.game != was && e.before.is_none()) {
        if let Err(why) = maker::save(data, &mut e.game) {
            *told = Some((why, BAD));
        }
    }
    next
}

fn settings(ui: &mut Ui, e: &mut Edit) -> bool {
    let mut changed = false;
    let head = |ui: &mut Ui, text: &str| {
        ui.add_space(5.0);
        ui.label(RichText::new(text).color(dim_color()).font(bold(12.0)));
    };
    ui.spacing_mut().item_spacing.y = 5.0;
    ui.horizontal(|ui| {
        if ui.add_enabled_ui(!e.undo.is_empty(), |ui| button(ui, icon::UNDO, "Undo", Kind::Plain).on_hover_text("Ctrl+Z").clicked()).inner {
            changed |= e.step(true);
        }
        if ui.add_enabled_ui(!e.redo.is_empty(), |ui| button(ui, "", "Redo", Kind::Plain).on_hover_text("Ctrl+Y").clicked()).inner {
            changed |= e.step(false);
        }
    });
    head(ui, "LEVELS");
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(4.0, 4.0);
        for n in 0..e.game.levels.len() {
            let label = (n + 1).to_string();
            if choice(ui, e.level, &[(n, label.as_str())]).is_some() {
                (e.level, e.cam, e.sure) = (n, 0.0, false);
            }
        }
        if e.game.levels.len() < MOST_LEVELS && button(ui, icon::ADD, "", Kind::Plain).on_hover_text("Add a level").clicked() {
            e.game.levels.push(Level::blank(e.game.style, 40));
            (e.level, e.cam, e.sure) = (e.game.levels.len() - 1, 0.0, false);
        }
    });
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        let width = e.game.levels[e.level].width;
        let mut to = width;
        if ui.add_enabled_ui(width > WIDTHS.0, |ui| button(ui, "", "–", Kind::Plain).on_hover_text("Shorter").clicked()).inner {
            to -= 10.min(width - WIDTHS.0);
        }
        ui.label(format!("{width} long"));
        if ui.add_enabled_ui(width < WIDTHS.1, |ui| button(ui, "", "+", Kind::Plain).on_hover_text("Longer").clicked()).inner {
            to += 10;
        }
        if to != width {
            let old = e.game.levels[e.level].clone();
            e.game.levels[e.level].resize(to);
            e.remember(old);
        }
    });
    if e.game.levels.len() > 1 && button(ui, icon::DELETE, if e.sure { "Press again to delete" } else { "Delete this level" }, Kind::Danger).clicked() {
        e.sure = !e.sure;
        if !e.sure {
            e.game.levels.remove(e.level);
            // The steps to undo count levels by number, and those have moved.
            (e.undo, e.redo) = (vec![], vec![]);
            (e.level, e.cam) = (e.level.min(e.game.levels.len() - 1), 0.0);
        }
    }
    let g = &mut e.game;
    head(ui, "WORLD");
    swatches(ui, "world", &mut g.world, WORLDS, |p, r, n| {
        fade(p, r.shrink(2.0), [WORLD[n][0], WORLD[n][0], WORLD[n][1], WORLD[n][1]]);
        p.rect_filled(Rect::from_min_max(pos2(r.left() + 2.0, r.bottom() - 9.0), r.max - vec2(2.0, 2.0)), 0.0, WORLD[n][4]);
        WORLD_NAMES[n]
    });
    head(ui, "PLAYER");
    swatches(ui, "hero", &mut g.hero, HEROES, |p, r, n| {
        hero(p, r.center(), r.width() * 0.62, HERO[n], 0, 1.0, 0.0);
        ["Red", "Blue", "Green", "Yellow", "Purple", "White"][n]
    });
    let color = HERO[g.hero as usize];
    swatches(ui, "hat", &mut g.hat, HATS, |p, r, n| {
        hero(p, r.center() + vec2(0.0, 4.0), r.width() * 0.5, color, n as u8, 1.0, 0.0);
        HAT_NAMES[n]
    });
    head(ui, "SPEED");
    ui.horizontal(|ui| {
        if let Some(n) = choice(ui, g.speed, &[(0, "Slow"), (1, "Normal"), (2, "Fast")]) {
            g.speed = n;
        }
    });
    if g.style == Style::Jump {
        head(ui, "JUMP");
        ui.horizontal(|ui| {
            if let Some(n) = choice(ui, g.jump, &[(0, "Low"), (1, "Normal"), (2, "High")]) {
                g.jump = n;
            }
        });
    }
    head(ui, "LIVES");
    ui.horizontal(|ui| {
        if let Some(n) = choice(ui, g.lives, &[(1, "1"), (3, "3"), (5, "5"), (9, "9")]) {
            g.lives = n;
        }
    });
    head(ui, "TIME FOR EACH LEVEL");
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        if let Some(n) = choice(ui, g.limit, &[(0, "No limit"), (30, "0:30"), (60, "1:00"), (120, "2:00")]) {
            g.limit = n;
        }
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        if switch(ui, g.all_coins, "Collect every coin to finish") {
            g.all_coins = !g.all_coins;
        }
        ui.add(Label::new(RichText::new("Collect every coin to finish").font(body(13.0))).wrap());
    });
    head(ui, "MADE BY");
    field(ui, icon::PERSON, "game-by", &mut g.by, "Your name", ui.available_width() - 6.0, 24);
    ui.add(Label::new(RichText::new("Friends you share it with see this name.").color(dim_color()).font(body(12.0))).wrap());
    ui.add_space(8.0);
    changed
}

fn swatches(ui: &mut Ui, id: &str, now: &mut u8, many: usize, paint: impl Fn(&Painter, Rect, usize) -> &'static str) {
    for first in (0..many).step_by(6) {
      ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 4.0;
        for n in first..(first + 6).min(many) {
            let (r, resp) = ui.push_id((id, n), |ui| ui.allocate_exact_size(Vec2::splat(34.0), Sense::click())).inner;
            ui.painter().rect_filled(r, 6.0, card_color());
            let name = paint(ui.painter(), r, n);
            let on = *now as usize == n;
            ui.painter().rect_stroke(r, 6.0, Stroke::new(if on { 2.5 } else { 1.0 }, if on { accent_color() } else { line_color() }), StrokeKind::Inside);
            focus_ring(ui, &resp, r);
            resp.widget_info(|| WidgetInfo::labeled(Role::Button, true, name));
            if resp.on_hover_text(name).on_hover_cursor(CursorIcon::PointingHand).clicked() {
                *now = n as u8;
            }
        }
      });
    }
}

// -------------------------------------------------------------------------- playing

/// Returns true when the player leaves.
fn play(ui: &mut Ui, p: &mut Play, data: &Path, pad: Option<Moves>, told: &mut Told) -> bool {
    let mut leave = false;
    ui.horizontal(|ui| {
        leave = button(ui, icon::BACK, if p.trying { "Back to the editor" } else { "My games" }, Kind::Plain).clicked();
        ui.add(Label::new(RichText::new(&p.game.name).font(title(20.0))).truncate());
    });
    ui.add_space(4.0);
    let area = ui.available_rect_before_wrap();
    let area = Rect::from_min_max(area.min, area.max - vec2(0.0, 34.0));
    let size = (area.height() / HEIGHT as f32).min(area.width() / 16.0).max(8.0);
    let canvas = Rect::from_center_size(area.center(), vec2(area.width().min(p.run.level.width as f32 * size), size * HEIGHT as f32));
    let id = Id::unique("play");
    let resp = ui.interact(canvas, id, Sense::click());
    // Keeps the arrow keys and Tab from jumping between buttons.
    ui.memory_mut(|m| {
        m.request_focus(id);
        m.set_focus_lock_filter(id, EventFilter { tab: true, horizontal_arrows: true, vertical_arrows: true, escape: false });
    });

    let (moves, dt, focused, go, hold, again) = ui.input(|i| {
        let held = |keys: &[Key]| keys.iter().any(|k| i.key_down(*k)) as i32 as f32;
        let m = Moves {
            x: held(&[Key::ArrowRight, Key::D]) - held(&[Key::ArrowLeft, Key::A]),
            y: held(&[Key::ArrowDown, Key::S]) - held(&[Key::ArrowUp, Key::W]),
            jump: [Key::Space, Key::ArrowUp, Key::W].iter().any(|k| i.key_down(*k)),
        };
        (m, i.stable_dt, i.viewport().focused.unwrap_or(true), i.key_pressed(Key::Space) || i.key_pressed(Key::Enter), i.key_pressed(Key::P), i.key_pressed(Key::R))
    });
    let moves = match pad {
        Some(m) if m.x.abs() > 0.1 || m.y.abs() > 0.1 || m.jump => Moves { jump: m.jump || moves.jump, ..m },
        _ => moves,
    };
    let going = p.run.state == State::Playing;
    if going && (hold || !focused && !cfg!(feature = "shots")) {
        p.paused = !focused || !p.paused;
    } else if go && (p.paused || !going && p.ended > 0.5) {
        p.go_on();
    } else if again && (going || p.ended > 0.3) {
        let (spent, trying) = (p.spent + p.run.time, p.trying);
        let first = p.level == 0;
        *p = Play { spent: if first { 0.0 } else { spent }, whole: first && !trying, ..Play::new(p.game.clone(), p.level, trying) };
    }
    if !p.paused {
        p.advance(dt, moves);
    }
    if p.run.state == State::Won && p.last() && p.whole {
        // Counted once, when the last level is won.
        p.whole = false;
        let time = p.spent + p.run.time;
        if p.game.best.is_none_or(|b| time < b) {
            p.record = p.game.best.is_some();
            p.game.best = Some(time);
            if let Err(e) = maker::save(data, &mut p.game) {
                *told = Some((e, BAD));
            }
        }
    }

    // The view follows softly and stops at the ends.
    let seen = canvas.width() / size;
    let furthest = (p.run.level.width as f32 - seen).max(0.0);
    let want = (p.run.x + p.run.facing * 1.5 - seen / 2.0).clamp(0.0, furthest);
    p.cam = if p.run.time < STEP * 3.0 { want } else { (p.cam + (want - p.cam) * (dt * 6.0).min(1.0)).clamp(0.0, furthest) };

    let painter = ui.painter().with_clip_rect(canvas.intersect(ui.clip_rect()));
    let time = p.spent + p.run.time;
    scene(&painter, canvas, &p.run.level, &p.game, p.cam, size, time, false);
    let at = |x: f32, y: f32| pos2(canvas.left() + (x - p.cam) * size, canvas.top() + y * size);
    for m in &p.run.rides {
        for n in 0..m.long {
            let kind = if m.up { Tile::Lift } else { Tile::Mover };
            piece(&painter, kind, Rect::from_min_size(at(m.x + n as f32, m.y), Vec2::splat(size)), &p.game, time, false);
        }
    }
    for f in &p.run.foes {
        if f.kind != Tile::Boss {
            piece(&painter, f.kind, Rect::from_center_size(at(f.x, f.y), Vec2::splat(size)), &p.game, time, f.way > 0.0);
            continue;
        }
        // Flickers while it is dazed and can't hurt anyone.
        if f.dazed == 0.0 || (time * 14.0) as i32 % 2 == 0 {
            piece(&painter, f.kind, Rect::from_center_size(at(f.x, f.y), Vec2::splat(size * 1.85)), &p.game, time, f.way > 0.0);
        }
        for n in 0..BOSS_HEALTH {
            let spot = at(f.x, f.y) + vec2((n as f32 - 1.0) * size * 0.45, -size * 1.25);
            painter.circle_filled(spot, size * 0.17, Color32::from_black_alpha(150));
            if n < f.health {
                painter.circle_filled(spot, size * 0.12, Color32::from_rgb(240, 70, 90));
            }
        }
    }
    let blink = p.run.safe > 0.0 && (p.run.time * 12.0) as i32 % 2 == 0;
    if p.run.state != State::Over && !blink {
        let stretch = if p.game.style == Style::Jump { (p.run.vy * 0.012).clamp(-0.14, 0.14) } else { 0.0 };
        let step = if p.run.vx.abs() + if p.game.style == Style::Explore { p.run.vy.abs() } else { 0.0 } > 0.5 { (time * 16.0).sin() * 0.06 } else { 0.0 };
        hero(&painter, at(p.run.x, p.run.y), size * 0.8, HERO[p.game.hero as usize], p.game.hat, p.run.facing, stretch.abs() + step);
    }
    for b in &p.bits {
        painter.circle_filled(at(b.x, b.y), size * 0.1 * (b.left * 2.0), b.color);
    }
    ui.painter().rect_stroke(canvas, 4.0, Stroke::new(1.0, line_color()), StrokeKind::Outside);

    // Lives, coins and time.
    let mut x = canvas.left() + 14.0;
    let y = canvas.top() + 20.0;
    let mut show = |tile: Tile, text: String| {
        let g = painter.layout_no_wrap(text, bold(17.0), Color32::WHITE);
        let back = Rect::from_min_size(pos2(x - 6.0, y - 14.0), vec2(g.size().x + 40.0, 28.0));
        painter.rect_filled(back, 14.0, Color32::from_black_alpha(130));
        piece(&painter, tile, Rect::from_center_size(pos2(x + 9.0, y), Vec2::splat(20.0)), &p.game, 0.0, false);
        painter.galley(pos2(x + 23.0, y - g.size().y / 2.0), g, Color32::WHITE);
        x = back.right() + 14.0;
    };
    show(Tile::Heart, p.run.lives.to_string());
    if p.run.total > 0 {
        show(Tile::Coin, format!("{} / {}", p.run.coins, p.run.total));
    }
    if p.run.keys > 0 {
        show(Tile::Key, p.run.keys.to_string());
    }
    // With a limit it counts down, and turns red near the end.
    let left = p.run.limit - p.run.time;
    let (text, color) = if p.run.limit > 0.0 { (format!("{} left", clock(left.max(0.0))), if left < 10.0 { Color32::from_rgb(255, 120, 110) } else { Color32::WHITE }) } else { (clock(time), Color32::WHITE) };
    let g = painter.layout_no_wrap(text, bold(17.0), color);
    let back = Rect::from_min_size(pos2(canvas.right() - g.size().x - 32.0, y - 14.0), vec2(g.size().x + 24.0, 28.0));
    painter.rect_filled(back, 14.0, Color32::from_black_alpha(130));
    painter.galley(pos2(back.left() + 12.0, y - g.size().y / 2.0), g, color);

    let help = if p.game.style == Style::Jump { "Arrow keys or A D to move  ·  Space to jump  ·  P pause  ·  R restart  ·  Esc leave" } else { "Arrow keys or W A S D to move  ·  P pause  ·  R restart  ·  Esc leave" };
    let help = clipped(ui.painter(), help, body(13.0), dim_color(), area.width(), 1);
    ui.painter().galley(pos2(area.center().x - help.size().x / 2.0, area.bottom() + 9.0), help, dim_color());

    let over = match p.run.state {
        State::Playing if p.paused => Some(("Paused".to_string(), String::new(), "Go on")),
        State::Playing => None,
        State::Won if p.last() => {
            let coins = if p.run.total > 0 { format!("  ·  {} of {} coins", p.run.coins, p.run.total) } else { String::new() };
            Some((if p.record { "New best time!" } else { "You made it!" }.to_string(), format!("{}{coins}", clock(time)), "Play again"))
        }
        State::Won => Some((format!("Level {} done", p.level + 1), clock(time), "Next level")),
        State::Over => Some((if p.run.too_late() { "Time's up" } else { "Game over" }.to_string(), format!("You got to {}", clock(time)), "Try again")),
    };
    if let Some((head, about, yes)) = over {
        painter.rect_filled(canvas, 4.0, Color32::from_black_alpha(if p.paused { 150 } else { (p.ended * 400.0).min(150.0) as u8 }));
        let c = canvas.center();
        painter.text(c - vec2(0.0, 46.0), Align2::CENTER_CENTER, head, title(34.0), Color32::WHITE);
        painter.text(c - vec2(0.0, 12.0), Align2::CENTER_CENTER, about, body(16.0), Color32::from_white_alpha(220));
        let spot = Rect::from_center_size(c + vec2(0.0, 28.0), vec2(300.0, 40.0));
        let mut child = ui.new_child(UiBuilder::new().max_rect(spot).layout(Layout::top_down(Align::Center)));
        if button(&mut child, icon::PLAY, yes, Kind::Primary).clicked() {
            p.go_on();
        }
        painter.text(c + vec2(0.0, 62.0), Align2::CENTER_CENTER, "or press Space", body(13.0), Color32::from_white_alpha(170));
    } else if p.say.1 > 0.0 {
        let g = painter.layout_no_wrap(p.say.0.clone(), title(26.0), Color32::WHITE);
        let spot = Rect::from_center_size(canvas.center() - vec2(0.0, size * 3.0), g.size() + vec2(40.0, 18.0));
        painter.rect_filled(spot, 10.0, Color32::from_black_alpha(150));
        painter.galley(spot.center() - g.size() / 2.0, g, Color32::WHITE);
    }
    let _ = resp;
    if !p.paused {
        ui.ctx().request_repaint();
    }
    leave
}

// -------------------------------------------------------------------------- drawing

/// Paints the part of a level that is in view. `whole` includes the player and the enemies.
#[allow(clippy::too_many_arguments)]
fn scene(p: &Painter, area: Rect, level: &Level, g: &Made, cam: f32, size: f32, time: f32, whole: bool) {
    let w = &WORLD[g.world as usize % WORLDS];
    let (first, last) = (cam.floor().max(0.0) as usize, ((cam + area.width() / size).ceil() as usize).min(level.width));
    let at = |x: usize, y: usize| Rect::from_min_size(pos2(area.left() + (x as f32 - cam) * size, area.top() + y as f32 * size), Vec2::splat(size));
    if g.style == Style::Jump {
        fade(p, area, [w[0], w[0], w[1], w[1]]);
        // Hills further away move slower.
        let far = size * 9.0;
        for n in 0..(area.width() / far) as i32 + 3 {
            let shift = (cam * size * 0.35) % far;
            let c = pos2(area.left() + n as f32 * far - shift, area.bottom() - size * 1.2);
            p.circle_filled(c, size * 5.0, w[2]);
            p.circle_filled(c + vec2(far * 0.5, size * 1.5), size * 4.6, w[2].gamma_multiply(0.85));
        }
    } else {
        let floor = w[1].lerp_to_gamma(w[2], 0.55);
        p.rect_filled(area, 0.0, floor);
        for y in 0..HEIGHT {
            for x in (first..last).filter(|x| (x + y) % 2 == 0) {
                p.rect_filled(at(x, y), 0.0, Color32::from_black_alpha(12));
            }
        }
    }
    for y in 0..HEIGHT {
        for x in first..last {
            let t = level.at(x, y);
            let r = at(x, y);
            match t {
                Tile::Empty => {}
                Tile::Ground => {
                    p.rect_filled(r.expand(0.4), 0.0, w[3]);
                    if y == 0 || level.at(x, y - 1) != Tile::Ground {
                        let top = Rect::from_min_size(r.min, vec2(size, size * if g.style == Style::Jump { 0.26 } else { 0.4 }));
                        p.rect_filled(top.expand2(vec2(0.4, 0.0)), 0.0, w[4]);
                    } else if (x * 7 + y * 13) % 5 == 0 {
                        p.rect_filled(Rect::from_center_size(r.center(), vec2(size * 0.3, size * 0.16)), size * 0.05, Color32::from_black_alpha(35));
                    }
                }
                Tile::Start | Tile::Walker | Tile::Bat | Tile::Ghost if !whole => {}
                // Drawn as big as it is in the game, standing on its square.
                Tile::Boss => {
                    let big = size * 1.85;
                    let c = if g.style == Style::Jump { pos2(r.center().x, r.bottom() - big / 2.0) } else { r.center() };
                    piece(p, t, Rect::from_center_size(c, Vec2::splat(big)), g, time, false);
                }
                _ => piece(p, t, r, g, time + x as f32 * 0.3, false),
            }
        }
    }
}

/// One piece, filling `r`.
fn piece(p: &Painter, tile: Tile, r: Rect, g: &Made, time: f32, right: bool) {
    let (s, c) = (r.width(), r.center());
    let at = |x: f32, y: f32| r.min + vec2(x * s, y * s);
    let shape = |points: &[(f32, f32)], color: Color32| {
        p.add(Shape::convex_polygon(points.iter().map(|(x, y)| at(*x, *y)).collect(), color, Stroke::NONE));
    };
    let block = |x0: f32, y0: f32, x1: f32, y1: f32, round: f32, color: Color32| {
        p.rect_filled(Rect::from_min_max(at(x0, y0), at(x1, y1)), round * s, color);
    };
    let eyes = |y: f32, big: f32| {
        let shift = if right { 0.08 } else { -0.08 };
        for x in [0.36, 0.64] {
            p.circle_filled(at(x, y), big * s, Color32::WHITE);
            p.circle_filled(at(x + shift * 0.6, y), big * 0.55 * s, DARK);
        }
    };
    let w = &WORLD[g.world as usize % WORLDS];
    match tile {
        Tile::Empty => {}
        Tile::Ground => {
            block(0.0, 0.0, 1.0, 1.0, 0.1, w[3]);
            block(0.0, 0.0, 1.0, 0.3, 0.1, w[4]);
        }
        Tile::Platform => {
            block(0.0, 0.0, 1.0, 0.3, 0.08, Color32::from_rgb(196, 142, 84));
            block(0.0, 0.2, 1.0, 0.3, 0.0, Color32::from_rgb(140, 95, 52));
        }
        Tile::Mover | Tile::Lift => {
            block(0.0, 0.0, 1.0, 0.32, 0.08, Color32::from_rgb(96, 128, 190));
            block(0.0, 0.22, 1.0, 0.32, 0.0, Color32::from_rgb(62, 86, 140));
            let mark = Color32::from_rgb(214, 228, 255);
            if tile == Tile::Mover {
                shape(&[(0.36, 0.05), (0.36, 0.19), (0.2, 0.12)], mark);
                shape(&[(0.64, 0.05), (0.64, 0.19), (0.8, 0.12)], mark);
            } else {
                shape(&[(0.24, 0.17), (0.44, 0.17), (0.34, 0.04)], mark);
                shape(&[(0.56, 0.05), (0.76, 0.05), (0.66, 0.18)], mark);
            }
        }
        Tile::Boss => {
            let step = (time * 9.0).sin() * 0.03;
            let skin = Color32::from_rgb(196, 58, 62);
            block(0.16, 0.86 + step, 0.4, 0.99, 0.05, DARK);
            block(0.6, 0.86 - step, 0.84, 0.99, 0.05, DARK);
            shape(&[(0.1, 0.34), (0.04, 0.0), (0.34, 0.2)], Color32::from_rgb(240, 226, 196));
            shape(&[(0.9, 0.34), (0.96, 0.0), (0.66, 0.2)], Color32::from_rgb(240, 226, 196));
            block(0.06, 0.16, 0.94, 0.9, 0.22, skin);
            block(0.2, 0.62, 0.8, 0.84, 0.1, Color32::from_rgb(150, 38, 46));
            eyes(0.44, 0.11);
            shape(&[(0.2, 0.26), (0.46, 0.36), (0.46, 0.41), (0.2, 0.33)], DARK);
            shape(&[(0.8, 0.26), (0.54, 0.36), (0.54, 0.41), (0.8, 0.33)], DARK);
            for x in [0.28, 0.44, 0.6] {
                shape(&[(x, 0.64), (x + 0.12, 0.64), (x + 0.06, 0.75)], Color32::WHITE);
            }
        }
        Tile::Spikes => {
            for n in 0..3 {
                let x = n as f32 / 3.0;
                shape(&[(x, 1.0), (x + 0.167, 0.35), (x + 0.333, 1.0)], Color32::from_rgb(214, 220, 228));
                shape(&[(x + 0.167, 0.35), (x + 0.333, 1.0), (x + 0.167, 1.0)], Color32::from_rgb(150, 158, 172));
            }
        }
        Tile::Coin => {
            let wide = (0.12 + 0.18 * (time * 4.0).cos().abs()) * s;
            p.add(Shape::ellipse_filled(c, vec2(wide, 0.3 * s), Color32::from_rgb(214, 150, 30)));
            p.add(Shape::ellipse_filled(c, vec2(wide * 0.8, 0.24 * s), GOLD));
        }
        Tile::Key => {
            let up = (time * 3.0).sin() * 0.04;
            p.circle_stroke(at(0.3, 0.45 + up), 0.15 * s, Stroke::new(0.1 * s, GOLD));
            block(0.44, 0.4 + up, 0.9, 0.5 + up, 0.0, GOLD);
            block(0.66, 0.5 + up, 0.74, 0.64 + up, 0.0, GOLD);
            block(0.82, 0.5 + up, 0.9, 0.68 + up, 0.0, GOLD);
        }
        Tile::Door => {
            block(0.0, 0.0, 1.0, 1.0, 0.0, Color32::from_rgb(120, 74, 38));
            block(0.1, 0.06, 0.9, 0.94, 0.06, Color32::from_rgb(160, 102, 54));
            p.circle_filled(at(0.5, 0.45), 0.11 * s, DARK);
            block(0.45, 0.48, 0.55, 0.72, 0.0, DARK);
        }
        Tile::Spring => {
            block(0.1, 0.45, 0.9, 0.6, 0.06, Color32::from_rgb(235, 80, 70));
            for y in [0.68, 0.8] {
                block(0.24, y, 0.76, y + 0.06, 0.03, Color32::from_rgb(190, 198, 210));
            }
            block(0.15, 0.9, 0.85, 1.0, 0.03, Color32::from_rgb(90, 96, 110));
        }
        Tile::Heart => {
            let red = Color32::from_rgb(240, 70, 90);
            p.circle_filled(at(0.34, 0.38), 0.19 * s, red);
            p.circle_filled(at(0.66, 0.38), 0.19 * s, red);
            shape(&[(0.17, 0.46), (0.5, 0.36), (0.83, 0.46), (0.5, 0.86)], red);
        }
        Tile::Check => {
            block(0.2, 0.05, 0.28, 1.0, 0.0, Color32::from_rgb(225, 228, 235));
            shape(&[(0.28, 0.08), (0.85, 0.26), (0.28, 0.46)], Color32::from_rgb(80, 160, 240));
        }
        Tile::Goal => {
            block(0.16, 0.0, 0.25, 1.0, 0.0, Color32::WHITE);
            for y in 0..3 {
                for x in 0..4 {
                    let (x0, y0) = (0.25 + x as f32 * 0.17, 0.04 + y as f32 * 0.17);
                    block(x0, y0, x0 + 0.17, y0 + 0.17, 0.0, if (x + y) % 2 == 0 { Color32::WHITE } else { DARK });
                }
            }
        }
        Tile::Walker => {
            let step = (time * 12.0).sin() * 0.05;
            block(0.2, 0.8 + step, 0.42, 0.95, 0.06, DARK);
            block(0.58, 0.8 - step, 0.8, 0.95, 0.06, DARK);
            block(0.12, 0.2, 0.88, 0.86, 0.26, Color32::from_rgb(150, 70, 165));
            eyes(0.46, 0.12);
            block(0.34, 0.68, 0.66, 0.73, 0.0, DARK);
        }
        Tile::Bat => {
            let flap = (time * 14.0).sin() * 0.2;
            let wing = Color32::from_rgb(70, 60, 95);
            shape(&[(0.4, 0.4), (0.0, 0.35 - flap), (0.12, 0.62 - flap * 0.4), (0.4, 0.65)], wing);
            shape(&[(0.6, 0.4), (1.0, 0.35 - flap), (0.88, 0.62 - flap * 0.4), (0.6, 0.65)], wing);
            shape(&[(0.32, 0.36), (0.36, 0.16), (0.48, 0.34)], Color32::from_rgb(98, 84, 130));
            shape(&[(0.68, 0.36), (0.64, 0.16), (0.52, 0.34)], Color32::from_rgb(98, 84, 130));
            p.circle_filled(at(0.5, 0.52), 0.23 * s, Color32::from_rgb(98, 84, 130));
            eyes(0.48, 0.08);
        }
        Tile::Ghost => {
            let up = (time * 3.0).sin() * 0.04;
            let white = Color32::from_rgba_unmultiplied(238, 240, 255, 225);
            p.circle_filled(at(0.5, 0.42 + up), 0.34 * s, white);
            block(0.16, 0.42 + up, 0.84, 0.8 + up, 0.0, white);
            for x in [0.273, 0.5, 0.727] {
                p.circle_filled(at(x, 0.8 + up), 0.113 * s, white);
            }
            eyes(0.44 + up, 0.09);
        }
        Tile::Start => hero(p, c, s * 0.8, HERO[g.hero as usize % HEROES], g.hat, 1.0, 0.0),
    }
}

fn hero(p: &Painter, c: Pos2, s: f32, color: Color32, hat: u8, facing: f32, stretch: f32) {
    let (w, h) = (s * 0.84 * (1.0 - stretch), s * (1.06 + stretch));
    let body = Rect::from_center_size(c, vec2(w, h));
    for x in [-0.22, 0.22] {
        p.rect_filled(Rect::from_center_size(c + vec2(x * s, h * 0.47), vec2(s * 0.26, s * 0.16)), s * 0.05, DARK);
    }
    p.rect_filled(body, s * 0.24, color);
    p.rect_stroke(body, s * 0.24, Stroke::new((s * 0.05).max(1.0), Color32::from_black_alpha(70)), StrokeKind::Inside);
    for x in [-0.15, 0.17] {
        let eye = c + vec2((x + 0.1) * s * facing, -h * 0.12);
        p.circle_filled(eye, s * 0.12, Color32::WHITE);
        p.circle_filled(eye + vec2(facing * s * 0.04, 0.0), s * 0.06, DARK);
    }
    // Hats sit on the top edge. `x` points the way the player looks.
    let top = c - vec2(0.0, h / 2.0);
    let at = |x: f32, y: f32| top + vec2(x * s * facing, y * s);
    let block = |x0: f32, y0: f32, x1: f32, y1: f32, color: Color32| {
        p.rect_filled(Rect::from_two_pos(at(x0, y0), at(x1, y1)), s * 0.04, color);
    };
    let shape = |points: &[(f32, f32)], color: Color32| {
        p.add(Shape::convex_polygon(points.iter().map(|(x, y)| at(*x, *y)).collect(), color, Stroke::NONE));
    };
    match hat {
        1 => {
            block(-0.36, -0.12, 0.34, 0.1, Color32::from_rgb(40, 90, 190));
            block(0.1, 0.02, 0.62, 0.1, Color32::from_rgb(28, 66, 150));
        }
        2 => {
            block(-0.3, -0.08, 0.3, 0.06, GOLD);
            for x in [-0.3, -0.1, 0.1] {
                shape(&[(x, -0.06), (x + 0.2, -0.06), (x + 0.1, -0.28)], GOLD);
            }
        }
        3 => {
            block(-0.42, -0.03, 0.42, 0.06, DARK);
            block(-0.26, -0.42, 0.26, 0.0, DARK);
            block(-0.26, -0.12, 0.26, -0.04, Color32::from_rgb(200, 60, 60));
        }
        4 => {
            let pink = Color32::from_rgb(255, 110, 170);
            shape(&[(-0.2, -0.02), (-0.46, -0.2), (-0.46, 0.14)], pink);
            shape(&[(-0.2, -0.02), (0.06, -0.2), (0.06, 0.14)], pink);
            p.circle_filled(at(-0.2, -0.02), s * 0.08, Color32::from_rgb(220, 70, 130));
        }
        5 => {
            for x in [-0.18, 0.18] {
                p.line_segment([at(x, 0.04), at(x * 1.5, -0.26)], Stroke::new((s * 0.06).max(1.0), DARK));
                p.circle_filled(at(x * 1.5, -0.28), s * 0.09, Color32::from_rgb(120, 230, 120));
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_and_redo_go_back_and_forth() {
        let mut e = Edit::new(maker::starter(Style::Jump), 0);
        let first = e.game.levels[0].clone();
        e.game.levels[0].draw(3, 3, Tile::Coin);
        e.remember(first.clone());
        let second = e.game.levels[0].clone();
        assert!(e.step(true) && e.game.levels[0] == first && !e.step(true));
        assert!(e.step(false) && e.game.levels[0] == second && !e.step(false));
        e.step(true);
        e.remember(first);
        assert!(e.redo.is_empty(), "drawing again forgets what was undone");
    }

    #[test]
    fn levels_follow_each_other() {
        let mut g = maker::starter(Style::Jump);
        g.levels.truncate(1);
        g.levels.push(Level::blank(Style::Jump, 30));
        let mut p = Play::new(g, 0, false);
        assert!(p.whole && !p.last());
        (p.run.state, p.run.time, p.run.lives) = (State::Won, 5.0, 2);
        p.go_on();
        assert_eq!((p.level, p.spent, p.run.lives, p.run.state, p.whole, p.last()), (1, 5.0, 2, State::Playing, true, true));
        p.run.state = State::Over;
        p.go_on();
        assert_eq!((p.level, p.run.lives, p.whole), (1, 3, false), "trying again doesn't count for the best time");
        p.run.state = State::Won;
        p.go_on();
        assert_eq!((p.level, p.spent, p.whole), (0, 0.0, true));
        assert_eq!(clock(83.46), "1:23.4");
    }
}
