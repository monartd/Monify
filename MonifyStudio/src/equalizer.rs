use super::*;
use Weight::{Bold, Regular};
use rustify_audio::eq::{BASIC, EqConfig, PRO_FREQ};

pub(super) struct ResponseCurve {
    key: (EqConfig, u32, bool),
    points: [f32; 181],
}

// Short, band-rich pulses with quiet gaps for delay and reverb tails.
// Only generated on explicit request, never derived from a track.
fn test_signal() -> Vec<f32> {
    let mut seed = 421u32;
    let (mut low, mut mid, mut high) = (0., 0., 0.);
    (0..6 * 48000)
        .map(|frame| {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let white = seed as i32 as f32 / 2147483648.;
            low = 0.997 * low + 0.03 * white;
            mid = 0.96 * mid + 0.11 * white;
            high = 0.65 * high + 0.33 * white;
            let t = (frame % 48000) as f32;
            let envelope = (t.min(35520. - t) / 1440.).clamp(0., 1.);
            ((low + mid + high + 0.23 * white) * 0.075 * envelope).clamp(-0.15, 0.15)
        })
        .collect()
}

impl Studio {
    pub(super) fn stop_monitor(&mut self) {
        if let Some(monitor) = &mut self.monitor {
            monitor.stop();
        }
    }

    pub(super) fn monitor_events(&mut self, ctx: &mut Context) {
        if self.monitor.is_none() {
            return;
        }
        if self.remote.is_some() || self.deck.player.is_some() || self.eq_preview.is_some() {
            self.stop_monitor();
        }
        if self.monitor.as_ref().is_some_and(output::Monitor::finished) {
            if let Err(reason) = self.monitor.take().unwrap().finish() {
                self.notice = Some(lang::tr(reason).into());
            }
        } else {
            let animate = self.page == Page::Fx && !self.prefs.reduce && !self.prefs.response;
            ctx.request_repaint_after(Duration::from_millis(if animate { 33 } else { 180 }));
        }
    }

    fn confirm_monitor(&mut self) {
        // Never infer permission from a saved preset, a track change or an
        // already granted macOS permission. Confirm every listening session.
        if self.monitor.is_some()
            || self.remote.is_some()
            || self.deck.player.is_some()
            || self.eq_preview.is_some()
        {
            return;
        }
        let (title, body, yes, no) = if self.prefs.lang == 0 {
            (
                "Mac çıkışında ekolayzır açılsın mı?",
                "Bu oturumda varsayılan stereo çıkıştaki diğer uygulamaların sesleri de işlenir. macOS sistem sesi izni ister. Mikrofon kullanılmaz, ses kaydedilmez veya gönderilmez. Korumalı yayınlar ses vermeyebilir. Kapatmak için Ekolayzır ekranında Durdur’a bas.",
                "Etkinleştir",
                "İptal",
            )
        } else {
            (
                "Enable the Mac output equalizer?",
                "This session also affects other apps on the default stereo output. macOS requires system audio permission. No microphone, recording or upload. Protected playback may be silent. Choose Stop in Equalizer to end the session.",
                "Enable",
                "Cancel",
            )
        };
        let answer = rfd::MessageDialog::new()
            .set_title(title)
            .set_description(body)
            .set_buttons(rfd::MessageButtons::OkCancelCustom(yes.into(), no.into()))
            .show();
        if answer == rfd::MessageDialogResult::Custom(yes.into()) {
            self.monitor = Some(output::Monitor::start(self.prefs.config()));
        }
    }

    pub(super) fn preview_eq(&mut self) {
        if self.eq_preview.take().is_some()
            || self.deck.player.is_some()
            || self.pending_local.is_some()
            || self.pending_play.is_some()
            || (self.awaiting.is_some() && self.deck.paused)
        {
            return;
        }
        if !self.deck.paused {
            self.toggle();
            return;
        }
        match rustify_audio::Player::play_owned(
            test_signal(),
            48000,
            1,
            (!self.prefs.output.is_empty()).then_some(&self.prefs.output),
            self.deck.eq.clone(),
            self.prefs.volume(),
            "Monify EQ",
        ) {
            Ok(player) => {
                self.eq_preview = Some(player);
                self.prefs.eq = true;
                self.prefs.sync(&self.deck.eq);
                self.modified();
            }
            Err(e) => self.notice = Some(e),
        }
    }

