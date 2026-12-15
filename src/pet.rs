use std::f32::consts::{PI, TAU};
use windows_sys::Win32::Foundation::{POINT, RECT, SIZE};

const TRICK_INTERVAL: f32 = 30.0;

#[derive(Clone, Copy, PartialEq)]
enum Trick {
    Delivery,
    Dance,
    Sprint,
    Lick,
    Roll,
    Wallet,
    Phone,
    Snack,
    Tongue,
    Newspaper,
    Drink,
    Dumpling,
    Spin,
    Cake,
    Rub,
    CloseUp,
    TopHat,
    Scooter,
}

const TRICKS: [Trick; 18] = [
    Trick::Delivery,
    Trick::Dance,
    Trick::Sprint,
    Trick::Lick,
    Trick::Roll,
    Trick::Wallet,
    Trick::Phone,
    Trick::Snack,
    Trick::Tongue,
    Trick::Newspaper,
    Trick::Drink,
    Trick::Dumpling,
    Trick::Spin,
    Trick::Cake,
    Trick::Rub,
    Trick::CloseUp,
    Trick::TopHat,
    Trick::Scooter,
];

impl Trick {
    fn duration(self) -> f32 {
        match self {
            Self::Delivery | Self::Cake => 3.08,
            Self::Dance => 4.28,
            Self::Sprint => 3.04,
            Self::Lick | Self::Drink | Self::Spin | Self::Rub => 3.6,
            Self::Roll => 3.65,
            Self::Wallet => 7.13,
            Self::Phone => 4.07,
            Self::Snack => 3.5,
            Self::Tongue => 3.88,
            Self::Newspaper => 3.3,
            Self::Dumpling => 3.36,
            Self::CloseUp => 3.33,
            Self::TopHat => 10.31,
            Self::Scooter => 3.24,
        }
    }

    fn frame(self, elapsed: f32) -> i32 {
        let ms = (elapsed * 1000.0).round() as usize;
        match self {
            Self::Delivery => 16 + (ms % 220 / 30) as i32,
            Self::Dance => {
                // End times in the uploaded GIF, including its longer holds.
                let ends = [140, 230, 320, 420, 510, 600, 690, 790, 930, 1070];
                24 + ends.partition_point(|&end| end <= ms % 1070) as i32
            }
            Self::Sprint => 34 + (ms / 80 % 2) as i32,
            Self::Lick => {
                let frames = [
                    36, 38, 39, 40, 42, 43, 0, 0, 37, 39, 41, 43, 0, 36, 39, 42, 43, 0,
                ];
                frames[ms / 100 % frames.len()]
            }
            Self::Roll => {
                let ends = [70, 130, 200, 230, 300, 370, 430, 500, 570, 600, 670, 730];
                64 + ends.partition_point(|&end| end <= ms % 730) as i32
            }
            Self::Wallet => {
                // The 214 source frames reuse 14 poses at 30 fps.
                let poses = include_bytes!("../assets/wallet.frames");
                76 + i32::from(poses[ms * 30 / 1000 % poses.len()])
            }
            Self::Phone => 90 + (ms / 1000).min(3) as i32,
            Self::Snack => 94 + (ms / 100 % 5) as i32,
            Self::Tongue => {
                let pose = match ms {
                    0..1000 => 0,
                    1000..1320 => 1 + (ms - 1000) / 80,
                    _ => 5 + (ms - 1320) / 80 % 2,
                };
                99 + pose as i32
            }
            Self::Newspaper => 106 + [0, 0, 0, 0, 0, 1, 2, 3, 4, 5, 0][ms / 100 % 11],
            Self::Drink => 112 + (ms / 90 % 8) as i32,
            Self::Dumpling => 120 + i32::from(ms / 40 % 3 == 1),
            // The fifteenth frame holds the first pose.
            Self::Spin => 122 + (ms / 30 % 15 % 14) as i32,
            Self::Cake => {
                let step = (ms / 110 % 14) as i32;
                136 + step.min(13 - step)
            }
            Self::Rub => 143 + (ms / 50 % 3) as i32,
            Self::CloseUp => {
                // Six frames per 250 ms, with a longer third frame.
                let ends = [40, 80, 130, 170, 210];
                let step = ms / 250 * 6 + ends.partition_point(|&end| end <= ms % 250);
                146 + step.min(79) as i32
            }
            Self::TopHat => {
                // Zoom in, reveal the little companion, then zoom out together.
                let t = elapsed / self.duration();
                let zoom = (15.0 * (1.0 - (TAU * t).cos())).round() as i32;
                if t < 0.5 { 226 + zoom } else { 257 + zoom }
            }
            Self::Scooter => 288 + (ms / 30 % 3) as i32,
        }
    }
}

