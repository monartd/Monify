use super::*;
use crate::ui::badge;
use Weight::{Bold, Regular, Semibold};
const CATEGORIES: [(Kind, &str); 8] = [
    (Kind::All, "Tümü"),
    (Kind::Song, "Şarkılar"),
    (Kind::Album, "Albümler"),
    (Kind::List, "Çalma listeleri"),
    (Kind::People, "Profiller"),
    (Kind::Artist, "Sanatçılar"),
    (Kind::Show, "Podcast’ler"),
    (Kind::Book, "Sesli kitaplar"),
];
fn label(kind: Kind) -> &'static str {
    CATEGORIES.iter().find(|(k, _)| *k == kind).unwrap().1
}
fn category(t: &Item) -> Kind {
    match t.source {
        Source::User(_) => Kind::People,
        Source::Artist(_) => Kind::Artist,
        Source::Album(_) => Kind::Album,
        Source::Playlist(_) => Kind::List,
        Source::Show(_) => Kind::Show,
        Source::Book(_) => Kind::Book,
        _ => Kind::Song,
    }
}
fn heading(u: &mut Canvas, b: Rect, y: f32, name: &str) -> f32 {
    u.text(
        rect(b.left(), y, b.width(), 30.),
        name,
        20.,
        Bold,
        u.skin.text,
    );
    y + 37.
}
impl Studio {
    pub(super) fn items(&self, f: &Feed) -> Vec<Item> {
        self.feeds
            .get(f)
            .map(|p| p.items.clone())
            .unwrap_or_default()
    }
    pub(super) fn filters(&mut self, u: &mut Canvas, b: Rect) -> f32 {
        let Page::Spotify(Feed::Search(q, active)) = self.page.clone() else {
            return 0.;
        };
        let mut x = b.left();
        let mut y = b.top();
        let words = CATEGORIES.iter().map(|(_, t)| u.words(t, 13.)).sum::<f32>();
        let pad =
            ((b.width() - words - 7. * if b.width() < 730. { 4. } else { 8. }) / 8.).clamp(5., 25.);
        for (k, title) in CATEGORIES {
            let width = u.words(title, 13.) + pad;
            if x + width > b.right() + 0.5 {
                x = b.left();
                y += 37.;
            }
            if u.pill(rect(x, y, width, 31.), title, k == active, true) && k != active {
                self.go(Page::Spotify(Feed::Search(q.clone(), k)))
            }
            x += width + if b.width() < 730. { 4. } else { 8. };
        }
        y - b.top() + 44.
    }
    pub(super) fn home(&mut self, u: &mut Canvas, b: Rect) -> f32 {
        let s = u.skin;
        let mut x = b.left();
        let mut y = b.top();
        if !self.logged {
            return self.guest_page(u, b);
        }
        for (i, title) in ["Tümü", "Müzik", "Podcast’ler", "Sesli kitaplar"]
            .into_iter()
            .enumerate()
        {
            let width = u.words(title, 13.) + 27.;
            if u.pill(rect(x, y, width, 31.), title, i == self.home_tab, false) {
                self.home_tab = i;
                self.scroll = 0.;
                if i >= 2 {
                    let f = if i == 2 { Feed::Shows } else { Feed::Books };
                    if !self.feeds.contains_key(&f) {
                        self.feed(f, false)
                    }
                }
            }
            x += width + 8.;
        }
        y += 46.;
        if self.home_tab >= 2 {
            let (f, k, title) = if self.home_tab == 2 {
                (Feed::Shows, Kind::Show, "Podcast’lerin")
            } else {
                (Feed::Books, Kind::Book, "Sesli kitapların")
            };
            let items = self.items(&f);
            y = heading(u, b, y, title);
            y = self.grid(u, b, y, &items, false);
            if items.is_empty() && self.feeds.get(&f).is_some_and(|a| !a.busy) {
                u.text(
                    rect(b.left(), y, b.width(), 32.),
                    "Kitaplığında erişilebilir bir kayıt yok.",
                    14.,
                    Regular,
                    s.muted,
                );
                if u.button(rect(b.left(), y + 42., 166., 34.), "Kataloğu keşfet", false) {
                    self.go(Page::Spotify(Feed::Search(
                        if k == Kind::Show {
                            "podcast"
                        } else {
                            "audiobook"
                        }
                        .into(),
                        k,
                    )))
                }
                y += 90.;
            }
            return self.tail(u, b, y, &f);
        }
        let lists = self.items(&Feed::Lists);
        let recent = self.items(&Feed::Recent);
        let top = self.items(&Feed::Top);
        let new = self.items(&Feed::New);
        if self.home_tab == 0 {
            let mut quick = Vec::new();
            let mut seen = HashSet::new();
            for item in lists
                .iter()
                .take(4)
                .chain(recent.iter().take(1))
                .chain(lists.iter().skip(4))
                .chain(recent.iter())
                .chain(top.iter())
            {
                if seen.insert(item.source.clone()) {
                    quick.push(Some(item.clone()))
                }
                if quick.len() == 9 {
                    break;
                }
            }
            quick.insert(quick.len().min(2), None);
            let cols = if b.width() < 735. { 2 } else { 3 };
            let stride = (b.width() + 12.) / cols as f32;
            for (i, t) in quick.iter().enumerate() {
                let r = rect(
                    b.left() + (i % cols) as f32 * stride,
                    y + (i / cols) as f32 * 63.5,
                    stride - 12.,
                    56.,
                );
                if !u.clip.intersects(&r) {
                    continue;
                }
                let q = u.hit(("quick", i), r, false);
                u.fill(r, 10., Color::white(if q.hovered { 0.17 } else { 0.085 }));
                let a = rect(r.left() + 4., r.top() + 4., 48., 48.);
                let (name, subtitle) = if let Some(t) = t {
                    self.art(u, t, a);
                    (t.title.as_str(), t.detail.as_str())
                } else {
                    u.note(a, true);
                    ("Beğenilenler", "Koleksiyon")
                };
                u.text(
                    rect(a.right() + 11., r.top() + 7., r.width() - 73., 21.),
                    name,
                    13.3,
                    Bold,
                    s.text,
                );
                u.text(
                    rect(a.right() + 11., r.top() + 28., r.width() - 73., 20.),
                    subtitle,
                    12.,
                    Regular,
                    s.muted,
                );
                if q.clicked {
                    if let Some(t) = t {
                        self.select(t.clone(), std::slice::from_ref(t))
                    } else {
                        self.go(Page::Spotify(Feed::Likes))
                    }
                }
            }
            y += quick.len().div_ceil(cols) as f32 * 63.5 + 20.;
        }
        let sections = [
            ("En çok dinlediklerin", Feed::Top, top),
            ("Son dinlenenler", Feed::Recent, recent),
            ("Yeni çıkanlar", Feed::New, new),
            ("Çalma listelerin", Feed::Lists, lists),
        ];
        let mut any = false;
        for (title, f, items) in sections {
            if items.is_empty() {
                continue;
            }
            any = true;
            if self.all_button(u, b, y, title) {
                self.go(Page::Spotify(f))
            }
            y = heading(u, b, y, title);
            y = self.grid(u, b, y, &items, true) + 25.;
        }
        if !any {
            let busy = self.feeds.values().any(|p| p.busy);
            u.text(
                rect(b.left(), y, b.width(), 40.),
                if busy {
                    "Kitaplığın yükleniyor…"
                } else {
                    "Dinlemek istediğin müziği ara."
                },
                17.,
                Semibold,
                s.muted,
            );
            if !busy && u.button(rect(b.left(), y + 50., 165., 34.), "Göz at", false) {
                self.go(Page::Browse)
            }
            y += 90.
        }
        y
    }
    fn all_button(&self, u: &mut Canvas, b: Rect, y: f32, title: &str) -> bool {
        let r = rect(b.right() - 112., y, 112., 30.);
        let q = u.hit(("all", title), r, false);
        u.middle(
            r,
            "Tümünü göster",
            12.,
            if q.hovered { u.skin.text } else { u.skin.muted },
        );
        q.clicked
    }
    pub(super) fn browse(&mut self, u: &mut Canvas, b: Rect) -> f32 {
        let s = u.skin;
        u.text(
            rect(b.left(), b.top(), b.width(), 36.),
            "Göz at",
            28.,
            Bold,
            s.text,
        );
        let tags = [
            ("Müzik", "tag:new", Kind::Album, 0xcb1384, Icon::Music),
            ("Podcast’ler", "podcast", Kind::Show, 0x006152, Icon::Mic),
            (
                "Sesli kitaplar",
                "audiobook",
                Kind::Book,
                0x3149bb,
                Icon::Books,
            ),
            ("Senin için", "", Kind::Song, 0x213568, Icon::Heart),
            ("Antrenman", "workout", Kind::List, 0x7c7a7b, Icon::Flash),
            ("Uyku", "uyku", Kind::List, 0x56366f, Icon::Moon),
            ("Odaklan", "focus", Kind::List, 0x25546a, Icon::Layers),
            (
                "Yeni çıkanlar",
                "tag:new",
                Kind::Album,
                0x293763,
                Icon::Sparkles,
            ),
            (
                "Kış şarkıları",
                "winter",
                Kind::List,
                0x8b1733,
                Icon::Calendar,
            ),
            (
                "Türkçe pop",
                "Türkçe pop",
                Kind::List,
                0xe62034,
                Icon::MusicQueue,
            ),
            ("Türkçe rap", "Türkçe rap", Kind::List, 0xcf233c, Icon::Mic),
            ("Listeler", "Top 50", Kind::List, 0x9064af, Icon::List),
            ("Eğitim", "eğitim", Kind::Show, 0x447f99, Icon::Books),
            ("Belgesel", "belgesel", Kind::Show, 0x533849, Icon::Photo),
            ("Komedi", "komedi", Kind::Show, 0xb12995, Icon::Mic),
            ("Viral", "viral", Kind::List, 0x991484, Icon::ArrowUp),
            ("Pop", "pop", Kind::List, 0x9f0f34, Icon::Star),
            ("Ruh hali", "mood", Kind::List, 0xc70489, Icon::Heart),
            ("Dans", "dance", Kind::List, 0x006d59, Icon::Wave),
            ("Akustik", "acoustic", Kind::List, 0x8e67ac, Icon::Music),
            (
                "Keşfet",
                "fresh finds",
                Kind::List,
                0xc61185,
                Icon::Sparkles,
            ),
            ("Rock", "rock", Kind::List, 0x006952, Icon::Flash),
            ("Hip-Hop", "hip hop", Kind::List, 0x2c43b5, Icon::Mic),
            ("Indie", "indie", Kind::List, 0xe70e30, Icon::MusicQueue),
            ("Caz", "jazz", Kind::List, 0xb4652a, Icon::Music),
            ("Yolculuk", "yolculuk", Kind::List, 0x98366e, Icon::Plane),
            ("R&B", "r&b", Kind::List, 0xac4d17, Icon::Wave),
            ("K-Pop", "k-pop", Kind::List, 0xd81b3b, Icon::Star),
        ];
        let cols = (b.width() / 235.).floor().max(2.) as usize;
        let step = (b.width() + 12.) / cols as f32;
        for (i, (title, term, k, rgb, icon)) in tags.iter().enumerate() {
            let a = rect(
                b.left() + step * (i % cols) as f32,
                b.top() + 49. + 104. * (i / cols) as f32,
                step - 12.,
                92.,
            );
            if !a.intersects(&u.clip) {
                continue;
            }
            let response = u.hit(("topic", i), a, false);
            let color = Color::hex(*rgb);
            u.gradient(a, 19., color, color.lerp(Color::hex(0x110e2d), 0.68));
            if response.hovered {
                u.fill(a, 19., Color::white(0.11))
            }
            u.text(
                rect(a.left() + 15., a.top() + 12., a.width() - 101., 25.),
                title,
                16.4,
                Bold,
                s.text,
            );
            let tile = rect(a.right() - 77., a.top() + 15.5, 61., 61.);
            let f = Feed::Search(term.to_string(), *k);
            let data = match i {
                0 | 7 => Feed::New,
                1 => Feed::Shows,
                2 => Feed::Books,
                3 => Feed::Top,
                _ => f.clone(),
            };
            if let Some(t) = self
                .feeds
                .get(&data)
                .and_then(|p| p.items.get(i % p.items.len().max(1)))
                .cloned()
            {
                self.art(u, &t, tile)
            } else {
                u.gradient(
                    tile,
                    8.,
                    color.lerp(Color::WHITE, 0.43),
                    color.lerp(s.ink, 0.34),
                );
                u.stroke(tile, 8., Color::white(0.17));
                u.icon(tile, 34., *icon, Color::white(0.93))
            }
            if response.clicked {
                self.go(Page::Spotify(if i == 3 {
                    Feed::Top
                } else if i == 7 {
                    Feed::New
                } else {
                    f
                }))
            }
        }
        b.top() + 49. + tags.len().div_ceil(cols) as f32 * 104.
    }
    fn guest_page(&mut self, u: &mut Canvas, b: Rect) -> f32 {
        let y = b.top();
        let s = u.skin;
        u.text(
            rect(b.left(), y, b.width(), 39.),
            "Spotify",
            28.,
            Bold,
            s.text,
        );
        u.text(
            rect(b.left(), y + 48., b.width(), 26.),
            "Katalogda aramak ve kitaplığına ulaşmak için giriş yap.",
            14.,
            Regular,
            s.muted,
        );
        if u.button(
            rect(b.left(), y + 91., 180., 39.),
            "Spotify ile giriş yap",
            true,
        ) {
            self.sign_in(false)
        }
        y + 146.
    }
    fn grid(&mut self, u: &mut Canvas, b: Rect, y: f32, items: &[Item], one: bool) -> f32 {
        if items.is_empty() {
            return y;
        }
        let s = u.skin;
        let gap = s.space;
        let n = ((b.width() + gap) / (s.width * 0.96 + gap)).round().max(2.) as usize;
        let pitch = (b.width() + gap) / n as f32;
        let side = pitch - gap;
        let high = side + 64.;
        for (i, t) in items
            .iter()
            .take(if one { n } else { items.len() })
            .enumerate()
        {
            let x = b.left() + pitch * (i % n) as f32;
            let y = y + high * (i / n) as f32;
            let r = rect(x, y, side, side + 50.);
            if !r.intersects(&u.clip) {
                continue;
            }
            let hover = u.hit(("grid", i, &t.source, y.round() as i32), r, false);
            self.art(u, t, rect(x, y, side, side));
            let on = self
                .deck
                .current
                .as_ref()
                .is_some_and(|v| v.source == t.source);
            u.raw_text(
                rect(x + 1., y + side + 7., side - 2., 20.),
                &t.title,
                14.,
                Bold,
                if on || hover.hovered {
                    s.accent
                } else {
                    s.text
                },
            );
            u.raw_text(
                rect(x + 1., y + side + 26., side - 2., 19.),
                &t.detail,
                12.,
                Regular,
                s.muted,
            );
            if hover.clicked {
                self.select(t.clone(), items)
            }
        }
        y + if one {
            1.
        } else {
            items.len().div_ceil(n) as f32
        } * high
    }
    fn table(&mut self, u: &mut Canvas, b: Rect, y: f32, items: &[Item]) -> f32 {
        if items.is_empty() {
            return y;
        }
        let s = u.skin;
        let x = b.left();
        let album = x + b.width() * 0.552;
        let width = if b.width() > 680. {
            album - x - 106.
        } else {
            b.width() - 186.
        };
        let duration = b.right() - 41.;
        u.text(
            rect(x + 90., y, width, 23.),
            "Başlık",
            11.5,
            Regular,
            s.muted,
        );
        if b.width() > 680. {
            u.text(rect(album, y, 145., 23.), "Albüm", 11.5, Regular, s.muted)
        }
        u.right(rect(duration - 60., y, 60., 23.), "Süre", 11.5, s.muted);
        let height = s.row - 1.8;
        let y = y + 23.;
        let start = ((u.clip.top() - y).max(0.) / height) as usize;
        for (i, t) in items.iter().enumerate().skip(start) {
            let top = y + height * i as f32;
            if top > u.clip.bottom() {
                break;
            }
            let row = rect(x, top, b.width(), height);
            let current = self
                .deck
                .current
                .as_ref()
                .is_some_and(|a| a.source == t.source);
            let q = u.hit(("track", i, &t.source), row, false);
            let action = rect(row.right() - 36., row.center().y - 16., 32., 32.);
            let copy = t.link();
            let share = q.hovered || u.c.input.pointer.is_some_and(|p| row.contains(p));
            if share {
                u.fill(row, 9., Color::white(0.085))
            }
            let ix = rect(x + 3., top, 34., height);
            if share && t.available {
                u.icon(
                    ix,
                    16.,
                    if current && !self.deck.paused {
                        Icon::Pause
                    } else {
                        Icon::Play
                    },
                    s.text,
                )
            } else if current && !self.deck.paused {
                u.icon(ix, 17., Icon::Wave, s.accent)
            } else {
                u.center(ix, &(i + 1).to_string(), 12.5, Regular, s.muted)
            }
            self.art(u, t, rect(x + 40., row.center().y - 18., 36., 36.));
            let main = if current {
                s.accent
            } else if t.available {
                s.text
            } else {
                s.muted.alpha(0.57)
            };
            let sub = if t.available {
                s.muted
            } else {
                s.muted.alpha(0.55)
            };
            u.raw_text(
                rect(x + 90., row.center().y - 20., width, 21.),
                &t.title,
                14.,
                Bold,
                main,
            );
            let extra = if t.explicit {
                badge(u, x + 90., row.center().y + 0.5);
                23.
            } else {
                0.
            };
            u.raw_text(
                rect(x + 90. + extra, row.center().y, width - extra, 18.),
                &t.detail,
                12.,
                Regular,
                sub,
            );
            if b.width() > 680. {
                u.raw_text(
                    rect(album, top, duration - 75. - album, height),
                    &t.album,
                    12.,
                    Regular,
                    sub,
                )
            }
            let len = t.duration;
            u.right(
                rect(duration - 64., top, 64., height),
                &format!("{}:{:02}", len / 60000, len / 1000 % 60),
                12.,
                sub,
            );
            if share
                && let Some(url) = copy
                && u.tool(&format!("copy-{i}"), action, Icon::Copy, false)
            {
                u.c.copy_text(url);
                self.notice = Some("Spotify bağlantısı kopyalandı.".into())
            }
            if q.clicked {
                if current {
                    self.toggle()
                } else if self.page == Page::Queue {
                    self.play(i)
                } else {
                    self.select(t.clone(), items)
                }
            }
        }
        y + height * items.len() as f32
    }
    fn tail(&mut self, u: &mut Canvas, b: Rect, y: f32, f: &Feed) -> f32 {
        let Some(p) = self.feeds.get(f) else { return y };
        let s = u.skin;
        let row = rect(b.left(), y + 7., b.width(), 35.);
        if p.busy {
            u.text(row, "Yükleniyor…", 14., Regular, s.muted)
        } else if !p.error.is_empty() {
            u.text(
                rect(row.left(), row.top(), b.width() - 153., 35.),
                &p.error,
                13.,
                Regular,
                s.muted,
            );
            if u.button(
                rect(row.right() - 137., row.top(), 137., 35.),
                "Tekrar dene",
                false,
            ) {
                self.feed(f.clone(), p.offset > 0)
            }
        } else if p.more {
            if if self.prefs.low || matches!(f, Feed::Search(_, Kind::People)) {
                u.button(row, "Daha fazla", false)
            } else {
                y < u.c.screen.bottom() + 215.
            } {
                self.feed(f.clone(), true)
            }
        } else if p.items.is_empty() {
            u.text(row, "Sonuç bulunamadı.", 14., Regular, s.muted);
        } else {
            return y;
        }
        y + 52.
    }
    fn list_head(
        &mut self,
        u: &mut Canvas,
        b: Rect,
        parent: &Item,
        items: &[Item],
        more: bool,
    ) -> f32 {
        let s = u.skin;
        let y = b.top();
        let x = b.left() + 150.;
        let w = b.width() - 150.;
        self.art(u, parent, rect(b.left(), y, 127., 127.));
        u.text(rect(x, y - 1., w, 39.), &parent.title, 28., Bold, s.text);
        let minutes = items.iter().map(|i| i.duration).sum::<u64>() / 60000;
        let duration = if minutes > 59 {
            format!("{} sa {} dk", minutes / 60, minutes % 60)
        } else {
            format!("{minutes} dk")
        };
        let detail = if items.is_empty() || !items[0].playable() {
            parent.detail.clone()
        } else if more {
            format!("{}  ·  {}+ parça", parent.detail, items.len())
        } else {
            format!("{}  ·  {} parça  ·  {duration}", parent.detail, items.len())
        };
        u.text(rect(x, y + 38., w, 22.), &detail, 13.4, Regular, s.muted);
        let mut pos = x;
        if let Some(first) = items.iter().find(|t| t.playable() && t.available) {
            let playing = !self.deck.paused
                && self
                    .deck
                    .current
                    .as_ref()
                    .is_some_and(|c| items.iter().any(|t| t.source == c.source));
            if u.play_button("collection-play", rect(pos, y + 85., 42., 42.), playing) {
                if playing {
                    self.toggle()
                } else {
                    self.select(first.clone(), items)
                }
            }
            if u.tool(
                "collection-shuffle",
                rect(pos + 51., y + 87., 39., 39.),
                Icon::Shuffle,
                self.deck.shuffle,
            ) {
                self.shuffle()
            }
            pos += 100.;
        }
        let on = self.favorite(parent);
        let save = rect(pos, y + 89., 121., 34.);
        let q = u.hit("save-collection", save, false);
        u.glass(save, 17.);
        u.icon(
            rect(pos + 6., save.top(), 29., 34.),
            16.,
            if on { Icon::Check } else { Icon::Plus },
            if on { s.accent } else { s.text },
        );
        u.text(
            rect(pos + 36., save.top(), 82., 34.),
            if on { "Kaydedildi" } else { "Kaydet" },
            13.,
            Bold,
            s.text,
        );
        if q.clicked {
            self.heart(parent)
        }
        if u.tool(
            "share",
            rect(pos + 129., y + 88., 36., 36.),
            Icon::Link,
            false,
        ) && let Some(link) = parent.link()
        {
            u.c.copy_text(link);
            self.notice = Some("Bağlantı kopyalandı.".into())
        }
        let names = items
            .iter()
            .filter_map(|i| (!i.detail.is_empty()).then_some(i.detail.as_str()))
            .take(3)
            .collect::<Vec<_>>()
            .join("  ·  ");
        u.text(
            rect(b.left(), y + 134., b.width(), 23.),
            &names,
            12.5,
            Regular,
            s.muted,
        );
        let sort = rect(b.left(), y + 168., 230., 34.);
        let q = u.hit("list-sort", sort, false);
        u.glass(sort, 17.);
        u.text(
            rect(sort.left() + 14., sort.top(), 175., 34.),
            ["Özel sıra", "Başlık", "Sanatçı", "Süre"][self.sort],
            14.,
            Bold,
            s.text,
        );
        u.icon(
            rect(sort.right() - 35., sort.top(), 34., 34.),
            14.,
            Icon::ChevronsUpDown,
            s.muted,
        );
        if q.clicked {
            self.sort = (self.sort + 1) % 4;
            u.c.request_repaint()
        }
        y + 211.
    }
    pub(super) fn results(&mut self, u: &mut Canvas, b: Rect) -> f32 {
        let s = u.skin;
        let mut y = b.top();
        let (title, mut items, feed) = match &self.page {
            Page::Local => ("Dosyalar", self.local.clone(), None),
            Page::Favorites => (
                "Beğenilenler",
                self.local
                    .iter()
                    .filter(|t| self.favorite(t))
                    .cloned()
                    .collect(),
                None,
            ),
            Page::Queue => ("Çalma sırası", self.deck.queue.clone(), None),
            Page::Spotify(f) if self.logged => {
                let title = match &f {
                    Feed::Likes => "Beğenilen şarkılar",
                    Feed::Top => "En çok dinlediklerin",
                    Feed::Recent => "Son dinlenenler",
                    Feed::New => "Yeni çıkanlar",
                    Feed::Lists => "Çalma listelerin",
                    Feed::Shows => "Podcast’lerin",
                    Feed::Books => "Sesli kitapların",
                    Feed::Search(_, k) => label(*k),
                    Feed::Collection(_) => "",
                    Feed::Lookup(_) => "Spotify",
                };
                (title, self.items(f), Some(f.clone()))
            }
            _ => return self.guest_page(u, b),
        };
        if let Some(Feed::Search(q, Kind::All)) = &feed {
            for k in [
                Kind::Song,
                Kind::Artist,
                Kind::Album,
                Kind::List,
                Kind::Show,
            ] {
                let picks = items
                    .iter()
                    .filter(|t| category(t) == k)
                    .take(if k == Kind::Song { 5 } else { 10 })
                    .cloned()
                    .collect::<Vec<_>>();
                if picks.is_empty() {
                    continue;
                }
                if self.all_button(u, b, y, label(k)) {
                    self.go(Page::Spotify(Feed::Search(q.clone(), k)))
                }
                y = heading(u, b, y, label(k));
                y = if k == Kind::Song {
                    self.table(u, b, y, &picks)
                } else {
                    self.grid(u, b, y, &picks, true)
                } + 21.;
            }
            return self.tail(u, b, y, feed.as_ref().unwrap());
        }
        if let Some(Feed::Search(q, Kind::People)) = &feed {
            let a = rect(b.left(), y, b.width(), 44.);
            u.text(
                rect(a.left(), y, a.width() - 185., 44.),
                "Eşleşen liste sahipleri · Tam kimlik için @ kullan",
                13.,
                Regular,
                s.muted,
            );
            if u.button(
                rect(a.right() - 178., y + 4., 178., 34.),
                "Spotify’da herkesi ara",
                false,
            ) {
                let mut url = reqwest::Url::parse("https://open.spotify.com/search").unwrap();
                url.path_segments_mut().unwrap().push(q).push("users");
                spotify::open(url.as_str());
            }
            y += 50.;
        }
        match self.sort {
            1 => items.sort_by_cached_key(|t| t.title.to_lowercase()),
            2 => items.sort_by_cached_key(|t| t.detail.to_lowercase()),
            3 => items.sort_by_key(|t| t.duration),
            _ => (),
        }
        if let Some(Feed::Collection(key)) = &feed
            && let Some(parent) = self.names.get(key).cloned()
        {
            let more = feed
                .as_ref()
                .and_then(|f| self.feeds.get(f))
                .is_some_and(|p| p.more);
            y = self.list_head(u, b, &parent, &items, more);
        } else if matches!(feed, Some(Feed::Search(..))) {
            y = heading(u, b, y, title)
        } else {
            u.text(
                rect(b.left(), y, b.width() - 155., 40.),
                title,
                28.,
                Bold,
                s.text,
            );
            if self.page == Page::Local
                && u.button(
                    rect(b.right() - 140., y + 2., 140., 35.),
                    "Dosya ekle",
                    false,
                )
            {
                self.choose()
            }
            if let Some(f) = &feed
                && u.tool(
                    "reload",
                    rect(b.right() - 40., y + 4., 36., 36.),
                    Icon::Redo,
                    false,
                )
            {
                self.feed(f.clone(), false)
            }
            y += 58.;
        }
        if items.first().is_some_and(|t| t.playable()) {
            y = self.table(u, b, y, &items)
        } else {
            y = self.grid(u, b, y, &items, false)
        }
        if let Some(f) = &feed {
            return self.tail(u, b, y, f);
        }
        if items.is_empty() {
            let message = match self.page {
                Page::Local => "Müzik dosyalarını buraya sürükle veya Finder’dan seç.",
                Page::Favorites => "Yerel parçaları kalp düğmesiyle buraya ekleyebilirsin.",
                _ => "Çalma sırası boş.",
            };
            u.text(
                rect(b.left(), y, b.width(), 30.),
                message,
                14.,
                Regular,
                s.muted,
            );
            if !self.logged
                && u.button(
                    rect(b.left(), y + 55., 174., 36.),
                    "Spotify ile giriş yap",
                    false,
                )
            {
                self.sign_in(false)
            }
            y += 105.;
        }
        y
    }
}
