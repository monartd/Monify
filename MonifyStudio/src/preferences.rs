use super::*;
use Weight::{Bold, Regular};
use style::COLORS;

pub(super) fn row(u: &mut Canvas, b: Rect, y: f32, label: &str) -> Rect {
    let a = rect(b.left(), y, b.width(), 46.);
    u.fill(a, u.skin.frame(a), u.skin.card.alpha(0.32));
    u.text(
        rect(a.left() + 15., y, a.width() - 278., 46.),
        label,
        14.,
        Regular,
        u.skin.text,
    );
    a
}
fn link(u: &mut Canvas, b: Rect, y: f32, title: &str, action: &str) -> bool {
    let a = row(u, b, y, title);
    let q = u.hit(("link", title), a, false);
    if q.hovered {
        u.fill(a, u.skin.frame(a), u.skin.accent.alpha(0.11))
    }
    u.right(
        rect(a.right() - 266., y, 225., 46.),
        action,
        13.,
        u.skin.muted,
    );
    u.icon(
        rect(a.right() - 37., y, 30., 46.),
        16.,
        Icon::ChevronRight,
        u.skin.muted,
    );
    q.clicked
}
fn toggle(u: &mut Canvas, b: Rect, y: f32, title: &str, on: bool) -> bool {
    let a = row(u, b, y, title);
    let q = u.hit(("toggle", title), a, false);
    let button = rect(a.right() - 58., y + 11., 43., 24.);
    let position = u.motion(("switch", title), button, f32::from(on), Tuning::SNAP);
    u.fill(
        button,
        u.skin.button(button),
        Color::white(0.19).lerp(u.skin.accent, position),
    );
    u.fill(
        rect(button.left() + 2. + 19. * position, y + 13., 20., 20.),
        u.skin.button(button) * 0.83,
        Color::WHITE,
    );
    q.clicked
}
pub(super) fn section(u: &mut Canvas, b: Rect, y: f32, title: &str) -> f32 {
    u.text(
        rect(b.left(), y, b.width(), 32.),
        title,
        20.,
        Bold,
        u.skin.text,
    );
    y + 42.
}
fn title(u: &mut Canvas, b: Rect, label: &str) -> f32 {
    u.text(
        rect(b.left(), b.top(), b.width(), 39.),
        label,
        28.,
        Bold,
        u.skin.text,
    );
    b.top() + 54.
}
impl Studio {
    pub(super) fn settings(&mut self, u: &mut Canvas, b: Rect) -> f32 {
        let mut y = title(u, b, "Ayarlar");
        if link(u, b, y, "Dil / Language", lang::NAMES[self.prefs.lang]) {
            self.go(Page::Languages)
        }
        y += 56.;
        let name = self
            .profile
            .as_ref()
            .map(|p| p.title.as_str())
            .unwrap_or("Spotify hesabı");
        if link(
            u,
            b,
            y,
            name,
            if self.logged {
                "Çıkış yap"
            } else {
                "Giriş yap"
            },
        ) {
            if self.logged {
                self.action(Action::Logout)
            } else {
                self.sign_in(false)
            }
        }
        y += 56.;
        if self.logged {
            let status = self.remote.as_ref().map(|d| d.name.as_str()).unwrap_or(
                if self.ready && self.browser.is_some() {
                    "Monify · Tarayıcı"
                } else if self.ready {
                    "Bu Mac · Monify"
                } else if self.starting.is_some() {
                    "Bağlanıyor…"
                } else {
                    "Cihaz seç"
                },
            );
            if link(u, b, y, "Oynatma cihazı", status) {
                self.go(Page::Devices)
            }
            y += 56.
        }
        y = section(u, b, y + 14., "Görünüm");
        if u.button(
            rect(b.right() - 157., y - 43., 157., 33.),
            "Varsayılana dön",
            false,
        ) {
            self.reset_appearance();
        }
        let current = FPS_LIMITS
            .iter()
            .position(|&v| v == self.prefs.fps)
            .unwrap_or(FPS_LIMITS.len() - 1);
        if let Some(index) = segments(
            u,
            b,
            y,
            "FPS sınırı",
            &["30", "60", "120", "165", "180", "200"],
            current,
        ) {
            self.prefs.fps = FPS_LIMITS[index];
            self.modified();
            u.c.request_repaint();
        }
        y += 56.;
        if link(u, b, y, "Temalar", COLORS[self.prefs.palette].0) {
            self.go(Page::Themes)
        }
        y += 56.;
        if toggle(u, b, y, "Dar kitaplık", self.prefs.compact) {
            self.prefs.compact = !self.prefs.compact;
            self.modified()
        }
        y += 56.;
        y = self.more_settings(u, b, y);
        if !self.prefs.flat {
            y = section(u, b, y + 14., "Cam görünümü");
            let a = row(u, b, y, "Cam görünümü");
            for (i, (label, preset)) in [
                ("Şeffaf", [100, 20, 75, 65, 61]),
                ("Varsayılan", [78, 50, 50, 50, 61]),
                ("Koyu", [15, 80, 35, 40, 61]),
            ]
            .into_iter()
            .enumerate()
            {
                if u.pill(
                    rect(a.right() - 281. + i as f32 * 90., a.top() + 8., 86., 30.),
                    label,
                    self.prefs.glass[..4] == preset[..4],
                    false,
                ) {
                    self.prefs.glass[..4].copy_from_slice(&preset[..4]);
                    self.modified()
                }
            }
            y += 56.;
            for (k, name) in [
                "Saydamlık",
                "Bulanıklık",
                "Işık kırılması",
                "Kenar parlaklığı",
            ]
            .into_iter()
            .enumerate()
            {
                let a = row(u, b, y, name);
                let v = self.prefs.glass[k];
                let track = rect(a.right() - 264., y + 11., 191., 24.);
                if let Some(n) = u.slider_mode(name, track, f32::from(v) / 100., true) {
                    self.prefs.glass[k] = (n * 100.).round() as u8;
                    self.modified()
                }
                u.right(
                    rect(a.right() - 60., y, 45., 46.),
                    &format!("%{v}"),
                    12.,
                    u.skin.muted,
                );
                y += 56.
            }
        }
        if link(u, b, y, "Dosyalar", "Dosya ekle") {
            self.choose()
        }
        y += 66.;
        u.text(
            rect(b.left(), y, b.width(), 33.),
            concat!("Monify  ·  ", env!("CARGO_PKG_VERSION"), "  ·  Monart Dev"),
            13.,
            Regular,
            u.skin.muted,
        );
        y + 42.
    }
    pub(super) fn devices(&mut self, u: &mut Canvas, b: Rect) -> f32 {
        let s = u.skin;
        let mut y = title(u, b, "Oynatma cihazı");
        if !self.logged {
            u.text(
                rect(b.left(), y, b.width(), 36.),
                "Yerel dosyalar bu Mac’te çalar.",
                14.,
                Regular,
                s.muted,
            );
            if u.button(
                rect(b.left(), y + 54., 180., 38.),
                "Spotify ile giriş yap",
                true,
            ) {
                self.sign_in(false)
            }
            return y + 99.;
        }
        if u.button(
            rect(b.right() - 115., b.top() + 3., 115., 33.),
            "Yenile",
            false,
        ) {
            self.action(Action::Devices)
        }
        let embedded = self.remote.is_none() && self.browser.is_none();
        let status = |selected: bool, off: &'static str| {
            if !selected {
                (off, true)
            } else if self.starting.is_some() {
                ("Bağlanıyor…", false)
            } else if self.player_error.is_some() || !self.ready {
                ("Yeniden dene", true)
            } else {
                ("Seçili", false)
            }
        };
        let (local, can_start) = status(embedded, "Bu Mac’te çal");
        let (tab, can_open) = status(self.browser.is_some(), "Tarayıcıda aç");
        if !cfg!(windows) && link(u, b, y, "Bu Mac · Monify", local) && can_start {
            self.start_player()
        }
        if !cfg!(windows) {
            y += 55.;
        }
        if link(u, b, y, "Monify · Tarayıcı oynatıcısı", tab) && can_open {
            self.start_browser()
        }
        y += 51.;
        u.text(
            rect(b.left() + 12., y, b.width() - 24., 31.),
            "Ses başlamazsa tarayıcıda aç. Dinlerken Monify sekmesini açık tut.",
            13.,
            Regular,
            s.muted,
        );
        y += 36.;
        if let Some(e) = &self.player_error {
            u.text(
                rect(b.left() + 12., y, b.width() - 24., 37.),
                e,
                13.,
                Regular,
                Color::hex(0xffacba),
            );
            y += 38.
        }
        if self.logged {
            if link(u, b, y, "Spotify izinleri", "İzinleri yenile") {
                self.reauthorize = true;
                self.action(Action::Close)
            }
            y += 55.;
        }
        y = section(u, b, y + 17., "Spotify Connect");
        if let Some(err) = &self.device_list_error {
            u.text(
                rect(b.left() + 12., y, b.width() - 24., 34.),
                err,
                13.,
                Regular,
                s.muted,
            );
            y += 38.;
        }
        let others = self.devices.clone();
        let mut any = false;
        for d in others {
            if Some(&d.id) == self.device_id.as_ref() {
                continue;
            }
            any = true;
            let chosen = self.remote.as_ref().is_some_and(|v| v.id == d.id);
            if link(
                u,
                b,
                y,
                &d.name,
                if chosen {
                    "Seçili"
                } else if d.active {
                    "Etkin"
                } else {
                    "Seç"
                },
            ) && !chosen
            {
                self.choose_remote(d)
            }
            y += 56.;
        }
        if !any && self.device_list_error.is_none() {
            u.text(
                rect(b.left(), y, b.width(), 34.),
                "Başka bir kullanılabilir cihaz bulunamadı.",
                14.,
                Regular,
                s.muted,
            );
            y += 46.
        }
        if self.pending_play.is_some()
            && u.button(
                rect(b.left(), y + 8., 201., 35.),
                "Bekleyen çalmayı iptal et",
                false,
            )
        {
            self.pending_play = None
        }
        y + 54.
    }
    fn miniature(&mut self, u: &mut Canvas, a: Rect, flat: bool) {
        if !a.intersects(&u.clip) {
            return;
        }
        let k = if flat { 2. } else { 6. };
        let x = a.left();
        let y = a.top();
        let w = a.width();
        let h = a.height();
        let area =
            |x1: f32, y1: f32, w1: f32, h1: f32| rect(x + w * x1, y + h * y1, w * w1, h * h1);
        let c = if flat {
            Color::hex(0x20da69)
        } else {
            Color::hex(0xd1bcff)
        };
        let top = if flat { 0x080808 } else { 0x563946 };
        u.gradient(a, 10., Color::hex(top), Color::hex(0x0c1020));
        u.fill(area(0.015, 0.04, 0.272, 0.79), k, Color::white(0.075));
        u.fill(area(0.015, 0.85, 0.97, 0.125), k, Color::black(0.43));
        u.fill(area(0.41, 0.052, 0.385, 0.06), k, Color::white(0.14));
        u.fill(area(0.309, 0.052, 0.08, 0.06), k, Color::white(0.14));
        u.text(
            area(0.039, 0.077, 0.225, 0.068),
            "Kitaplığın",
            w * 0.024,
            Bold,
            Color::WHITE,
        );
        if flat {
            u.gradient(
                area(0.3, 0.144, 0.685, 0.68),
                k,
                Color::hex(0x1c6470),
                Color::hex(0x0e1012),
            )
        }
        let tracks = self
            .feed_items(&Feed::Top)
            .iter()
            .take(4)
            .cloned()
            .collect::<Vec<_>>();
        let lists = self
            .feed_items(&Feed::Lists)
            .iter()
            .take(7)
            .cloned()
            .collect::<Vec<_>>();
        let mut cover = |u: &mut Canvas, r: Rect, i: usize, items: &[Item]| {
            if let Some(t) = items.get(i)
                && let Some(pic) = self.cover(t)
            {
                u.image(r, 2., pic)
            } else {
                u.gradient(
                    r,
                    2.,
                    Color::hex([0x86559c, 0xb93856, 0x3275ac, 0xc1cadd, 0xfcb422][i % 5]),
                    Color::hex(0x201944),
                )
            }
        };
        cover(u, area(0.317, 0.16, 0.14, 0.224), 0, &lists);
        u.text(
            area(0.48, 0.18, 0.45, 0.09),
            "Monify",
            w * 0.038,
            Bold,
            Color::WHITE,
        );
        for i in 0..7 {
            let iy = 0.182 + 0.088 * i as f32;
            cover(u, area(0.033, iy, 0.043, 0.069), i, &lists);
            u.fill(
                area(0.09, iy + 0.011, 0.148 - (i % 3) as f32 * 0.025, 0.013),
                1.,
                Color::white(0.72),
            );
            u.fill(area(0.09, iy + 0.041, 0.078, 0.009), 1., Color::white(0.34));
        }
        for i in 0..4 {
            let iy = 0.487 + 0.084 * i as f32;
            cover(u, area(0.33, iy, 0.041, 0.065), i, &tracks);
            u.fill(
                area(0.386, iy + 0.012, 0.18 - (i % 3) as f32 * 0.029, 0.012),
                1.,
                Color::white(0.76),
            );
            u.fill(area(0.386, iy + 0.039, 0.08, 0.009), 1., Color::white(0.35));
            u.fill(area(0.685, iy + 0.019, 0.09, 0.01), 1., Color::white(0.38));
            u.icon(area(0.88, iy, 0.04, 0.065), w * 0.019, Icon::Heart, c);
        }
        for center in [
            area(0.48, 0.301, 0.05, 0.08),
            area(0.48, 0.856, 0.043, 0.069),
        ] {
            u.fill(center, w * 0.03, c);
            u.icon(center, w * 0.025, Icon::Play, Color::BLACK)
        }
        u.fill(area(0.31, 0.942, 0.39, 0.008), 1., Color::white(0.32));
        u.fill(area(0.31, 0.942, 0.13, 0.008), 1., Color::white(0.93));
    }
    pub(super) fn themes(&mut self, u: &mut Canvas, b: Rect) -> f32 {
        let s = u.skin;
        let mut y = title(u, b, "Temalar");
        if u.button(
            rect(b.right() - 157., b.top() + 3., 157., 33.),
            "Varsayılana dön",
            false,
        ) {
            self.reset_theme();
        }
        let w = ((b.width() - 20.) / 2.).min(357.);
        let h = w * 0.625;
        for (i, theme) in ["Spotify", "Liquid Glass"].into_iter().enumerate() {
            let a = rect(b.left() + 3. + (w + 18.) * i as f32, y, w, h);
            let q = u.hit(("theme", i), rect(a.left(), a.top(), w, h + 54.), false);
            self.miniature(u, a, i == 0);
            let on = self.prefs.flat == (i == 0);
            if on || q.hovered {
                u.stroke(a.expand(1.5), 12., s.accent);
                if on {
                    u.stroke(a.expand(2.5), 13., s.accent);
                    u.icon(
                        rect(a.right() - 30., y + 4., 26., 26.),
                        24.,
                        Icon::CheckCircle,
                        s.accent,
                    )
                }
            }
            u.text(
                rect(a.left(), a.bottom() + 8., w, 22.),
                theme,
                14.,
                Bold,
                s.text,
            );
            u.text(
                rect(a.left(), a.bottom() + 29., w, 20.),
                if theme == "Spotify" {
                    "Koyu zemin ve canlı yeşil"
                } else {
                    "Işığı yansıtan cam paneller"
                },
                12.,
                Regular,
                s.muted,
            );
            if q.clicked {
                self.prefs.flat = i == 0;
                self.modified()
            }
        }
        y = self.background_picker(u, b, y + h + 76.);
        y = section(u, b, y + 16., "Renk paletleri");
        let cols = ((b.width() + 12.) / 182.).floor().max(3.) as usize;
        let step = (b.width() + 12.) / cols as f32;
        for (i, (name, _)) in COLORS.iter().enumerate() {
            let skin = Skin::new(self.prefs.flat, i);
            let a = rect(
                b.left() + 2.5 + step * (i % cols) as f32,
                y + 102. * (i / cols) as f32,
                step - 15.,
                90.,
            );
            let q = u.hit(("palette", i), a, false);
            u.gradient(a, s.frame(a), skin.top, skin.bottom);
            u.stroke(a, s.frame(a), Color::white(0.10));
            if self.prefs.palette == i || q.hovered {
                u.stroke(a.expand(2.), s.frame(a.expand(2.)), s.accent);
                if self.prefs.palette == i {
                    u.stroke(a.expand(1.), s.frame(a.expand(1.)), s.accent);
                    u.icon(
                        rect(a.right() - 30., a.top() + 5., 23., 23.),
                        20.,
                        Icon::CheckCircle,
                        s.accent,
                    )
                }
            }
            u.text(
                rect(a.left() + 11., a.top() + 7., a.width() - 42., 21.),
                if i == 0 { "Varsayılan" } else { name },
                14.,
                Bold,
                skin.text,
            );
            u.text(
                rect(a.left() + 11., a.top() + 28., a.width() - 15., 18.),
                [
                    "Gece moru",
                    "Pastel lavanta",
                    "Okyanus mavisi",
                    "Mor neon",
                    "Köz turuncusu",
                    "Yosun yeşili",
                    "Sıcak kehribar",
                    "Buz mavisi",
                    "Pudra pembesi",
                    "Kiraz çiçeği",
                    "Gece mavisi",
                    "Saf siyah",
                    "Boğaz turkuazı",
                    "Kadife kırmızı",
                    "Safran sarısı",
                    "Orkide moru",
                    "Fıstık yeşili",
                    "Kobalt mavisi",
                    "Bakır ve kömür",
                    "Buzul grisi",
                ][i],
                12.,
                Regular,
                skin.muted,
            );
            for (j, col) in [skin.accent, skin.play, skin.text, skin.muted, skin.card]
                .into_iter()
                .enumerate()
            {
                let dot = rect(a.left() + 11. + j as f32 * 19., a.bottom() - 27., 15., 15.);
                u.fill(dot, 8., col);
                u.stroke(dot, 8., Color::white(0.2));
            }
            if q.clicked {
                self.prefs.palette = i;
                self.modified()
            }
        }
        y + COLORS.len().div_ceil(cols) as f32 * 102.
    }
}

