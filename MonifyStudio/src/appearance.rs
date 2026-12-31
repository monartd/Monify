use super::*;
use preferences::{row, section};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum Backdrop {
    Theme,
    Cover,
    Animated,
    Solid,
}
impl Prefs {
    pub(super) fn backdrop_mode(&self) -> Backdrop {
        self.backdrop.unwrap_or(if self.ambient {
            Backdrop::Animated
        } else {
            Backdrop::Theme
        })
    }
    fn fixed_color(&self) -> Color {
        let [h, s, v] = self.fixed_hsv;
        Color::from_hsv(h, s, v)
    }
}

const SWATCHES: [u32; 9] = [
    0x080809, 0x292b32, 0x172244, 0x143e45, 0x18392c, 0x422843, 0x511a2d, 0x442815, 0x322456,
];

impl Studio {
    pub(super) fn reset_theme(&mut self) {
        let d = Prefs::default();
        self.prefs.palette = d.palette;
        self.prefs.flat = d.flat;
        self.prefs.ambient = d.ambient;
        self.prefs.backdrop = d.backdrop;
        self.prefs.fixed_hsv = d.fixed_hsv;
        self.modified();
    }

    pub(super) fn reset_appearance(&mut self) {
        self.reset_theme();
        let d = Prefs::default();
        let p = &mut self.prefs;
        p.glass = d.glass;
        p.button_round = d.button_round;
        p.fps = d.fps;
        p.compact = d.compact;
        p.font = d.font;
        p.font_weight = d.font_weight;
        p.density = d.density;
        p.size = d.size;
        p.lightweight_panels = d.lightweight_panels;
        p.reduce = d.reduce;
    }

    pub(super) fn rounding_controls(&mut self, u: &mut Canvas, b: Rect, mut y: f32) -> f32 {
        for (name, button) in [
            ("Çerçeve yuvarlaklığı", false),
            ("Düğme yuvarlaklığı", true),
        ] {
            let r = row(u, b, y, name);
            let track = rect(r.right() - 257., y + 10., 181., 26.);
            let value = if button {
                &mut self.prefs.button_round
            } else {
                &mut self.prefs.glass[4]
            };
            let old = *value;
            if let Some(fraction) = u.slider_mode(name, track, old as f32 / 100., true) {
                *value = (fraction * 100.).round() as u8;
            }
            u.right(
                rect(r.right() - 67., y, 50., 46.),
                &format!("%{}", *value),
                13.,
                u.skin.text,
            );
            if old != *value {
                self.modified();
                u.c.request_repaint()
            }
            y += 56.;
        }
        y
    }

    pub(super) fn background_picker(&mut self, u: &mut Canvas, b: Rect, y: f32) -> f32 {
        let s = u.skin;
        let mut y = section(u, b, y, "Arka plan");
        let width = b.width().min(743.);
        let cols = if width < 510. { 2 } else { 4 };
        let pitch = (width + 10.) / cols as f32;
        for (i, (mode, name, icon)) in [
            (Backdrop::Theme, "Tema", Icon::Palette),
            (Backdrop::Cover, "Şarkı kapağı", Icon::Photo),
            (Backdrop::Animated, "Animasyon", Icon::Sparkles),
            (Backdrop::Solid, "Sabit renk", Icon::Layers),
        ]
        .into_iter()
        .enumerate()
        {
            let r = rect(
                b.left() + pitch * (i % cols) as f32,
                y + 50. * (i / cols) as f32,
                pitch - 10.,
                40.,
            );
            let selected = self.prefs.backdrop_mode() == mode;
            let q = u.hit(("backdrop", i), r, false);
            let color = if selected { s.ink } else { s.text };
            u.fill(
                r,
                s.button(r),
                if selected {
                    s.accent
                } else {
                    s.card.alpha(if q.hovered { 0.65 } else { 0.36 })
                },
            );
            u.icon(rect(r.left() + 9., r.top(), 24., 40.), 17., icon, color);
            u.text(
                rect(r.left() + 37., r.top(), r.width() - 43., 40.),
                name,
                13.,
                Weight::Semibold,
                color,
            );
            if q.clicked {
                self.prefs.backdrop = Some(mode);
                self.modified();
                u.c.request_repaint();
            }
        }
        y += 50. * (4 / cols) as f32;
        if self.prefs.backdrop_mode() != Backdrop::Solid {
            return y;
        }
        let pitch = ((width - 100.) / SWATCHES.len() as f32).min(44.);
        for (i, col) in SWATCHES.iter().enumerate() {
            let a = rect(b.left() + pitch * i as f32, y + 5., pitch - 6., pitch - 6.);
            let q = u.hit(("swatch", i), a, false);
            let c = Color::hex(*col);
            u.fill(a, s.button(a), c);
            u.stroke(a, s.button(a), Color::white(0.32));
            if self.prefs.fixed_color().to_hex() == *col {
                u.icon(a, 20., Icon::CheckCircle, s.text)
            }
            if q.clicked {
                let (h, s, v) = c.to_hsv();
                self.prefs.fixed_hsv = [h, s, v];
                self.modified();
                u.c.request_repaint();
            }
        }
        u.right(
            rect(b.left() + width - 100., y + 3., 100., pitch),
            &format!("#{:06X}", self.prefs.fixed_color().to_hex()),
            14.,
            s.text,
        );
        y += pitch + 12.;
        let field = rect(b.left(), y, width, 108.);
        let hue = rect(b.left(), field.bottom() + 15., width, 16.);
        let original = self.prefs.fixed_hsv;
        let [h, sat, v] = &mut self.prefs.fixed_hsv;
        for (name, r) in [("sv", field), ("hue", hue)] {
            let q = u.hit(name, r, true);
            if (q.held || q.released)
                && let Some(p) = q.pointer
            {
                let x = ((p.x - r.left()) / width).clamp(0., 1.);
                if name == "sv" {
                    *sat = x;
                    *v = 1. - ((p.y - r.top()) / r.height()).clamp(0., 1.);
                } else {
                    *h = x;
                }
            }
        }
        u.ramp(
            field,
            Color::WHITE,
            Color::from_hsv(*h, 1., 1.),
            vec2(1., 0.),
        );
        u.ramp(field, Color::black(0.), Color::BLACK, vec2(0., 1.));
        for i in 0..6 {
            let k = i as f32 / 6.;
            u.ramp(
                rect(hue.left() + width * k, hue.top(), width / 6., hue.height()),
                Color::from_hsv(k, 1., 1.),
                Color::from_hsv(k + 1. / 6., 1., 1.),
                vec2(1., 0.),
            );
        }
        for center in [
            vec2(
                field.left() + width * *sat,
                field.bottom() - field.height() * *v,
            ),
            vec2(hue.left() + width * *h, hue.center().y),
        ] {
            let marker = rect(center.x - 6., center.y - 6., 12., 12.);
            u.stroke(marker.expand(1.), 7., Color::BLACK);
            u.stroke(marker, 6., Color::WHITE);
            u.stroke(marker.shrink(1.), 5., Color::WHITE);
        }
        if self.prefs.fixed_hsv != original {
            self.modified();
            u.c.request_repaint();
        }
        u.text(
            rect(b.left(), hue.bottom() + 9., width, 24.),
            "Açık renkler, metinlerin okunabilmesi için koyulaştırılır.",
            12.,
            Weight::Regular,
            s.muted,
        );
        hue.bottom() + 38.
    }

