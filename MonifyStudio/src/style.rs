use rust_glass::prelude::*;

pub const COLORS: [(&str, &str); 20] = [
    ("Monify", ""),
    ("Catppuccin", include_str!("../themes/catppuccin-mocha.css")),
    ("Deep Sea", include_str!("../themes/deep-sea.css")),
    ("Dracula", include_str!("../themes/dracula.css")),
    ("Ember", include_str!("../themes/ember.css")),
    ("Everforest", include_str!("../themes/everforest.css")),
    ("Gruvbox", include_str!("../themes/gruvbox.css")),
    ("Nord", include_str!("../themes/nord.css")),
    ("Rosé Pine", include_str!("../themes/rose-pine.css")),
    ("Sakura", include_str!("../themes/sakura.css")),
    ("Tokyo Night", include_str!("../themes/tokyo-night.css")),
    ("True Black", include_str!("../themes/true-black.css")),
    ("Bosphorus", include_str!("../themes/bosphorus.css")),
    ("Carmine", include_str!("../themes/carmine.css")),
    ("Saffron", include_str!("../themes/saffron.css")),
    ("Orchid", include_str!("../themes/orchid.css")),
    ("Matcha", include_str!("../themes/matcha.css")),
    ("Cobalt", include_str!("../themes/cobalt.css")),
    ("Copper", include_str!("../themes/copper.css")),
    ("Glacier", include_str!("../themes/glacier.css")),
];
fn property<'a>(data: &'a str, token: &str) -> Option<&'a str> {
    data.lines().map(str::trim).find_map(|s| {
        s.strip_prefix(token)?
            .strip_prefix(':')
            .map(|v| v.trim().trim_end_matches(';'))
    })
}
fn hue(css: &str, key: &str, fallback: u32) -> Color {
    Color::hex(
        property(css, key)
            .and_then(|v| u32::from_str_radix(v.trim_start_matches('#'), 16).ok())
            .unwrap_or(fallback),
    )
}
#[derive(Clone, Copy)]
pub struct Skin {
    pub accent: Color,
    pub text: Color,
    pub muted: Color,
    pub top: Color,
    pub bottom: Color,
    pub ink: Color,
    pub gap: f32,
    pub side: f32,
    pub row: f32,
    pub radius: f32,
    pub surface: Color,
    pub card: Color,
    pub player: Color,
    pub play: Color,
    frame_round: f32,
    button_round: f32,
    pub width: f32,
    pub space: f32,
    pub flat: bool,
    pub material: Material,
}
impl Skin {
    pub fn button(self, r: Rect) -> f32 {
        r.height().min(r.width()) * 0.5 * self.button_round
    }
    pub fn frame(self, r: Rect) -> f32 {
        let half = r.width().min(r.height()) * 0.5;
        // Keep the original small corners at the default slider position.
        let base = (half * 0.4).min(12.);
        if self.frame_round <= 0.61 {
            base * self.frame_round / 0.61
        } else {
            base + (half - base) * ((self.frame_round - 0.61) / 0.39).powi(2)
        }
    }
    pub fn custom(mut self, p: [u8; 5], button_round: u8) -> Self {
        let [clear, blur, bend, shine, round] = p.map(|n| f32::from(n) / 100.);
        self.frame_round = round;
        self.button_round = f32::from(button_round) / 100.;
        self.radius = round * 44.;
        if !self.flat {
            self.material.blur = blur * 9.;
            self.material.tint = Some(self.surface.alpha((1. - clear) * 0.85));
            self.material.refraction *= bend * 2.;
            self.material.outer_refraction *= bend * 2.;
            self.material.dispersion *= bend * 2.;
            self.material.rim *= shine * 2.;
            self.material.inner_glow *= shine * 2.;
            self.material.shadow = 0.03;
            self.material.dark_range = (0.08, 0.57);
            self.material.saturation = 1.08;
        }
        self
    }
    pub fn new(flat: bool, idx: usize) -> Self {
        static SKINS: std::sync::LazyLock<[[Skin; COLORS.len()]; 2]> =
            std::sync::LazyLock::new(|| {
                std::array::from_fn(|flat| std::array::from_fn(|i| Skin::parse(flat != 0, i)))
            });
        SKINS[usize::from(flat)][idx]
    }
    fn parse(flat: bool, idx: usize) -> Self {
        let data = if flat {
            include_str!("../themes/spotify.css")
        } else {
            include_str!("../themes/liquid-glass.css")
        };
        let number = |k: &str, d| {
            property(data, k)
                .and_then(|s| s.trim_end_matches("px").parse().ok())
                .unwrap_or(d)
        };
        let css = COLORS[idx].1;
        let accent = hue(css, "--accent", if flat { 0x45e698 } else { 0xc0adff });
        let base = hue(css, "--bg-top", if flat { 0x111113 } else { 0x30293f });
        let deep = hue(css, "--bg-bottom", 0x0c0c16);
        let surface = base.lerp(deep, 0.32).lerp(accent, 0.055);
        let mut material =
            Material::REGULAR.tinted(Color::hex(0x1a1627).alpha(number("--glass-tint", 0.22)));
        material.blur = number("--blur", 28.);
        material.refraction *= number("--refraction", 1.);
        material.rim *= number("--edge-light", 1.);
        Self {
            accent,
            surface,
            card: base.lerp(accent, 0.34),
            player: deep.lerp(base, 0.42),
            play: hue(css, "--play-bg", accent.to_hex()),
            text: hue(css, "--text", 0xfaf9ff),
            muted: hue(css, "--muted", 0xb9b7cb),
            ink: hue(css, "--ink", 0x1b1033),
            top: hue(css, "--bg-top", if flat { 0x000000 } else { 0x42424c }),
            bottom: hue(css, "--bg-bottom", if flat { 0x000000 } else { 0x0c0c16 }),
            gap: number("--gap", 12.),
            side: number("--library-width", 304.),
            row: number("--row-height", 48.),
            radius: number("--radius", 20.),
            frame_round: 0.61,
            button_round: 1.,
            width: number("--cover-size", 155.),
            space: number("--cover-space", 18.),
            flat,
            material,
        }
    }
}
pub struct Canvas<'c> {
    pub c: &'c mut Context,
    pub skin: Skin,
    pub layer: usize,
    pub clip: Rect,
    pub mask: u32,
}
impl Canvas<'_> {
    pub fn motion(
        &mut self,
        key: impl std::hash::Hash,
        r: Rect,
        target: f32,
        tuning: Tuning,
    ) -> f32 {
        if !r.intersects(&self.clip) {
            return target;
        }
        let id = Id::new(("motion", key));
        if self.c.theme.reduce_motion {
            self.c.set(id, Spring::new(target));
            return target;
        }
        self.c.animate(id, target, tuning)
    }
    fn painter(&mut self, clip: Rect) -> rust_glass::Painter<'_> {
        let mut painter = self.c.painter(self.layer, clip);
        painter.mask = self.mask;
        painter
    }
    // The sidebar and transport sit on the existing album gradient. Reuse
    // it through a translucent fill instead of recapturing the whole viewport.
    pub fn panel(&mut self, r: Rect, light: bool) {
        let s = self.skin;
        if !light || s.flat {
            self.glass(r, s.radius);
            return;
        }
        if let Some(tint) = s.material.tint {
            self.fill(r, s.radius, tint);
        }
        let rim = (0.10 + s.material.rim * 0.17).min(0.40);
        self.gradient(r, s.radius, Color::white(0.066), Color::white(0.028));
        self.stroke(r, s.radius, Color::white(rim));
        self.stroke(
            r.shrink(1.3),
            (s.radius - 1.3).max(0.),
            Color::white(rim * 0.23),
        );
    }
    pub fn glass(&mut self, r: Rect, corner: f32) {
        if !r.intersects(&self.clip) {
            return;
        }
        if self.skin.flat {
            self.fill(r, corner, self.skin.surface);
            return;
        }
        let mut g = Glass::new(r, corner, self.skin.material).darkness(1.);
        if !self.c.theme.reduce_motion
            && let Some(p) = self.c.input.pointer.filter(|p| r.contains(*p))
        {
            g = g.glow(p, 0.14)
        }
        self.painter(self.clip).glass(&g);
        self.painter(self.clip)
            .stroke(r, corner, 0.75, Color::white(0.15));
    }
    pub fn fill(&mut self, r: Rect, k: f32, col: Color) {
        if !r.intersects(&self.clip) {
            return;
        }
        self.painter(self.clip).fill(r, k, col)
    }
    pub fn gradient(&mut self, r: Rect, k: f32, a: Color, b: Color) {
        if !r.intersects(&self.clip) {
            return;
        }
        self.painter(self.clip)
            .gradient(r, k, a, b, vec2(0.85, 0.45))
    }
    pub fn ramp(&mut self, r: Rect, a: Color, b: Color, direction: Vec2) {
        if r.intersects(&self.clip) {
            self.painter(self.clip).gradient(r, 0., a, b, direction);
        }
    }
    pub fn shadow(&mut self, r: Rect, k: f32, softness: f32, col: Color) {
        self.painter(self.clip).shadow(r, k, softness, col);
    }
    pub fn line(&mut self, a: Vec2, b: Vec2, w: f32, col: Color) {
        self.painter(self.clip).line(a, b, w, col)
    }
    pub fn stroke(&mut self, r: Rect, k: f32, col: Color) {
        if !r.intersects(&self.clip) {
            return;
        }
        self.painter(self.clip).stroke(r, k, 1., col)
    }
    pub fn icon(&mut self, r: Rect, size: f32, i: Icon, col: Color) {
        if !r.intersects(&self.clip) {
            return;
        }
        self.painter(self.clip).icon(r.center(), size, i, col)
    }
    pub fn image(&mut self, r: Rect, k: f32, id: ImageId) {
        self.painter(self.clip)
            .image(r, k, id, rect(0., 0., 1., 1.), Color::white(1.))
    }
    pub fn text(&mut self, r: Rect, s: &str, size: f32, w: Weight, col: Color) {
        self.raw_text(r, crate::lang::tr(s), size, w, col)
    }
    pub fn raw_text(&mut self, r: Rect, s: &str, size: f32, w: Weight, col: Color) {
        if r.width() <= 1. || !self.clip.intersects(&r) {
            return;
        }
        let style = TextStyle::new(size).weight(w);
        let mut layout = self.c.text.layout(s, &style);
        if layout.size.x > r.width() {
            let mut ix: Vec<_> = s.char_indices().map(|(i, _)| i).take(140).collect();
            if !ix.is_empty() {
                while ix.len() > 1 {
                    let n = ix.len() / 2;
                    let l = self.c.text.layout(&format!("{}…", &s[..ix[n]]), &style);
                    if l.size.x <= r.width() {
                        ix.drain(..n);
                    } else {
                        ix.truncate(n);
                    }
                }
                layout = self.c.text.layout(&format!("{}…", &s[..ix[0]]), &style);
            }
        }
        self.painter(self.clip.intersect(r.expand(2.))).text(
            vec2(r.left(), r.center().y - layout.size.y / 2.),
            &layout,
            col,
        )
    }
    pub fn middle(&mut self, r: Rect, s: &str, size: f32, col: Color) {
        if !r.intersects(&self.clip) {
            return;
        }
        let s = crate::lang::tr(s);
        let l = self
            .c
            .text
            .layout(s, &TextStyle::new(size).weight(Weight::Semibold));
        self.painter(self.clip.intersect(r))
            .text_centered(r, &l, col, 1.);
    }
    pub fn hit(&mut self, key: impl std::hash::Hash, r: Rect, drag: bool) -> Response {
        let id = Id::new(key);
        if r.intersects(&self.clip) {
            self.c.focusable(id)
        }
        let q = self.c.interact(
            id,
            r,
            self.clip,
            self.layer,
            if drag { Sense::Drag } else { Sense::Click },
        );
        if self.c.shows_focus(id) {
            self.stroke(r, 9., self.skin.accent)
        }
        q
    }
    pub fn tool(&mut self, key: &str, r: Rect, icon: Icon, active: bool) -> bool {
        let e = self.hit(key, r, false);
        let hover = self.motion(("tool", key), r, f32::from(e.hovered), Tuning::SNAP);
        if hover > 0. {
            self.fill(
                r,
                self.skin.button(r),
                self.skin
                    .accent
                    .alpha(if e.held { 0.20 } else { hover * 0.10 }),
            )
        }
        self.icon(
            r,
            20.,
            icon,
            if active {
                self.skin.accent
            } else {
                self.skin.muted.lerp(self.skin.text, hover)
            },
        );
        e.clicked
    }
    pub fn button(&mut self, r: Rect, s: &str, bright: bool) -> bool {
        let q = self.hit((s, r.left().round() as i32), r, false);
        let p = self.skin;
        let a = if bright {
            p.accent
                .lerp(Color::white(1.), if q.hovered { 0.22 } else { 0. })
        } else {
            p.card.alpha(if q.hovered { 0.79 } else { 0.46 })
        };
        let k = p.button(r);
        self.fill(r, k, a);
        if !bright {
            self.stroke(r, k, Color::white(0.13))
        }
        self.middle(r, s, 13., if bright { p.ink } else { p.text });
        q.clicked
    }
    pub fn slider(&mut self, key: &str, r: Rect, value: f32) -> Option<f32> {
        self.slider_mode(key, r, value, key == "manual-gain")
    }
    pub fn slider_mode(&mut self, key: &str, r: Rect, value: f32, live: bool) -> Option<f32> {
        let q = self.hit(key, r, true);
        let mut v = value.clamp(0., 1.);
        if (q.held || q.released)
            && let Some(p) = q.pointer
        {
            v = ((p.x - r.left()) / r.width()).clamp(0., 1.)
        }
        let bar = rect(r.left(), r.center().y - 2., r.width(), 4.);
        self.fill(bar, 2., Color::white(0.18));
        self.fill(
            rect(bar.left(), bar.top(), v * bar.width(), 4.),
            2.,
            if q.hovered || q.held {
                self.skin.accent
            } else {
                Color::white(0.9)
            },
        );
        let width = if q.held { 23. } else { 19. };
        self.fill(
            rect(
                bar.left() + v * bar.width() - width / 2.,
                bar.center().y - 6.5,
                width,
                13.,
            ),
            7.,
            Color::hex(0xf6f6f6),
        );
        (q.released || (live && q.held && value != v)).then_some(v)
    }
    pub fn pill(&mut self, r: Rect, label: &str, selected: bool, gloss: bool) -> bool {
        let s = self.skin;
        let q = self.hit(("pill", label), r, false);
        let k = s.button(r);
        if gloss {
            if selected {
                self.gradient(r, k, s.accent.lerp(s.text, 0.16), s.accent);
                self.stroke(r, k, Color::white(0.27));
            } else {
                self.glass(r, k)
            }
        } else {
            self.fill(
                r,
                k,
                if selected {
                    s.accent
                } else {
                    s.card.alpha(0.5)
                },
            )
        }
        if q.hovered {
            self.fill(r, k, Color::white(0.09))
        }
        self.middle(r, label, 13., if selected { s.ink } else { s.text });
        q.clicked
    }
    pub fn words(&mut self, text: &str, size: f32) -> f32 {
        let text = crate::lang::tr(text);
        self.c
            .text
            .layout(text, &TextStyle::new(size).weight(Weight::Semibold))
            .size
            .x
    }
    pub fn center(&mut self, r: Rect, text: &str, size: f32, weight: Weight, c: Color) {
        if !r.intersects(&self.clip) {
            return;
        }
        let text = crate::lang::tr(text);
        let l = self
            .c
            .text
            .layout(text, &TextStyle::new(size).weight(weight));
        if l.size.x > r.width() {
            self.text(r, text, size, weight, c);
            return;
        }
        self.painter(self.clip.intersect(r))
            .text_centered(r, &l, c, 1.)
    }
    pub fn right(&mut self, r: Rect, text: &str, size: f32, c: Color) {
        if !r.intersects(&self.clip) {
            return;
        }
        let text = crate::lang::tr(text);
        let width = self
            .c
            .text
            .layout(text, &TextStyle::new(size))
            .size
            .x
            .min(r.width());
        self.text(
            rect(r.right() - width - 1., r.top(), width + 1., r.height()),
            text,
            size,
            Weight::Regular,
            c,
        )
    }
    pub fn play_button(&mut self, id: &str, r: Rect, playing: bool) -> bool {
        let q = self.hit(id, r, false);
        let hover = self.motion(("play-hover", id), r, f32::from(q.hovered), Tuning::SNAP);
        let press = self.motion(("play-press", id), r, f32::from(q.held), Tuning::PRESS);
        let r = if self.c.theme.reduce_motion {
            r
        } else {
            r.expand(hover * 1.4 - press * 2.3)
        };
        let k = self.skin.button(r);
        let col = self.skin.play;
        if hover > 0. {
            self.fill(
                r.expand(3.),
                self.skin.button(r.expand(3.)),
                col.alpha(0.16 * hover),
            );
        }
        self.painter(self.clip).gradient(
            r,
            k,
            col.lerp(Color::WHITE, 0.76),
            col.lerp(Color::WHITE, 0.25 * hover),
            vec2(0.12, 1.),
        );
        self.icon(
            r,
            r.height() * 0.59,
            if playing { Icon::Pause } else { Icon::Play },
            self.skin.ink,
        );
        q.clicked
    }
    pub fn note(&mut self, r: Rect, likes: bool) {
        let (a, b) = if likes {
            (0x4412e9, 0xbfe9de)
        } else {
            (0x504864, 0x1c192c)
        };
        self.gradient(r, self.skin.frame(r), Color::hex(a), Color::hex(b));
        self.icon(
            r,
            r.width() * 0.42,
            if likes { Icon::Heart } else { Icon::Music },
            self.skin.text,
        )
    }
}

