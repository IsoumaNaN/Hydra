#![allow(dead_code)]

use std::f32::consts::TAU;

use iced::widget::canvas;
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Theme, Vector};

use crate::theme::EffectKind;

#[derive(Debug, Clone)]
struct Particle {
    /// Normalized position in `[0.0, 1.0]` relative to canvas bounds.
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    size: f32,
    base_alpha: f32,
    rotation: f32,
    v_rot: f32,
    phase: f32,
    phase_speed: f32,
    variant: u8,
    color: Color,
}

#[derive(Debug)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.max(1))
    }

    fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.0 = x;
        (x >> 16) as u32
    }

    fn next_f32(&mut self) -> f32 {
        (self.next_u32() as f32) / (u32::MAX as f32)
    }
}

pub struct ParticleEngine {
    effect: EffectKind,
    particles: Vec<Particle>,
    rng: Rng,
    cache: canvas::Cache,
}

impl ParticleEngine {
    pub fn new(effect: EffectKind) -> Self {
        let mut engine = Self {
            effect: EffectKind::None,
            particles: Vec::new(),
            rng: Rng::new(0x4859_4452_415F_2026),
            cache: canvas::Cache::new(),
        };
        engine.set_effect(effect);
        engine
    }

    pub fn effect(&self) -> EffectKind {
        self.effect
    }

    pub fn is_active(&self) -> bool {
        self.effect != EffectKind::None
    }

    pub fn set_effect(&mut self, effect: EffectKind) {
        if self.effect == effect {
            return;
        }
        self.effect = effect;
        self.particles.clear();
        let count = match effect {
            EffectKind::None => 0,
            EffectKind::Sakura => 14,
            EffectKind::Snow => 18,
            EffectKind::Tet => 14,
            EffectKind::Sparkles => 14,
            EffectKind::Fireflies => 14,
        };
        self.particles.reserve(count);
        for _ in 0..count {
            let p = Self::spawn(effect, &mut self.rng, true);
            self.particles.push(p);
        }
        self.cache.clear();
    }

    pub fn tick(&mut self, dt_secs: f32) {
        if !self.is_active() {
            return;
        }
        let dt = dt_secs.clamp(0.001, 0.05);

        for idx in 0..self.particles.len() {
            let p = &mut self.particles[idx];
            p.phase += p.phase_speed * dt;

            match self.effect {
                EffectKind::None => {}
                EffectKind::Sakura => {
                    p.x += (p.vx + p.phase.sin() * 0.008) * dt;
                    p.y += p.vy * dt;
                    p.rotation += p.v_rot * dt;
                    if p.y > 1.04 || p.x < 0.28 {
                        *p = Self::spawn(self.effect, &mut self.rng, false);
                    }
                }
                EffectKind::Snow => {
                    p.x += (p.vx + p.phase.sin() * 0.010) * dt;
                    p.y += p.vy * dt;
                    if p.y > 1.03 || p.x < 0.28 {
                        *p = Self::spawn(self.effect, &mut self.rng, false);
                    }
                }
                EffectKind::Tet => {
                    if p.variant == 1 {
                        p.x += (p.vx + p.phase.sin() * 0.005) * dt;
                        p.y += p.vy * dt;
                        if p.y < -0.04 {
                            *p = Self::spawn(self.effect, &mut self.rng, false);
                        }
                    } else {
                        p.x += (p.vx + p.phase.sin() * 0.007) * dt;
                        p.y += p.vy * dt;
                        p.rotation += p.v_rot * dt;
                        if p.y > 1.04 || p.x < 0.28 {
                            *p = Self::spawn(self.effect, &mut self.rng, false);
                        }
                    }
                }
                EffectKind::Sparkles => {
                    p.x += (p.vx + (p.phase * 0.6).sin() * 0.004) * dt;
                    p.y += p.vy * dt;
                    p.rotation += p.v_rot * dt;
                    if p.y < -0.03 {
                        p.y = 1.03;
                        p.x = 0.45 + self.rng.next_f32() * 0.53;
                    }
                }
                EffectKind::Fireflies => {
                    p.x += (p.vx + (p.phase * 0.7).cos() * 0.008) * dt;
                    p.y += (p.vy + (p.phase * 0.5).sin() * 0.008) * dt;
                    if p.x < 0.44 {
                        p.vx = p.vx.abs();
                    } else if p.x > 0.98 {
                        p.vx = -p.vx.abs();
                    }
                    if p.y < 0.05 {
                        p.vy = p.vy.abs();
                    } else if p.y > 0.95 {
                        p.vy = -p.vy.abs();
                    }
                }
            }
        }

        self.cache.clear();
    }