    pub(super) fn paint_background(&mut self, ctx: &mut Context, skin: Skin, login: bool) {
        let full = ctx.screen;
        let mode = if login {
            Backdrop::Theme
        } else {
            self.prefs.backdrop_mode()
        };
        let song = self
            .deck
            .current
            .as_ref()
            .filter(|_| matches!(mode, Backdrop::Cover | Backdrop::Animated));
        let art = song.and_then(|t| self.colors.get(&t.source)).copied();
        let cover = song.and_then(|t| self.covers.get(&t.source).copied().flatten());
        let patches = song.and_then(|t| self.patches.get(&t.source));
        let photo = mode == Backdrop::Cover && patches.is_some();
        let key = BackgroundKey {
            palette: self.prefs.palette,
            flat: skin.flat,
            mode,
            art,
            cover,
            login,
        };
        let solid = mode == Backdrop::Solid;
        let changed = self.background.is_none_or(|(old, _)| old != key);
        ctx.clear_color = if solid {
            let c = self.prefs.fixed_color();
            c.lerp(Color::BLACK, (1. - 0.27 / c.luma().max(0.01)).clamp(0., 1.))
        } else {
            skin.bottom
        };
        if solid || changed {
            if let Some((image, _, _)) = self.fading.take() {
                ctx.remove_image(image);
            }
            if let Some((old_key, old)) = self.background.take() {
                if !solid && !login && !old_key.login && !self.prefs.reduce {
                    self.fading = Some((old, ctx.time, self.last_background_uv));
                } else {
                    ctx.remove_image(old);
                }
            }
            if !solid {
                let image = if let Some(pic) = patches.filter(|_| photo) {
                    pic.wallpaper(ctx, skin.bottom)
                } else {
                    let mut bg = skin;
                    if let Some((a, b)) = art.filter(|_| mode == Backdrop::Animated) {
                        bg.top = skin.top.lerp(Color::hex(a), 0.65);
                        bg.bottom = skin.bottom.lerp(Color::hex(b), 0.7);
                    }
                    style::backdrop(
                        ctx,
                        bg,
                        login,
                        patches.filter(|_| mode == Backdrop::Animated),
                    )
                };
                self.background = Some((key, image));
            }
        }
        let eq = if self.deck.player.is_some() {
            Some(self.deck.eq.as_ref())
        } else {
            self.monitor.as_ref().map(|m| m.eq.as_ref())
        };
        let uv = if photo {
            let scale = full.width().max(full.height());
            let w = full.width() / scale;
            let h = full.height() / scale;
            rect((1. - w) * 0.5, (1. - h) * 0.5, w, h)
        } else {
            self.motion.frame(
                ctx,
                song.filter(|_| mode == Backdrop::Animated),
                skin.top,
                !self.deck.paused,
                eq,
            )
        };
        self.last_background_uv = uv;
        if let Some((_, image)) = self.background {
            ctx.background().image(full, 0., image, uv, Color::WHITE);
        }
        if let Some((old, start, old_uv)) = self.fading {
            let t = ((ctx.time - start) / 0.32).clamp(0., 1.) as f32;
            if t >= 1. || self.prefs.reduce {
                self.fading = None;
                ctx.remove_image(old);
            } else {
                ctx.background().image(
                    full,
                    0.,
                    old,
                    old_uv,
                    Color::white(1. - t * t * (3. - 2. * t)),
                );
                ctx.request_repaint();
            }
        }
    }
}
#[derive(Clone, Copy, PartialEq)]
pub(super) struct BackgroundKey {
    palette: usize,
    flat: bool,
    mode: Backdrop,
    art: Option<(u32, u32)>,
    cover: Option<ImageId>,
    login: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_glass::headless::Headless;
    #[test]
    fn modes_and_palettes_survive_restart_and_reset_preserves_library() {
        let p: Prefs = serde_json::from_str(r#"{"ambient":false}"#).unwrap();
        assert_eq!(p.backdrop_mode(), Backdrop::Theme);
        let mut app = Studio::new(Prefs {
            guest: true,
            palette: style::COLORS.len() - 1,
            backdrop: Some(Backdrop::Solid),
            fixed_hsv: [0.25, 0.6, 0.8],
            files: vec!["a.wav".into()],
            level: 0.1,
            ..Default::default()
        });
        let restored: Prefs =
            serde_json::from_slice(&serde_json::to_vec(&app.prefs).unwrap()).unwrap();
        assert_eq!(restored.backdrop_mode(), Backdrop::Solid);
        assert_eq!(restored.fixed_color(), app.prefs.fixed_color());
        assert_eq!(restored.palette, style::COLORS.len() - 1);
        app.reset_appearance();
        assert_eq!(app.prefs.level, 0.1);
        assert_eq!(app.prefs.files.len(), 1);
        assert_eq!(app.prefs.backdrop_mode(), Backdrop::Animated);
        let base = Skin::new(false, 0);
        for i in 12..style::COLORS.len() {
            let skin = Skin::new(false, i);
            for (a, b) in [
                (base.top, skin.top),
                (base.text, skin.text),
                (base.card, skin.card),
                (base.play, skin.play),
                (base.player, skin.player),
            ] {
                assert_ne!(a, b)
            }
        }
    }

    #[test]
    fn frame_and_button_radii_are_independent_in_both_styles() {
        for flat in [true, false] {
            let frame = rect(0., 0., 100., 100.);
            let button = rect(0., 0., 100., 32.);
            for (a, b) in [(0, 100), (100, 0)] {
                let mut p = Prefs::default();
                p.glass[4] = a;
                p.button_round = b;
                let skin = Skin::new(flat, 0).custom(p.glass, p.button_round);
                assert!((skin.frame(frame) - f32::from(a) * 0.5).abs() < 0.01);
                assert_eq!(skin.button(button), f32::from(b) * 0.16);
                assert!((skin.radius - f32::from(a) * 0.44).abs() < 0.001);
            }
        }
    }
    #[test]
    fn background_switches_drop_previous_image_and_freeze_cover() {
        let mut h = Headless::new(890, 615, 1.).unwrap();
        let mut app = Studio::new(Prefs {
            guest: true,
            backdrop: Some(Backdrop::Cover),
            ..Default::default()
        });
        app.page = Page::Themes;
        let mut song = spotify::user("example", "Demo").unwrap();
        song.source = Source::Track("example".into());
        app.deck.current = Some(song.clone());
        app.deck.paused = false;
        h.step(&mut app, 0.05, &[]);
        assert!(app.background.unwrap().0.cover.is_none());
        let im = image::RgbaImage::from_pixel(12, 12, image::Rgba([235, 7, 44, 255]));
        app.patches
            .insert(song.source.clone(), ambient::Patches::sample(&im));
        app.colors.insert(song.source.clone(), style::colors(&im));
        let id = h.ctx.add_image(12, 12, im.into_raw());
        app.covers.insert(song.source.clone(), Some(id));
        h.step(&mut app, 0.05, &[]);
        let uv = app.last_background_uv;
        assert!(uv.height() < 1.);
        h.step(&mut app, 0.1, &[]);
        assert_eq!(app.last_background_uv, uv);
        app.prefs.backdrop = Some(Backdrop::Animated);
        h.step(&mut app, 0.05, &[]);
        assert_ne!(app.last_background_uv, uv);
        app.prefs.backdrop = Some(Backdrop::Solid);
        h.step(&mut app, 0.05, &[]);
        assert!(app.background.is_none() && app.fading.is_none());
        assert_eq!(h.ctx.clear_color, app.prefs.fixed_color());
    }
}
