use super::*;
use Weight::{Bold, Regular};
use rustify_audio::eq::{BASIC, EqConfig, PRO_FREQ};

pub(super) struct ResponseCurve {
    key: (EqConfig, u32, bool),
    points: [f32; 181],
}

impl Studio {
    pub(super) fn fx(&mut self, u: &mut Canvas, b: Rect) -> f32 {
        let s = u.skin;
        let (x, y, w) = (b.left(), b.top(), b.width());
        u.text(rect(x, y, w - 210., 45.), "Ekolayzır", 28., Bold, s.text);
        let mut changed = false;
        if u.button(
            rect(x + w - 212., y + 4., 106., 36.),
            if self.prefs.pro { "12 bant" } else { "6 bant" },
            false,
        ) {
            self.prefs.pro = !self.prefs.pro;
            changed = true
        }
        if u.button(
            rect(x + w - 96., y + 4., 96., 36.),
            if self.prefs.eq { "Açık" } else { "Kapalı" },
            self.prefs.eq,
        ) {
            self.prefs.eq = !self.prefs.eq;
            changed = true
        }
        u.text(
            rect(x, y + 46., w, 23.),
            if self.deck.online() {"Spotify yayını ekolayzır ve efektleri desteklemiyor. Ayarlar yerel dosyalarda geçerli."} else {"Ekolayzır ve efektler bu Mac’te çalınan yerel dosyalara uygulanır."},
            14.,
            Regular,
            s.muted,
        );
        let box_r = rect(x, y + 84., w, 231.);
        u.fill(box_r, 18., Color::black(0.29));
        u.stroke(box_r, 18., Color::white(0.15));
        let chart = box_r.shrink2(vec2(45., 37.)).translate(vec2(5., 0.));
        let pro = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11];
        let bands: &[usize] = if self.prefs.pro { &pro } else { &BASIC };
        if !bands.contains(&self.band) {
            self.band = bands[0]
        }
        let hz = |fraction: f32| {
            let n = fraction * (bands.len() - 1) as f32;
            let i = (n as usize).min(bands.len() - 2);
            let a = PRO_FREQ[bands[i]];
            a * (PRO_FREQ[bands[i + 1]] / a).powf(n - i as f32)
        };
        if chart.intersects(&u.clip) && self.prefs.response {
            let key = (
                self.prefs.config(),
                self.deck.eq.sample_rate().max(32000),
                self.prefs.pro,
            );
            if self.response.as_ref().is_none_or(|curve| curve.key != key) {
                let freq: [f32; 181] = std::array::from_fn(|i| hz(i as f32 / 180.));
                let mut points = [0.; 181];
                key.0.response_db(key.1 as f32, &freq, &mut points);
                self.response = Some(ResponseCurve { key, points });
            }
            let out = &self.response.as_ref().unwrap().points;
            for (i, v) in out.iter().enumerate() {
                let px = chart.left() + chart.width() * i as f32 / 180.;
                u.line(
                    vec2(px, chart.bottom()),
                    vec2(
                        px,
                        chart.center().y - v.clamp(-6., 6.) * chart.height() / 12.,
                    ),
                    chart.width() / 180. + 0.5,
                    s.accent.alpha(0.16),
                );
            }
        } else if chart.intersects(&u.clip)
            && self.deck.player.is_some()
            && !self.deck.paused
            && !self.prefs.reduce
        {
            let edges: [f32; 41] = std::array::from_fn(|i| hz(i as f32 / 40.));
            self.spectrum.read(&self.deck.eq, &edges, &mut self.levels);
            for (i, v) in self.levels.iter().enumerate() {
                let cw = chart.width() / 40.;
                let height = v * chart.height();
                u.fill(
                    rect(
                        chart.left() + i as f32 * cw,
                        chart.bottom() - height,
                        cw - 2.,
                        height,
                    ),
                    2.,
                    s.accent.alpha(0.14),
                )
            }
        }
        for n in 0..=4 {
            let h = chart.top() + n as f32 * chart.height() / 4.;
            u.line(
                vec2(chart.left(), h),
                vec2(chart.right(), h),
                1.,
                Color::white(if n == 2 { 0.22 } else { 0.075 }),
            );
            u.middle(
                rect(x + 3., h - 10., 39., 20.),
                [" +6", " +3", " 0", " −3", " −6"][n],
                11.,
                s.muted,
            )
        }
        let pitch = chart.width() / (bands.len() - 1) as f32;
        let mut points = vec![];
        for (i, &k) in bands.iter().enumerate() {
            let px = chart.left() + pitch * i as f32;
            let z = rect(
                px - pitch.min(44.) / 2.,
                chart.top() - 9.,
                pitch.min(44.),
                chart.height() + 18.,
            );
            let q = u.hit(("gain", k), z, true);
            if q.held || q.clicked {
                self.band = k
            }
            if self.band == k && !self.editing_query {
                use rust_glass::input::Key;
                let step =
                    u.c.input.take_key(Key::Up) as i32 - u.c.input.take_key(Key::Down) as i32;
                if step != 0 {
                    self.prefs.eq = true;
                    self.prefs.gains[k] = (self.prefs.gains[k] + step as f32 / 10.).clamp(-6., 6.);
                    changed = true
                }
            }
            if q.double_clicked {
                self.prefs.gains[k] = 0.;
                changed = true
            } else if q.held
                && let Some(p) = q.pointer
            {
                self.prefs.gains[k] =
                    (((chart.center().y - p.y) * 12. / chart.height()).clamp(-6., 6.) * 10.)
                        .round()
                        / 10.;
                self.prefs.eq = true;
                changed = true
            }
            let gain = self.prefs.gains[k];
            let py = chart.center().y - gain * chart.height() / 12.;
            let tone = Color::hex(0xe0ccff).lerp(s.accent, i as f32 / (bands.len() - 1) as f32);
            u.line(
                vec2(px, chart.top()),
                vec2(px, chart.bottom()),
                1.,
                Color::white(0.065),
            );
            u.middle(
                rect(px - 24., box_r.top() + 5., 48., 24.),
                &format!("{gain:+.1}"),
                11.,
                tone,
            );
            u.middle(
                rect(px - 23., chart.bottom() + 7., 46., 24.),
                &format_freq(PRO_FREQ[k]),
                12.,
                s.muted,
            );
            points.push((vec2(px, py), tone, q.hovered || q.held || self.band == k));
        }
        for pair in points.windows(2) {
            let (a, c, _) = pair[0];
            let (z, d, _) = pair[1];
            let mut prev = a;
            for i in 1..=24 {
                let t = i as f32 / 24.;
                let next = vec2(
                    a.x + (z.x - a.x) * t,
                    a.y + (z.y - a.y) * t * t * (3. - 2. * t),
                );
                u.line(prev, next, 2.6, c.lerp(d, t));
                prev = next
            }
        }
        for (p, col, on) in points {
            let r = rect(p.x - 6., p.y - 6., 12., 12.);
            u.fill(r.expand(if on { 7. } else { 4. }), 13., col.alpha(0.22));
            u.fill(r, 6., s.text);
            u.stroke(r, 6., Color::white(0.9));
        }
        let yy = box_r.bottom() + 14.;
        if u.button(
            rect(x, yy, 162., 33.),
            if self.prefs.auto {
                "Otomatik kazanç"
            } else {
                "Sabit kazanç"
            },
            self.prefs.auto,
        ) {
            self.prefs.eq = true;
            self.prefs.auto = !self.prefs.auto;
            changed = true
        }
        let db = self.deck.eq.preamp_db();
        u.text(
            rect(x + 178., yy, w - 320., 33.),
            &format!("{db:.1} dB  ·  Sınırlayıcı"),
            13.,
            Regular,
            s.muted,
        );
        if u.button(rect(x + w - 124., yy, 124., 33.), "Tümünü sıfırla", false) {
            self.prefs.preset(0);
            self.prefs.fx = 0;
            self.prefs.preamp = 0.;
            self.prefs.auto = true;
            changed = true
        }
        let yy = yy + 46.;
        if u.button(
            rect(x, yy, 149., 32.),
            if self.prefs.response {
                "Yanıt · dB"
            } else {
                "Spektrum"
            },
            self.prefs.response,
        ) {
            self.prefs.response = !self.prefs.response;
            changed = true
        }
        if !self.prefs.auto {
            if let Some(n) = u.slider(
                "manual-gain",
                rect(x + 176., yy + 3., w - 190., 26.),
                (self.prefs.preamp + 18.) / 24.,
            ) {
                self.prefs.eq = true;
                self.prefs.preamp = (n * 240.).round() / 10. - 18.;
                changed = true
            }
        } else {
            u.text(
                rect(x + 163., yy, w - 168., 32.),
                "Bandı seç · ↑ ↓ 0,1 dB · Çift tıkla ve sıfırla",
                12.,
                Regular,
                s.muted,
            );
        }
        let yy = yy + 47.;
        u.text(rect(x, yy, w, 30.), "Efektler", 20., Bold, s.text);
        let fw = (w + 8.) / 4.;
        for (i, label) in [
            "Efektsiz",
            "Su altı",
            "Su altı dalgası",
            "Lo-Fi",
            "Telefon",
            "Yankı",
            "Koro",
            "Reverb",
        ]
        .iter()
        .enumerate()
        {
            let r = rect(
                x + fw * (i % 4) as f32,
                yy + 41. + 41. * (i / 4) as f32,
                fw - 8.,
                33.,
            );
            if u.button(r, label, i == self.prefs.fx) {
                self.prefs.fx = i;
                self.prefs.eq = true;
                changed = true
            }
        }
        let yy = yy + 139.;
        u.text(
            rect(x, yy, w, 30.),
            "Ekolayzır profilleri",
            20.,
            Bold,
            s.text,
        );
        for (i, (name, gains)) in PRESETS.iter().skip(1).enumerate() {
            let r = rect(
                x + fw * (i % 4) as f32,
                yy + 41. + 41. * (i / 4) as f32,
                fw - 8.,
                33.,
            );
            if u.button(r, name, BASIC.map(|j| self.prefs.gains[j]) == *gains) {
                self.prefs.preset(i + 1);
                changed = true
            }
        }
        let yy = yy + 172.;
        u.text(rect(x, yy, w, 30.), "Kişisel profiller", 20., Bold, s.text);
        for i in 0..3 {
            let r = rect(x, yy + 40. + i as f32 * 43., w, 36.);
            let p = &mut self.prefs;
            let label = match &p.slots[i] {
                Some(v) => format!(
                    "{}  ·  {} bant  ·  {:+.1} dB",
                    i + 1,
                    if v.pro { 12 } else { 6 },
                    v.gains[1]
                ),
                None => format!("{}  ·  Boş", i + 1),
            };
            u.text(
                rect(x, r.top(), w - 230., 36.),
                &label,
                14.,
                Regular,
                s.muted,
            );
            if u.button(
                rect(r.right() - 220., r.top(), 106., 34.),
                &format!("Kaydet {}", i + 1),
                false,
            ) {
                p.slots[i] = Some(Snapshot {
                    gains: p.gains,
                    fx: p.fx,
                    pro: p.pro,
                    auto: p.auto,
                    preamp: p.preamp,
                });
                changed = true
            }
            if let Some(v) = &p.slots[i]
                && u.button(
                    rect(r.right() - 106., r.top(), 106., 34.),
                    &format!("Yükle {}", i + 1),
                    true,
                )
            {
                p.gains = v.gains;
                p.fx = v.fx;
                p.pro = v.pro;
                p.auto = v.auto;
                p.preamp = v.preamp;
                p.eq = true;
                changed = true
            }
        }
        if changed {
            self.prefs.sync(&self.deck.eq);
            self.modified();
            u.c.request_repaint()
        }
        yy + 166.
    }
}
fn format_freq(f: f32) -> String {
    if f >= 1000. {
        format!("{}k", f / 1000.)
    } else {
        f.to_string()
    }
}