    // A local copy must be chosen explicitly or be an unambiguous match
    // in the user's imported library. Never read samples from a streaming player.
    fn matching_copy(&self) -> Option<Item> {
        let current = self.deck.current.as_ref()?;
        if !matches!(current.source, Source::Track(_)) {
            return None;
        }
        let mut candidates = self.local.iter().filter(|file| {
            file.file()
                && file.duration > 0
                && current.duration > 0
                && file.duration.abs_diff(current.duration) <= 3000
                && !current.title.is_empty()
                && !current.detail.is_empty()
                && file.detail != "Bu Mac"
                && spotify::fold(&file.title) == spotify::fold(&current.title)
                && spotify::fold(&file.detail) == spotify::fold(&current.detail)
        });
        let file = candidates.next()?;
        candidates.next().is_none().then(|| file.clone())
    }

    pub(super) fn continue_locally(&mut self, file: Item) {
        let Some(current) = self.deck.current.as_ref() else {
            return;
        };
        if !matches!(current.source, Source::Track(_))
            || !file.file()
            || self.pending_local.is_some()
            || self.pending_play.is_some()
        {
            return;
        }
        if file.duration == 0
            || current.duration == 0
            || file.duration.abs_diff(current.duration) > 3000
            || self.deck.position() >= file.duration
        {
            self.notice = Some("Dosyanın süresi çalan parçayla uyuşmuyor.".into());
            return;
        }
        let original = current.source.clone();
        if !self.deck.paused {
            self.awaiting = None;
            self.pending_copy = Some((original, file, Instant::now()));
            self.action(Action::Pause);
            return;
        }
        let at = self.deck.position();
        let previous = self.prefs.eq;
        self.prefs.eq = true;
        if let Err(e) = self.deck.start_copy(file.clone(), &self.prefs, at) {
            self.prefs.eq = previous;
            self.notice = Some(format!("Yerel kopya açılamadı. {e}"));
            return;
        }
        self.modified();
        // Keep the remaining queue. Only the current entry becomes a local file.
        if let Some(entry) = self
            .deck
            .queue
            .get_mut(self.deck.pos)
            .filter(|t| t.source == original)
        {
            *entry = file;
        } else {
            self.deck.queue = vec![file];
            self.deck.pos = 0;
        }
    }

    fn choose_copy(&mut self) {
        if let Some(file) = self.matching_copy() {
            self.continue_locally(file);
            return;
        }
        let Some(current) = &self.deck.current else {
            return;
        };
        let source = current.source.clone();
        if let Some(path) = rfd::FileDialog::new()
            .set_title(format!(
                "{} · Aynı parçanın yerel kopyasını seç",
                current.title
            ))
            .add_filter("Ses", &["wav", "mp3", "flac", "ogg", "m4a", "aac"])
            .pick_file()
        {
            let bus = self.bus.clone();
            thread::spawn(move || bus.send(Event::EqCopy(source, Item::local(path))));
        }
    }

    fn choose_eq_file(&mut self) {
        self.eq_preview = None;
        if let Some(path) = rfd::FileDialog::new()
            .add_filter("Ses", &["wav", "mp3", "flac", "ogg", "m4a", "aac"])
            .pick_file()
        {
            let bus = self.bus.clone();
            thread::spawn(move || bus.send(Event::EqFile(Item::local(path))));
        }
    }