#[derive(Clone, Copy)]
enum Action {
    Rest(f32),
    Sit(f32),
    Run {
        from: POINT,
        to: POINT,
        elapsed: f32,
        duration: f32,
        strides: f32,
        sit: bool,
    },
    Trick {
        clip: Trick,
        loops: u8,
        elapsed: f32,
        from: i32,
        to: i32,
    },
    Held {
        origin: POINT,
        cursor: POINT,
        mouse: POINT,
        dragging: bool,
        elapsed: f32,
    },
    Landing(f32),
    Happy(f32),
}

pub struct Pet {
    pos: POINT,
    bounds: RECT,
    size: SIZE,
    action: Action,
    deck: [Trick; TRICKS.len()],
    next: usize,
    until_trick: f32,
    pub right: bool,
    pub paused: bool,
}

fn lerp(a: i32, b: i32, t: f32) -> i32 {
    a + ((b - a) as f32 * t).round() as i32
}

impl Pet {
    pub fn new(work: RECT, size: SIZE) -> Self {
        let mut deck = TRICKS;
        fastrand::shuffle(&mut deck);
        let mut pet = Self {
            pos: POINT::default(),
            bounds: RECT::default(),
            size,
            action: Action::Rest(0.0),
            deck,
            next: 0,
            until_trick: TRICK_INTERVAL,
            right: false,
            paused: false,
        };
        pet.fit(work, size);
        let b = pet.bounds;
        pet.pos = POINT {
            x: lerp(b.left, b.right, 0.87),
            y: b.bottom,
        };
        pet.run_to(
            POINT {
                x: lerp(b.left, b.right, 0.32),
                y: b.bottom,
            },
            false,
        );
        pet
    }

    pub fn fit(&mut self, mut work: RECT, size: SIZE) {
        work.right = (work.right - size.cx).max(work.left);
        work.bottom = (work.bottom - size.cy).max(work.top);
        self.pos.x = (self.pos.x + (self.size.cx - size.cx) / 2).clamp(work.left, work.right);
        self.pos.y = (self.pos.y + self.size.cy - size.cy).clamp(work.top, work.bottom);
        self.bounds = work;
        self.size = size;
        if matches!(self.action, Action::Run { .. } | Action::Trick { .. }) {
            self.action = Action::Rest(1.0);
        }
    }

    pub fn run_to(&mut self, to: POINT, sit: bool) {
        let dx = (to.x - self.pos.x) as f32;
        let dy = (to.y - self.pos.y) as f32;
        let distance = dx.hypot(dy) / self.size.cx as f32;
        self.right = dx > 0.0;
        self.action = Action::Run {
            from: self.pos,
            to,
            elapsed: 0.0,
            duration: (distance / (1.55 + 0.6 * fastrand::f32())).max(0.5),
            strides: (distance / 0.67).round().max(1.0),
            sit,
        };
    }

    pub fn ready_for_seat(&self, dt: f32) -> bool {
        !self.paused
            && self.until_trick > 8.0
            && matches!(self.action, Action::Rest(left) if left <= dt)
    }

    pub fn sit(&mut self, at: Option<POINT>) {
        if let Some(at) = at {
            self.pos = at;
        }
        self.right = false;
        self.action = Action::Sit(0.0);
    }

    pub fn follow_seat(&mut self, at: Option<POINT>) -> bool {
        match (&mut self.action, at) {
            (Action::Run { to, sit: true, .. }, Some(at)) => *to = at,
            (Action::Sit(_), Some(at)) => self.pos = at,
            (Action::Run { sit: true, .. } | Action::Sit(_), None) => {
                self.action = Action::Rest(0.8);
                return false;
            }
            _ => return false,
        }
        true
    }

    pub fn toggle_pause(&mut self) {
        self.paused = !self.paused;
        if !matches!(self.action, Action::Sit(_)) {
            self.action = Action::Rest(0.0);
        }
    }

