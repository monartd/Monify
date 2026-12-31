//! A presentation of the existing deck. No second queue, player, or clock.
use super::*;
use Weight::{Bold, Regular};
use rust_glass::input::Key;

impl Studio {
    pub(super) fn cinema_view(&mut self, u: &mut Canvas) {
        let Some(track) = self.deck.current.clone() else {
            self.cinema = false;
            u.c.request_repaint();
            return;
        };
        let s = u.skin;
        let screen = u.c.screen;
        let (w, h) = (screen.width(), screen.height());
        let gutter = (w * 0.053).clamp(22., 100.);
        let top = 42.;
        u.ramp(screen, Color::black(0.10), Color::black(0.55), vec2(0., 1.));
        u.icon(
            rect(gutter, top, 30., 36.),
            24.,
            Icon::TrackDetails,
            s.accent,
        );
        u.text(
            rect(gutter + 40., top, 190., 36.),
            "Sinema",
            19.,
            Bold,
            s.text,
        );
        if u.tool(
            "cinema-fullscreen",
            rect(w - gutter - 91., top, 40., 38.),
            Icon::Expand,
            false,
        ) {
            mac::window(2);
        }
        if u.tool(
            "cinema-close",
            rect(w - gutter - 40., top, 40., 38.),
            Icon::Close,
            false,
        ) || u.c.input.take_key(Key::Escape)
            || u.c.input.take_back()
        {
            self.cinema = false;
            u.c.request_repaint();
            return;
        }

        let width = (w - 2. * gutter).min(1360.);
        let left = (w - width) / 2.;
        let gap = (width * 0.075).min(108.);
        let side = (width * 0.435).min(h - 206.).max(80.);
        let cy = h * 0.5 + 1.;
        let art = rect(left, cy - side / 2., side, side);
        let radius = s.frame(art);
        u.shadow(
            art.translate(vec2(0., 14.)),
            radius,
            35.,
            Color::black(0.39),
        );
        self.art(u, &track, art);
        let x = art.right() + gap;
        let span = width - side - gap;
        let height = (h * 0.40).clamp(274., 385.);
        let y = cy - height / 2.;
        // Keep the album line clear of the seek bar in short, wide windows.
        let size = (span * 0.088).clamp(28., 54.).min((height - 217.) / 1.38);
        u.icon(
            rect(x, y, 18., 24.),
            16.,
            if self.is_suggestion(&track.source) {
                Icon::Sparkles
            } else if self.deck.paused {
                Icon::Pause
            } else {
                Icon::Music
            },
            s.accent,
        );
        u.text(
            rect(x + 26., y, span - 26., 24.),
            if self.deck.paused {
                "Duraklatıldı"
            } else {
                "Şimdi çalıyor"
            },
            14.,
            Bold,
            s.accent,
        );
        u.raw_text(
            rect(x, y + 35., span, size * 1.38),
            &track.title,
            size,
            Bold,
            s.text,
        );
        let author_y = y + 39. + size * 1.38;
        u.raw_text(
            rect(x, author_y, span, 34.),
            &track.detail,
            (size * 0.55).clamp(19., 26.),
            Regular,
            s.text,
        );
        if !track.album.is_empty() && track.album != track.title {
            u.raw_text(
                rect(x, author_y + 35., span, 23.),
                &track.album,
                15.,
                Regular,
                s.muted,
            );
        }
        let rail = rect(x, y + height - 115., span, 26.);
        self.seek_control(u, rail, track.duration, true);

        let center = x + span / 2.;
        let pitch = (span / 5.35).min(75.);
        let spot = |n: f32, sz: f32| {
            rect(
                center + n * pitch - sz / 2.,
                y + height - 19. - sz / 2.,
                sz,
                sz,
            )
        };
        if u.tool(
            "cinema-shuffle",
            spot(-2., 40.),
            self.shuffle_icon(),
            self.deck.shuffle,
        ) {
            self.shuffle()
        }
        if u.tool("cinema-prev", spot(-1., 42.), Icon::Backward, false) {
            self.skip(false)
        }
        if u.play_button("cinema-toggle", spot(0., pitch.min(62.)), !self.deck.paused) {
            self.toggle()
        }
        if u.tool("cinema-next", spot(1., 42.), Icon::Forward, false) {
            self.skip(true)
        }
        self.repeat_control(u, spot(2., 40.));

        let foot = h - 75.;
        let aux = |dx: f32| rect(left + dx, foot, 40., 40.);
        if u.tool("cinema-like", aux(0.), Icon::Heart, self.favorite(&track)) {
            self.heart(&track);
        }
        if u.tool("cinema-queue", aux(51.), Icon::MusicQueue, false) {
            self.cinema = false;
            self.go(Page::Queue)
        }
        if u.tool(
            "cinema-eq",
            aux(102.),
            Icon::Sliders,
            self.monitor.is_some(),
        ) {
            self.cinema = false;
            self.go(Page::Fx)
        }
        if track.file() && u.tool("cinema-lyrics", aux(153.), Icon::Lyrics, false) {
            self.cinema = false;
            self.go(Page::Lyrics)
        }
        let volume = rect(left + width - 156., foot + 7., 156., 26.);
        self.volume_control(u, volume, rect(volume.left() - 45., foot, 38., 40.));
    }