fn segments(
    u: &mut Canvas,
    b: Rect,
    y: f32,
    label: &str,
    options: &[&str],
    current: usize,
) -> Option<usize> {
    let r = row(u, b, y, label);
    if !r.intersects(&u.clip) {
        return None;
    }
    let width = if options.len() == 6 && r.width() > 540. {
        312.
    } else {
        248.
    };
    let w = width / options.len() as f32;
    let track = rect(r.right() - width - 11., y + 7., width, 32.);
    u.fill(track, u.skin.button(track), u.skin.player.alpha(0.6));
    let position = u.motion(("selector", label), track, current as f32, Tuning::SNAP);
    let pill = rect(track.left() + w * position, track.top(), w, 32.);
    u.fill(pill, u.skin.button(pill), u.skin.accent.alpha(0.26));
    u.stroke(pill, u.skin.button(pill), Color::white(0.22));
    let mut value = None;
    for (i, t) in options.iter().enumerate() {
        let a = rect(track.left() + w * i as f32, track.top(), w, 32.);
        let q = u.hit(("segment", label, i), a, false);
        if i != current && q.hovered {
            u.fill(a, u.skin.button(a), Color::white(0.07))
        }
        u.middle(
            a,
            t,
            12.,
            if current == i {
                u.skin.text
            } else {
                u.skin.muted
            },
        );
        if q.clicked {
            value = Some(i)
        }
    }
    value
}
impl Studio {
    pub(super) fn more_settings(&mut self, u: &mut Canvas, b: Rect, mut y: f32) -> f32 {
        macro_rules! check {
            ($label:expr,$key:ident) => {{
                if toggle(u, b, y, $label, self.prefs.$key) {
                    self.prefs.$key = !self.prefs.$key;
                    self.prefs.network();
                    self.modified()
                }
                y += 56.;
            }};
        }
        macro_rules! choice {
            ($label:expr,$key:ident,$options:expr) => {{
                if let Some(n) = segments(u, b, y, $label, $options, self.prefs.$key) {
                    self.prefs.$key = n;
                    self.modified()
                }
                y += 56.;
            }};
        }
        y = self.rounding_controls(u, b, y);
        choice!("Yerleşim", density, &["Sıkı", "Normal", "Rahat"]);
        choice!("Widget boyutu", size, &["Küçük", "Normal", "Büyük"]);
        self.font_picker(u, b, y);
        y += 56.;
        choice!(
            "Yazı kalınlığı",
            font_weight,
            &["İnce", "Normal", "Orta", "Kalın"]
        );
        check!("Hafif cam paneller", lightweight_panels);
        check!("Hareketi azalt", reduce);
        check!("Kapat düğmesi pencereyi küçültsün", minimize);
        y = section(u, b, y + 14., "Çalma");
        if let Some(n) = segments(
            u,
            b,
            y,
            "Tekrarla",
            &["Kapalı", "Tümü", "Tek"],
            self.deck.repeat,
        ) {
            self.deck.repeat = n;
            if self.deck.online() {
                self.action(Action::Repeat(n))
            }
        }
        y += 56.;
        if let Some(mode) = segments(
            u,
            b,
            y,
            "Karıştırma",
            &["Kapalı", "Normal", "Akıllı"],
            self.shuffle_mode(),
        ) {
            self.set_shuffle(mode)
        }
        y += 56.;
        if self.shuffle_mode() != 0 {
            if self.prefs.smart {
                u.icon(
                    rect(b.left(), y + 4., 22., 24.),
                    16.,
                    Icon::Sparkles,
                    u.skin.accent,
                );
                u.text(
                    rect(b.left() + 28., y + 4., b.width() - 192., 24.),
                    "Benzer şarkılar sırada yıldızla gösterilir.",
                    12.,
                    Regular,
                    u.skin.muted,
                );
            }
            if u.button(
                rect(b.right() - 151., y, 151., 32.),
                "Varsayılana dön",
                false,
            ) {
                self.set_shuffle(0);
            }
            y += 42.;
        }
        check!("Yerel parçalarda otomatik geçiş", auto_next);
        let prior = self.prefs.transition;
        choice!(
            "Parça geçişi",
            transition,
            &["Kapalı", "1 sn", "3 sn", "6 sn"]
        );
        if prior != self.prefs.transition {
            let ms = self.prefs.transition_ms();
            if let Some(tab) = &self.browser {
                tab.transition(ms)
            } else {
                #[cfg(target_os = "macos")]
                mac::transition(ms)
            }
        }
        check!("Medya tuşları", media);
        if link(u, b, y, "Spotify Connect", "Cihaz seç") {
            self.go(Page::Devices)
        }
        y += 56.;
        if link(
            u,
            b,
            y,
            "Ekolayzır ve efektler",
            if self.prefs.pro { "12 bant" } else { "6 bant" },
        ) {
            self.go(Page::Fx)
        }
        y += 56.;
        y = section(u, b, y + 14., "Yerel ses");
        let prev = self.prefs.normalize;
        check!("Ses düzeyini dengele · RMS", normalize);
        if prev != self.prefs.normalize {
            self.deck.apply(&self.prefs)
        }
        let old = self.prefs.loud;
        choice!("Ses düzeyi", loud, &["Düşük", "Normal", "Yüksek"]);
        if old != self.prefs.loud {
            self.deck.apply(&self.prefs)
        }
        let name = self
            .outputs
            .iter()
            .find(|t| t.0 == self.prefs.output)
            .map(|t| t.1.as_str())
            .unwrap_or(if self.prefs.output.is_empty() {
                "Sistem varsayılanı"
            } else {
                "Cihaz seç"
            });
        if link(u, b, y, "Ses çıkışı · sonraki parça", name) {
            self.outputs = rustify_audio::Player::outputs();
            self.outputs
                .insert(0, (String::new(), "Sistem varsayılanı".into()));
            let idx = self
                .outputs
                .iter()
                .position(|v| v.0 == self.prefs.output)
                .map_or(0, |i| (i + 1) % self.outputs.len());
            self.prefs.output = self.outputs[idx].0.clone();
            self.modified()
        }
        y += 56.;
        if let Some(n) = segments(
            u,
            b,
            y,
            "Örnekleme · sonraki parça",
            &["Doğrusal", "Kübik"],
            self.prefs.quality as usize,
        ) {
            self.prefs.quality = n == 1;
            self.modified()
        }
        y += 56.;
        for i in 0..2 {
            let label = ["Ton · yarım ses", "Tempo"][i];
            let r = row(u, b, y, label);
            let (min, max, v) = if i == 0 {
                (-7, 7, self.prefs.pitch)
            } else {
                (80, 125, self.prefs.tempo)
            };
            if let Some(t) = u.slider(
                label,
                rect(r.right() - 262., y + 11., 184., 24.),
                (v - min) as f32 / (max - min) as f32,
            ) {
                let n = min + (t * (max - min) as f32).round() as i32;
                if i == 0 {
                    self.prefs.pitch = n
                } else {
                    self.prefs.tempo = n
                }
                self.deck.apply(&self.prefs);
                self.modified()
            }
            u.right(
                rect(r.right() - 72., y, 52., 46.),
                &if i == 0 {
                    format!("{v:+}")
                } else {
                    format!("%{v}")
                },
                14.,
                u.skin.text,
            );
            y += 56.;
        }
        if link(u, b, y, "Ton ve tempo", "Sıfırla") {
            self.prefs.pitch = 0;
            self.prefs.tempo = 100;
            self.deck.apply(&self.prefs);
            self.modified()
        }
        y += 56.;
        y = section(u, b, y + 14., "Şarkı sözleri");
        if link(u, b, y, "Yerel .lrc veya .txt", "Şarkı sözleri") {
            self.go(Page::Lyrics)
        }
        y += 56.;
        choice!("Metin boyutu", lyric_size, &["Küçük", "Normal", "Büyük"]);
        #[cfg(target_os = "macos")]
        check!("Japonca satırın üstünde okunuş", kana);
        #[cfg(target_os = "macos")]
        check!("Japonca, Korece ve Çince Latin harfleriyle", latin);
        choice!("Vurgulama", highlight, &["Kelime", "Satır", "Dolgu"]);
        y = section(u, b, y + 14., "Veri ve depolama");
        row(u, b, y, "Spotify akış kalitesi");
        u.right(
            rect(b.right() - 262., y, 245., 46.),
            "Spotify tarafından yönetilir",
            13.,
            u.skin.muted,
        );
        y += 56.;
        check!("Düşük veri · kapaklar ve listeler", low);
        choice!(
            "Kapak önbelleği · MB",
            cache,
            &["128", "256", "512", "1G", "2G"]
        );
        if link(
            u,
            b,
            y,
            "Önbelleği temizle",
            &format!("{:.1} MB", self.cache_bytes as f32 / 1048576.),
        ) {
            for id in self.covers.drain().filter_map(|(_, id)| id) {
                u.c.remove_image(id)
            }
            self.sizes.clear();
            self.cache_bytes = 0;
            self.colors.clear();
            self.patches.clear();
            u.c.request_repaint()
        }
        y += 56.;
        if let Some(n) = segments(
            u,
            b,
            y,
            "API proxy · yeniden başlatınca",
            &["Otomatik", "Kapalı"],
            self.prefs.direct as usize,
        ) {
            self.prefs.direct = n == 1;
            self.prefs.network();
            self.modified()
        }
        y += 56.;
        y = section(u, b, y + 14., "Klavye");
        u.text(
            rect(b.left(), y, b.width(), 26.),
            "Bir satıra bas ve yeni tuşları gir. Backspace siler, Esc iptal eder.",
            13.,
            Regular,
            u.skin.muted,
        );
        y += 34.;
        for (i, label) in keys::LABELS.iter().enumerate() {
            let key = if self.capture == Some(i) {
                "…"
            } else {
                &self.prefs.keys[i]
            };
            if link(u, b, y, label, key) {
                self.capture = Some(i)
            }
            y += 52.;
        }
        if link(u, b, y, "Kısayollar", "Sıfırla") {
            self.capture = None;
            self.prefs.keys = keys::defaults();
            self.modified()
        }
        y + 62.
    }
}