    pub fn play_next(&mut self) {
        let clip = self.deck[self.next];
        self.next += 1;
        if self.next == self.deck.len() {
            fastrand::shuffle(&mut self.deck);
            if self.deck[0] == clip {
                self.deck.swap(0, 1);
            }
            self.next = 0;
        }
        let from = self.pos.x;
        let mut to = from;
        let travel = match clip {
            Trick::Delivery => 7,
            Trick::Sprint => 9,
            Trick::Roll => 6,
            Trick::Scooter => 8,
            _ => 0,
        };
        if matches!(clip, Trick::Drink | Trick::Rub) {
            self.right = false; // Keep the bottle labels and artist's signature readable.
        }
        if !self.paused && travel > 0 {
            self.right = from < lerp(self.bounds.left, self.bounds.right, 0.5);
            let distance = self.size.cx * travel;
            to = if self.right {
                (from + distance).min(self.bounds.right)
            } else {
                (from - distance).max(self.bounds.left)
            };
        }
        self.action = Action::Trick {
            clip,
            loops: fastrand::u8(2..=3),
            elapsed: 0.0,
            from,
            to,
        };
        self.until_trick = TRICK_INTERVAL;
    }

    pub fn hold(&mut self, cursor: POINT) {
        self.action = Action::Held {
            origin: self.pos,
            cursor,
            mouse: cursor,
            dragging: false,
            elapsed: 0.0,
        };
    }

    pub fn held(&self) -> bool {
        matches!(self.action, Action::Held { .. })
    }

    pub fn drag(&mut self, at: POINT) {
        if let Action::Held {
            cursor,
            mouse,
            dragging,
            elapsed,
            ..
        } = &mut self.action
        {
            *mouse = at;
            if !*dragging && (at.x.abs_diff(cursor.x) >= 5 || at.y.abs_diff(cursor.y) >= 5) {
                *dragging = true;
                *elapsed = 0.0;
            }
        }
    }

    // Only an intentional drop can snap to a title bar.
    pub fn release(&mut self, button_up: bool) -> bool {
        if let Action::Held {
            dragging, elapsed, ..
        } = self.action
        {
            self.action = if button_up && !dragging && elapsed < 0.25 {
                Action::Happy(0.0)
            } else {
                Action::Landing(0.0)
            };
            return dragging && button_up;
        }
        false
    }