    pub(super) fn repeat_control(&mut self, u: &mut Canvas, area: Rect) {
        if u.tool(
            "repeat",
            area,
            if self.deck.repeat == 2 {
                Icon::RepeatOne
            } else {
                Icon::Repeat
            },
            self.deck.repeat != 0,
        ) {
            self.deck.repeat = (self.deck.repeat + 1) % 3;
            if self.deck.online() {
                self.action(Action::Repeat(self.deck.repeat))
            }
        }
    }

    pub(super) fn seek_control(&mut self, u: &mut Canvas, rail: Rect, len: u64, cinema: bool) {
        let s = u.skin;
        let position = self.deck.position().min(len);
        let y = rail.top() + if cinema { 24. } else { 0. };
        let start = rect(
            if cinema {
                rail.left()
            } else {
                rail.left() - 54.
            },
            y,
            if cinema { 85. } else { 44. },
            22.,
        );
        let end = rect(
            if cinema {
                rail.right() - 85.
            } else {
                rail.right() + 10.
            },
            y,
            start.width(),
            22.,
        );
        if cinema {
            u.text(start, &ui::time(position), 13., Regular, s.muted);
            u.right(end, &ui::time(len), 13., s.muted);
        } else {
            u.right(start, &ui::time(position), 12., s.muted);
            u.text(end, &ui::time(len), 12., Regular, s.muted);
        }
        if let Some(v) = u.slider("seek", rail, position as f32 / len.max(1) as f32)
            && len > 0
        {
            let ms = (v * len as f32) as u64;
            if self.deck.online() {
                self.action(Action::Seek(ms))
            } else if let Some(p) = &self.deck.player
                && p.seek_ms(ms).is_err()
            {
                self.notice = Some("Konum değiştirilemedi.".into())
            } else {
                self.deck.apply(&self.prefs)
            }
        }
    }
    pub(super) fn volume_control(&mut self, u: &mut Canvas, vr: Rect, icon: Rect) {
        let v = u.slider("volume", vr, self.prefs.level);
        let muted = self.prefs.level == 0.;
        let mute = u.tool(
            "mute",
            icon,
            if muted { Icon::VolumeX } else { Icon::Volume },
            false,
        );
        if let Some(n) = v.or_else(|| mute.then_some(if muted { 0.55 } else { 0. })) {
            self.prefs.level = n;
            self.modified();
            if let Some(p) = &self.deck.player {
                p.set_volume(self.prefs.volume())
            }
            if self.logged && self.ready && self.deck.player.is_none() && self.eq_preview.is_none()
            {
                self.action(Action::Volume((100. * n).round() as u8))
            }
        }
    }
}