    pub(super) fn fx(&mut self, u: &mut Canvas, b: Rect) -> f32 {
        let s = u.skin;
        let (x, y, w) = (b.left(), b.top(), b.width());
        let preview = self.eq_preview.is_some();
        let online = self.deck.online() && !preview;
        u.text(
            rect(x, y, w - 218., 45.),
            "Ekolayzır",
            if w < 485. { 20. } else { 28. },
            Bold,
            s.text,
        );
        let mut changed = false;
        if u.button(
            rect(x + w - 212., y + 4., 106., 36.),
            if self.prefs.pro { "12 bant" } else { "6 bant" },
            false,
        ) {
            self.prefs.pro = !self.prefs.pro;
            changed = true
        }
        let power = rect(x + w - 96., y + 4., 96., 36.);
        let monitoring = self.monitor.is_some();
        if monitoring {
            if u.button(power, "Durdur", true) {
                self.stop_monitor();
            }
        } else if self.deck.player.is_none() && !preview && self.remote.is_none() {
            if u.button(power, "Mac çıkışı", true) {
                self.confirm_monitor();
                u.c.request_repaint();
            }
        } else if online {
            u.middle(power, "Pasif", 14., s.muted);
        } else if u.button(
            power,
            if self.prefs.eq { "Açık" } else { "Kapalı" },
            self.prefs.eq,
        ) {
            self.prefs.eq = !self.prefs.eq;
            changed = true
        }
        let idle = self.deck.player.is_none() && !online;
        let track = online
            && self
                .deck
                .current
                .as_ref()
                .is_some_and(|t| matches!(t.source, Source::Track(_)));
        let route;
        let status = if let Some(monitor) = &self.monitor {
            route = format!(
                "{}  ·  {}",
                lang::tr("Mac çıkışı"),
                lang::tr(monitor.status())
            );
            &route
        } else if preview {
            "Test sesi · 6 sn"
        } else if self.pending_copy.is_some() {
            "Duraklatma bekleniyor…"
        } else if online && self.remote.is_some() {
            "Uzak cihaz · EQ uygulanamaz"
        } else if online {
            "EQ için Mac çıkışını aç"
        } else if idle {
            "Yerel dosya seç"
        } else {
            self.deck
                .current
                .as_ref()
                .map_or("Yerel dosya", |file| file.title.as_str())
        };
        let extra = (idle || track) && !monitoring;
        let narrow = w < 530. && extra;
        let actions_y = y + if narrow { 79. } else { 44. };
        u.raw_text(
            rect(
                x,
                y + 44.,
                w - if narrow {
                    0.
                } else if extra {
                    278.
                } else {
                    134.
                },
                32.,
            ),
            if extra || online || monitoring {
                lang::tr(status)
            } else {
                status
            },
            13.,
            Regular,
            s.muted,
        );
        let action = rect(x + w - 272., actions_y, 142., 32.);
        if let Some(monitor) = &mut self.monitor {
            if u.button(
                rect(x + w - 132., actions_y, 132., 32.),
                if monitor.bypassed {
                    "EQ uygula"
                } else {
                    "Orijinali dinle"
                },
                monitor.bypassed,
            ) {
                monitor.apply(self.prefs.config(), !monitor.bypassed);
                u.c.request_repaint();
            }
        } else {
            if track {
                if u.button(action, "Kopyayla sürdür", false) && self.pending_copy.is_none() {
                    self.choose_copy();
                }
            } else if idle
                && u.button(
                    action,
                    if preview { "Testi durdur" } else { "Test sesi" },
                    preview,
                )
            {
                self.preview_eq();
                u.c.request_repaint();
            }
            if u.button(rect(x + w - 122., actions_y, 122., 32.), "Dosya çal", false) {
                self.choose_eq_file();
            }
        }
        let eq = self.monitor.as_ref().map_or(&self.deck.eq, |m| &m.eq);
        let processing = self.monitor.as_ref().map_or(self.prefs.eq, |m| !m.bypassed);
        let box_r = rect(x, actions_y + 40., w, 231.);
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
                if processing {
                    self.prefs.config()
                } else {
                    EqConfig::default()
                },
                eq.sample_rate().max(32000),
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
            && (monitoring || preview || (self.deck.player.is_some() && !self.deck.paused))
            && !self.prefs.reduce
        {
            let edges: [f32; 41] = std::array::from_fn(|i| hz(i as f32 / 40.));
            self.spectrum.read(eq, &edges, &mut self.levels);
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
        let db = if processing { eq.preamp_db() } else { 0. };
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
            if let Some(monitor) = &mut self.monitor {
                monitor.apply(self.prefs.config(), false);
            }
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