    pub fn view<'a, M: 'a>(&'a self) -> Element<'a, M> {
        canvas(self)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn spawn(effect: EffectKind, rng: &mut Rng, initial: bool) -> Particle {
        match effect {
            EffectKind::Sakura => {
                let palette = [
                    Color::from_rgb8(232, 184, 201),
                    Color::from_rgb8(216, 154, 176),
                    Color::from_rgb8(240, 212, 223),
                ];
                let c = palette[(rng.next_u32() as usize) % palette.len()];
                Particle {
                    x: 0.44 + rng.next_f32() * 0.58,
                    y: if initial {
                        rng.next_f32()
                    } else {
                        -0.03 - rng.next_f32() * 0.05
                    },
                    vx: -(0.007 + rng.next_f32() * 0.011),
                    vy: 0.018 + rng.next_f32() * 0.020,
                    size: 2.6 + rng.next_f32() * 2.1,
                    base_alpha: 0.18 + rng.next_f32() * 0.16,
                    rotation: rng.next_f32() * TAU,
                    v_rot: (rng.next_f32() - 0.5) * 0.75,
                    phase: rng.next_f32() * TAU,
                    phase_speed: 0.7 + rng.next_f32() * 0.6,
                    variant: 0,
                    color: c,
                }
            }
            EffectKind::Snow => {
                let depth = rng.next_f32();
                let c = if depth > 0.7 {
                    Color::from_rgb8(238, 244, 247)
                } else {
                    Color::from_rgb8(202, 216, 222)
                };
                Particle {
                    x: 0.38 + rng.next_f32() * 0.64,
                    y: if initial {
                        rng.next_f32()
                    } else {
                        -0.02 - rng.next_f32() * 0.04
                    },
                    vx: -(0.003 + rng.next_f32() * 0.006),
                    vy: 0.016 + depth * 0.024,
                    size: 1.0 + depth * 1.4,
                    base_alpha: 0.16 + depth * 0.20,
                    rotation: 0.0,
                    v_rot: 0.0,
                    phase: rng.next_f32() * TAU,
                    phase_speed: 0.55 + rng.next_f32() * 0.6,
                    variant: if depth > 0.72 { 1 } else { 0 },
                    color: c,
                }
            }
            EffectKind::Tet => {
                if rng.next_f32() < 0.48 {
                    let c = if rng.next_f32() > 0.35 {
                        Color::from_rgb8(223, 192, 124)
                    } else {
                        Color::from_rgb8(214, 173, 92)
                    };
                    Particle {
                        x: 0.48 + rng.next_f32() * 0.54,
                        y: if initial {
                            rng.next_f32()
                        } else {
                            -0.03 - rng.next_f32() * 0.04
                        },
                        vx: -(0.006 + rng.next_f32() * 0.009),
                        vy: 0.016 + rng.next_f32() * 0.018,
                        size: 2.4 + rng.next_f32() * 1.8,
                        base_alpha: 0.19 + rng.next_f32() * 0.16,
                        rotation: rng.next_f32() * TAU,
                        v_rot: (rng.next_f32() - 0.5) * 0.7,
                        phase: rng.next_f32() * TAU,
                        phase_speed: 0.7 + rng.next_f32() * 0.5,
                        variant: 0,
                        color: c,
                    }
                } else {
                    Particle {
                        x: 0.46 + rng.next_f32() * 0.54,
                        y: if initial {
                            rng.next_f32()
                        } else {
                            1.02 + rng.next_f32() * 0.04
                        },
                        vx: (rng.next_f32() - 0.5) * 0.006,
                        vy: -(0.010 + rng.next_f32() * 0.014),
                        size: 1.1 + rng.next_f32() * 1.2,
                        base_alpha: 0.18 + rng.next_f32() * 0.17,
                        rotation: 0.0,
                        v_rot: 0.0,
                        phase: rng.next_f32() * TAU,
                        phase_speed: 1.1 + rng.next_f32() * 0.9,
                        variant: 1,
                        color: Color::from_rgb8(235, 208, 148),
                    }
                }
            }
            EffectKind::Sparkles => {
                let palette = [
                    Color::from_rgb8(198, 216, 236),
                    Color::from_rgb8(226, 202, 214),
                    Color::from_rgb8(203, 213, 225),
                ];
                let c = palette[(rng.next_u32() as usize) % palette.len()];
                let is_star = rng.next_f32() < 0.4;
                Particle {
                    x: 0.45 + rng.next_f32() * 0.53,
                    y: rng.next_f32(),
                    vx: (rng.next_f32() - 0.5) * 0.004,
                    vy: -(0.006 + rng.next_f32() * 0.010),
                    size: if is_star {
                        2.3 + rng.next_f32() * 1.8
                    } else {
                        1.0 + rng.next_f32() * 1.0
                    },
                    base_alpha: 0.18 + rng.next_f32() * 0.17,
                    rotation: rng.next_f32() * TAU,
                    v_rot: (rng.next_f32() - 0.5) * 0.25,
                    phase: rng.next_f32() * TAU,
                    phase_speed: 0.9 + rng.next_f32() * 0.9,
                    variant: if is_star { 1 } else { 0 },
                    color: c,
                }
            }
            EffectKind::Fireflies | EffectKind::None => {
                let palette = [
                    Color::from_rgb8(183, 214, 188),
                    Color::from_rgb8(212, 200, 150),
                    Color::from_rgb8(159, 194, 164),
                ];
                let c = palette[(rng.next_u32() as usize) % palette.len()];
                Particle {
                    x: 0.48 + rng.next_f32() * 0.50,
                    y: 0.12 + rng.next_f32() * 0.78,
                    vx: (rng.next_f32() - 0.5) * 0.010,
                    vy: (rng.next_f32() - 0.5) * 0.010,
                    size: 1.3 + rng.next_f32() * 1.3,
                    base_alpha: 0.18 + rng.next_f32() * 0.18,
                    rotation: 0.0,
                    v_rot: 0.0,
                    phase: rng.next_f32() * TAU,
                    phase_speed: 0.7 + rng.next_f32() * 0.7,
                    variant: 0,
                    color: c,
                }
            }
        }
    }
}

fn left_fade(x_norm: f32) -> f32 {
    const START: f32 = 0.32;
    const FULL: f32 = 0.54;
    if x_norm <= START {
        0.0
    } else if x_norm >= FULL {
        1.0
    } else {
        (x_norm - START) / (FULL - START)
    }
}

fn draw_petal(frame: &mut canvas::Frame, center: Point, p: &Particle, alpha: f32) {
    let s = p.size;
    let tumble = 0.5 + 0.5 * p.phase.cos().abs();
    let petal = canvas::Path::new(|b| {
        b.move_to(Point::new(0.0, -s));
        b.bezier_curve_to(
            Point::new(s * 0.78, -s * 0.72),
            Point::new(s * 0.82, s * 0.45),
            Point::new(0.0, s),
        );
        b.bezier_curve_to(
            Point::new(-s * 0.82, s * 0.45),
            Point::new(-s * 0.78, -s * 0.72),
            Point::new(0.0, -s),
        );
        b.close();
    });

    frame.with_save(|f| {
        f.translate(Vector::new(center.x, center.y));
        f.rotate(p.rotation);
        f.scale_nonuniform(Vector::new(1.0, tumble));
        f.fill(&petal, Color { a: alpha, ..p.color });
    });
}

fn draw_star(frame: &mut canvas::Frame, center: Point, p: &Particle, alpha: f32) {
    let r = p.size;
    let inner = r * 0.24;
    let star = canvas::Path::new(|b| {
        b.move_to(Point::new(0.0, -r));
        b.quadratic_curve_to(Point::new(inner * 0.4, -inner * 0.4), Point::new(r, 0.0));
        b.quadratic_curve_to(Point::new(inner * 0.4, inner * 0.4), Point::new(0.0, r));
        b.quadratic_curve_to(Point::new(-inner * 0.4, inner * 0.4), Point::new(-r, 0.0));
        b.quadratic_curve_to(Point::new(-inner * 0.4, -inner * 0.4), Point::new(0.0, -r));
        b.close();
    });

    frame.with_save(|f| {
        f.translate(Vector::new(center.x, center.y));
        f.rotate(p.rotation);
        f.fill(&star, Color { a: alpha, ..p.color });
    });
}

impl<Message> canvas::Program<Message> for ParticleEngine {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<canvas::Geometry> {
        if !self.is_active() {
            return Vec::new();
        }

        let geometry = self.cache.draw(renderer, bounds.size(), |frame| {
            let w = bounds.width;
            let h = bounds.height;

            for p in &self.particles {
                let fade = left_fade(p.x);
                if fade <= 0.01 {
                    continue;
                }
                let center = Point::new(p.x * w, p.y * h);

                match self.effect {
                    EffectKind::None => {}
                    EffectKind::Sakura => {
                        draw_petal(frame, center, p, p.base_alpha * fade);
                    }
                    EffectKind::Snow => {
                        let alpha = p.base_alpha * fade;
                        if p.variant == 1 {
                            let halo = canvas::Path::circle(center, p.size * 2.1);
                            frame.fill(&halo, Color { a: alpha * 0.26, ..p.color });
                        }
                        let dot = canvas::Path::circle(center, p.size);
                        frame.fill(&dot, Color { a: alpha, ..p.color });
                    }
                    EffectKind::Tet => {
                        if p.variant == 1 {
                            let pulse = 0.35 + 0.65 * p.phase.sin().abs();
                            let alpha = p.base_alpha * pulse * fade;
                            let halo = canvas::Path::circle(center, p.size * 2.2);
                            frame.fill(&halo, Color { a: alpha * 0.25, ..p.color });
                            let dot = canvas::Path::circle(center, p.size);
                            frame.fill(&dot, Color { a: alpha, ..p.color });
                        } else {
                            draw_petal(frame, center, p, p.base_alpha * fade);
                        }
                    }
                    EffectKind::Sparkles => {
                        let pulse = 0.25 + 0.75 * p.phase.sin().abs();
                        let alpha = p.base_alpha * pulse * fade;
                        if p.variant == 1 {
                            draw_star(frame, center, p, alpha);
                        } else {
                            let dot = canvas::Path::circle(center, p.size);
                            frame.fill(&dot, Color { a: alpha, ..p.color });
                        }
                    }
                    EffectKind::Fireflies => {
                        let breathe = 0.20 + 0.80 * (0.5 + 0.5 * p.phase.sin());
                        let alpha = p.base_alpha * breathe * fade;
                        let outer = canvas::Path::circle(center, p.size * 3.4);
                        frame.fill(&outer, Color { a: alpha * 0.16, ..p.color });
                        let mid = canvas::Path::circle(center, p.size * 1.9);
                        frame.fill(&mid, Color { a: alpha * 0.38, ..p.color });
                        let core = canvas::Path::circle(center, p.size);
                        frame.fill(&core, Color { a: alpha, ..p.color });
                    }
                }
            }
        });

        vec![geometry]
    }
}