    // Return the window position, sprite index and time to the next update.
    // A zero interval lets the message loop sleep until user input.
    pub fn tick(&mut self, dt: f32) -> (POINT, i32, u32) {
        if !self.paused
            && matches!(
                self.action,
                Action::Rest(_) | Action::Sit(_) | Action::Run { .. } | Action::Trick { .. }
            )
        {
            self.until_trick -= dt;
            if self.until_trick <= 0.0 {
                self.play_next();
                return self.tick(0.0);
            }
        }
        match self.action {
            Action::Sit(_) if self.paused => (self.pos, 291, 0),
            Action::Sit(elapsed) => {
                let elapsed = elapsed + dt;
                if elapsed >= 12.0 {
                    self.action = Action::Rest(0.0);
                    return self.tick(0.0);
                }
                self.action = Action::Sit(elapsed);
                // Settle, then blink at the bottom of each breath.
                let ms = (elapsed * 1000.0) as usize;
                let frame = match ms {
                    0..70 => 301,
                    70..150 => 302,
                    150..230 => 303,
                    _ => match (ms - 230) % 3200 {
                        2950..3010 | 3130..3200 => 299,
                        3010..3130 => 300,
                        t => 291 + (t / 400) as i32,
                    },
                };
                (self.pos, frame, 32)
            }
            Action::Trick {
                clip,
                loops,
                elapsed,
                from,
                to,
            } => {
                let elapsed = elapsed + dt;
                // Fit even three top-hat reveals into one 30-second slot.
                let period = clip.duration().min(TRICK_INTERVAL / f32::from(loops));
                let cycle = elapsed / period;
                if cycle >= f32::from(loops) {
                    self.pos.x = if loops % 2 == 0 { from } else { to };
                    self.action = Action::Rest(1.2);
                    return (self.pos, 0, 70);
                }
                let phase = cycle.fract();
                if from != to {
                    // Run back on the second pass instead of jumping to the start.
                    let returning = cycle as u8 % 2 == 1;
                    self.right = (to > from) != returning;
                    let t = if returning { 1.0 - phase } else { phase };
                    self.pos.x = lerp(from, to, t - 0.045 * (TAU * t).sin());
                }
                self.action = Action::Trick {
                    clip,
                    loops,
                    elapsed,
                    from,
                    to,
                };
                (self.pos, clip.frame(phase * clip.duration()), 16)
            }
            Action::Held {
                origin,
                cursor,
                mouse,
                dragging,
                elapsed,
            } => {
                let elapsed = elapsed + dt;
                self.action = Action::Held {
                    origin,
                    cursor,
                    mouse,
                    dragging,
                    elapsed,
                };
                if !dragging && elapsed < 0.14 {
                    return (self.pos, 2, 16);
                }
                if dragging {
                    // Ease the drawn glove under the pointer, mirrored with the pet.
                    let pull = (elapsed / 0.12).min(1.0);
                    let grip = if self.right { 177 } else { 143 };
                    self.pos.x = lerp(
                        origin.x + mouse.x - cursor.x,
                        mouse.x - self.size.cx * grip / 320,
                        pull,
                    );
                    self.pos.y = lerp(
                        origin.y + mouse.y - cursor.y,
                        mouse.y - self.size.cy / 10,
                        pull,
                    );
                }
                (self.pos, 44 + (elapsed / 0.06) as i32 % 16, 16)
            }
            Action::Landing(t) => {
                let t = t + dt;
                if t >= 0.4 {
                    self.action = Action::Rest(1.4);
                    return (self.pos, 0, 70);
                }
                self.action = Action::Landing(t);
                let mut at = self.pos;
                let hop = (PI * ((t - 0.09) / 0.27).clamp(0.0, 1.0)).sin();
                at.y =
                    (at.y - (self.size.cy as f32 * 0.07 * hop).round() as i32).max(self.bounds.top);
                (at, 60 + (t * 10.0) as i32, 16)
            }
            Action::Happy(t) => {
                let t = t + dt;
                let mut at = self.pos;
                let hop = (PI * (t / 0.42).min(1.0)).sin() * self.size.cy as f32 * 0.17;
                at.y = (at.y - hop.round() as i32).max(self.bounds.top);
                self.action = if t < 0.85 {
                    Action::Happy(t)
                } else {
                    Action::Rest(1.2)
                };
                (at, if t < 0.7 { 3 } else { 2 }, 16)
            }
            Action::Rest(_) if self.paused => (self.pos, 0, 0),
            Action::Rest(left) => {
                let left = left - dt;
                if left <= 0.0 {
                    let b = self.bounds;
                    let mut x = fastrand::f32() * 0.39;
                    if self.pos.x < lerp(b.left, b.right, 0.5) {
                        x = 1.0 - x;
                    }
                    let y = if fastrand::u8(..3) == 0 {
                        1.0
                    } else {
                        fastrand::f32()
                    };
                    self.run_to(
                        POINT {
                            x: lerp(b.left, b.right, x),
                            y: lerp(b.top, b.bottom, y),
                        },
                        false,
                    );
                    return (self.pos, 4, 16);
                }
                self.action = Action::Rest(left);
                (self.pos, i32::from((0.55..0.70).contains(&left)), 70)
            }
            Action::Run {
                from,
                to,
                elapsed,
                duration,
                strides,
                sit,
            } => {
                let elapsed = elapsed + dt;
                if elapsed >= duration {
                    self.pos = to;
                    if sit {
                        self.sit(None);
                        return self.tick(0.0);
                    }
                    self.action = Action::Rest(1.2 + fastrand::f32() * 2.6);
                    return (self.pos, 0, 70);
                }
                self.action = Action::Run {
                    from,
                    to,
                    elapsed,
                    duration,
                    strides,
                    sit,
                };
                let t = elapsed / duration;
                let t = t - 0.045 * (TAU * t).sin();
                self.pos = POINT {
                    x: lerp(from.x, to.x, t),
                    y: lerp(from.y, to.y, t),
                };
                // Key the twelve paw poses to distance so the feet speed up with the run.
                (self.pos, 4 + (12.0 * (t * strides).fract()) as i32, 16)
            }
        }
    }
}