// A small fixed texture avoids evaluating the soft pools of light on every frame.
pub fn backdrop(
    ctx: &mut Context,
    skin: Skin,
    login: bool,
    patches: Option<&crate::ambient::Patches>,
) -> ImageId {
    const W: usize = 256;
    const H: usize = 160;
    // Geometry is constant across albums. Generate it once, then only tint
    // the mask when artwork changes.
    static MASK: std::sync::LazyLock<Vec<f32>> = std::sync::LazyLock::new(|| {
        (0..W * H)
            .map(|i| {
                let x = (i % W) as f32 / (W - 1) as f32;
                let y = (i / W) as f32 / (H - 1) as f32;
                let pool = |cx: f32, cy: f32, rx: f32, ry: f32| {
                    (-((x - cx) / rx).powi(2) - ((y - cy) / ry).powi(2)).exp()
                };
                let deep = 1.34 * pool(0.50, 0.39, 0.145, 0.165)
                    + 1.22 * pool(0.30, 0.595, 0.124, 0.185)
                    + 1.20 * pool(0.71, 0.60, 0.119, 0.18)
                    + 0.72 * pool(0.52, 0.53, 0.23, 0.22);
                (deep + 0.1 * (1. - 2. * y).powi(2)).min(1.)
            })
            .collect()
    });
    let mut px = Vec::with_capacity(W * H * 4);
    if login {
        for j in 0..H {
            let y = j as f32 / (H - 1) as f32;
            let base = Color::hex(0x090911).lerp(Color::hex(0x211c37), (1. - y).powf(1.7));
            for i in 0..W {
                let x = i as f32 / (W - 1) as f32;
                let pool = (-((x - 0.66) / 0.45).powi(2) - ((y - 0.04) / 0.42).powi(2)).exp();
                let c = base.lerp(Color::hex(0x523891), 0.71 * pool);
                px.extend(c.to_array().map(|v| (v * 255.).round() as u8));
            }
        }
    } else {
        for (i, &t) in MASK.iter().enumerate() {
            let mut c = skin.top.lerp(skin.bottom, t);
            if let Some(cover) = patches {
                let x = (i % W) as f32 / (W - 1) as f32;
                let y = (i / W) as f32 / (H - 1) as f32;
                c = c.lerp(cover.tint(x, y), 0.48 - 0.22 * t);
            }
            px.extend(c.to_array().map(|v| (v * 255.).round() as u8));
        }
    }
    ctx.add_image(W as u32, H as u32, px)
}
// Quantize the artwork in a small RGB histogram. Saturation breaks ties with borders.
pub fn colors(img: &image::RgbaImage) -> (u32, u32) {
    let mut bins = [(0u32, [0u32; 3]); 512];
    for p in img.pixels().step_by(5) {
        let [r, g, b, a] = p.0;
        if a < 128 {
            continue;
        }
        let bin = &mut bins[((r >> 5) as usize) * 64 + ((g >> 5) as usize) * 8 + (b >> 5) as usize];
        let weight = 1 + u32::from(r.max(g).max(b) - r.min(g).min(b)) / 10;
        bin.0 += weight;
        for i in 0..3 {
            bin.1[i] += u32::from(p[i]) * weight
        }
    }
    bins.sort_unstable_by_key(|b| std::cmp::Reverse(b.0));
    let mean = |(n, sum): (u32, [u32; 3])| sum.map(|v| v / n.max(1));
    let a = mean(bins[0]);
    let b = bins
        .iter()
        .take_while(|v| v.0 > bins[0].0 / 6)
        .copied()
        .map(mean)
        .find(|v| (0..3).map(|k| a[k].abs_diff(v[k])).sum::<u32>() > 135)
        .unwrap_or(a);
    let tint = |v: [u32; 3], max: u32| {
        v.into_iter().fold(0, |n, c| {
            (n << 8) + (c * max / v.into_iter().max().unwrap().max(60) + 6)
        })
    };
    (tint(a, 73), tint(b, 37))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn css_values() {
        let g = Skin::new(false, 0);
        assert_eq!((g.gap, g.row, g.radius, g.side), (12., 48., 20., 304.));
        assert_eq!(Skin::new(true, 0).side, 320.);
        for i in 1..COLORS.len() {
            assert_ne!(Skin::new(false, i).accent.to_hex(), g.accent.to_hex())
        }
    }
}
