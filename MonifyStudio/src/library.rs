use super::*;
use crate::ui::badge;
use Weight::{Bold, Regular, Semibold};
use std::sync::Arc;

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

fn empty_message(f: &Feed) -> &'static str {
    match f {
        Feed::Shows => "Kitaplığında kayıtlı podcast yok.",
        Feed::Books => "Kitaplığında kayıtlı sesli kitap yok.",
        Feed::Search(_, Kind::Show) => "Podcast bulunamadı. Başka bir başlık ara.",
        Feed::Search(_, Kind::Book) => "Sesli kitap bulunamadı. Katalog ülkeye göre değişebilir.",
        Feed::Collection(Source::Show(_)) => "Bu podcast için bölüm bulunamadı.",
        Feed::Collection(Source::Book(_)) => "Bu kitap için erişilebilir bölüm bulunamadı.",
        _ => "Sonuç bulunamadı.",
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
// Natural-order pages borrow from Studio. Only a filtered or sorted view
// needs an index, and changing scroll position never rebuilds that index.
#[derive(Clone)]
pub(super) struct Rows {
    page: Page,
    order: Option<Arc<[usize]>>,
    pub(super) len: usize,
}
#[derive(Default)]
pub(super) struct LibraryCache {
    current: Option<(usize, usize, Rows)>,
}
impl LibraryCache {
    pub(super) fn clear(&mut self) {
        self.current = None;
    }
}
impl Rows {
    fn source<'a>(app: &'a Studio, page: &Page) -> &'a [Item] {
        match page {
            Page::Local | Page::Favorites => &app.local,
            Page::Queue => &app.deck.queue,
            Page::Spotify(f) => app.feed_items(f),
            _ => &[],
        }
    }
    pub(super) fn natural(app: &Studio, page: Page) -> Self {
        let len = Self::source(app, &page).len();
        Self {
            page,
            len,
            order: None,
        }
    }
    pub(super) fn indexed(page: Page, order: Vec<usize>) -> Self {
        Self {
            page,
            len: order.len(),
            order: Some(order.into()),
        }
    }
    fn results(app: &mut Studio) -> Self {
        let page = &app.page;
        let sort = if matches!(page, Page::Spotify(Feed::Collection(_))) {
            app.sort
        } else {
            0
        };
        if sort == 0 && *page != Page::Favorites {
            return Self::natural(app, page.clone());
        }
        let items = Self::source(app, page);
        if let Some((count, key, rows)) = &app.library_cache.current
            && *count == items.len()
            && *key == sort
            && rows.page == *page
        {
            return rows.clone();
        }
        let mut order: Vec<_> = if *page == Page::Favorites {
            let saved: HashSet<_> = app.prefs.favorites.iter().collect();
            (0..items.len())
                .filter(|&i| matches!(&items[i].source, Source::File(p) if saved.contains(p)))
                .collect()
        } else {
            (0..items.len()).collect()
        };
        match sort {
            1 => order.sort_by_cached_key(|&i| items[i].title.to_lowercase()),
            2 => order.sort_by_cached_key(|&i| items[i].detail.to_lowercase()),
            3 => order.sort_by_key(|&i| items[i].duration),
            _ => (),
        }
        let rows = Self::indexed(page.clone(), order);
        app.library_cache.current = Some((items.len(), sort, rows.clone()));
        rows
    }
    fn index(&self, i: usize) -> usize {
        self.order.as_ref().map_or(i, |order| order[i])
    }
    fn iter<'a>(&'a self, app: &'a Studio) -> impl Iterator<Item = &'a Item> {
        let items = Self::source(app, &self.page);
        (0..self.len).map(move |i| &items[self.index(i)])
    }
    pub(super) fn item<'a>(&self, app: &'a Studio, i: usize) -> &'a Item {
        &Self::source(app, &self.page)[self.index(i)]
    }
    pub(super) fn cover(&self, app: &mut Studio, i: usize) -> Option<ImageId> {
        let t = self.item(app, i);
        if let Some(image) = app.covers.get(&t.source) {
            *image
        } else if t.file() || !t.art.is_empty() {
            app.cover(&t.clone())
        } else {
            None
        }
    }
    pub(super) fn select(&self, app: &mut Studio, i: usize) {
        let t = self.item(app, i).clone();
        if t.playable() && t.available {
            let tracks = self
                .iter(app)
                .filter(|a| a.playable() && a.file() == t.file())
                .cloned()
                .collect();
            app.select_queue(tracks, &t.source);
        } else {
            app.select(t, &[]);
        }
    }
}

pub(super) fn visible(clip: Rect, y: f32, step: f32, count: usize) -> std::ops::Range<usize> {
    let start = ((clip.top() - y) / step).floor() as usize;
    let end = ((clip.bottom() - y) / step).ceil() as usize;
    start.min(count)..end.min(count)
}

impl Studio {
    pub(super) fn feed_items(&self, f: &Feed) -> &[Item] {
        self.feeds.get(f).map_or(&[], |p| p.items.as_slice())
    }
    pub(super) fn filters(&mut self, u: &mut Canvas, b: Rect) -> f32 {
        let Page::Spotify(Feed::Search(q, active)) = self.page.clone() else {
            return 0.;
        };
        let mut x = b.left();
        let mut y = b.top();
        let widths = CATEGORIES.map(|(_, t)| u.words(t, 13.));
        let words = widths.iter().sum::<f32>();
        let pad =
            ((b.width() - words - 7. * if b.width() < 730. { 4. } else { 8. }) / 8.).clamp(5., 25.);
        for ((k, title), text_width) in CATEGORIES.into_iter().zip(widths) {
            let width = text_width + pad;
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
            if x + width > b.right() && x > b.left() {
                x = b.left();
                y += 39.;
            }
            if u.pill(rect(x, y, width, 31.), title, i == self.home_tab, false) {
                self.home_tab = i;
                self.scroll.jump(0.);
            }
            x += width + 8.;
        }
        y += 46.;
        if self.home_tab >= 2 {
            let (saved, kind, title, term, discover) = if self.home_tab == 2 {
                (
                    Feed::Shows,
                    Kind::Show,
                    "Podcast’lerin",
                    "podcast",
                    "Podcast keşfet",
                )
            } else {
                (
                    Feed::Books,
                    Kind::Book,
                    "Sesli kitapların",
                    "audiobook",
                    "Sesli kitap keşfet",
                )
            };
            // /me endpoints only return saved items. Load a real catalog
            // search independently, even if the library is empty or denied.
            let catalog = Feed::Search(term.into(), kind);
            for feed in [&catalog, &saved] {
                if !self.feeds.contains_key(feed) {
                    self.feed(feed.clone(), false);
                }
            }
            let items = Rows::natural(self, Page::Spotify(saved.clone()));
            if items.len > 0 && self.all_button(u, b, y, title) {
                self.go(Page::Spotify(saved));
                return y;
            }
            y = heading(u, b, y, title);
            if items.len == 0 {
                y = self.tail(u, b, y, &saved);
            } else {
                y = self.grid(u, b, y, &items, true);
                if self.page != Page::Home {
                    return y;
                }
            }
            y += 14.;
            if u.tool(
                "refresh-spoken",
                rect(b.right() - 36., y, 36., 32.),
                Icon::Redo,
                false,
            ) {
                self.feed(catalog.clone(), false);
                self.feed(saved, false);
            }
            let items = Rows::natural(self, Page::Spotify(catalog.clone()));
            y = heading(u, b, y, discover);
            y = self.grid(u, b, y, &items, false);
            if self.page != Page::Home {
                return y;
            }
            return self.tail(u, b, y, &catalog);
        }
        if self.home_tab == 0 {
            let mut quick = Vec::with_capacity(10);
            let mut seen = HashSet::with_capacity(9);
            'feeds: for (feed, start, limit) in [
                (Feed::Lists, 0, 4),
                (Feed::Recent, 0, 1),
                (Feed::Lists, 4, usize::MAX),
                (Feed::Recent, 1, usize::MAX),
                (Feed::Top, 0, usize::MAX),
            ] {
                let rows = Rows::natural(self, Page::Spotify(feed));
                for (i, item) in Rows::source(self, &rows.page)
                    .iter()
                    .enumerate()
                    .skip(start)
                    .take(limit)
                {
                    if seen.insert(&item.source) {
                        quick.push(Some((rows.clone(), i)));
                        if quick.len() == 9 {
                            break 'feeds;
                        }
                    }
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
                let glow = u.motion(
                    ("quick-hover", i),
                    r,
                    f32::from(q.hovered && !self.scroll.moving()),
                    Tuning::SNAP,
                );
                u.fill(r, s.frame(r), s.card.alpha(0.39 + 0.22 * glow));
                let a = rect(r.left() + 4., r.top() + 4., 48., 48.);
                let (name, subtitle) = if let Some((rows, index)) = t {
                    let image = rows.cover(self, *index);
                    let item = rows.item(self, *index);
                    Self::paint_art(u, item, a, image);
                    (item.title.as_str(), item.detail.as_str())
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
                    if let Some((rows, index)) = t {
                        let item = rows.item(self, *index).clone();
                        self.select(item.clone(), std::slice::from_ref(&item))
                    } else {
                        self.go(Page::Spotify(Feed::Likes))
                    }
                }
            }
            y += quick.len().div_ceil(cols) as f32 * 63.5 + 20.;
        }
        let sections = [
            ("En çok dinlediklerin", Feed::Top),
            ("Son dinlenenler", Feed::Recent),
            ("Yeni çıkanlar", Feed::New),
            ("Çalma listelerin", Feed::Lists),
        ];
        let mut any = false;
        for (title, f) in sections {
            if self.feed_items(&f).is_empty() {
                continue;
            }
            any = true;
            if self.all_button(u, b, y, title) {
                self.go(Page::Spotify(f.clone()))
            }
            let items = Rows::natural(self, Page::Spotify(f));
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
        if !r.intersects(&u.clip) {
            return false;
        }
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
            let color = Color::hex(*rgb).lerp(s.card, 0.31);
            u.gradient(a, s.frame(a), color, color.lerp(Color::hex(0x110e2d), 0.68));
            if response.hovered && !self.scroll.moving() {
                u.fill(a, s.frame(a), Color::white(0.11))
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
                    s.frame(tile),
                    color.lerp(Color::WHITE, 0.43),
                    color.lerp(s.ink, 0.34),
                );
                u.stroke(tile, s.frame(tile), Color::white(0.17));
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
    fn grid(&mut self, u: &mut Canvas, b: Rect, y: f32, items: &Rows, one: bool) -> f32 {
        if items.len == 0 {
            return y;
        }
        let s = u.skin;
        let gap = s.space;
        let n = ((b.width() + gap) / (s.width * 0.96 + gap)).round().max(2.) as usize;
        let pitch = (b.width() + gap) / n as f32;
        let side = pitch - gap;
        let high = side + 64.;
        let rows = if one { 1 } else { items.len.div_ceil(n) };
        let visible = visible(u.clip, y, high, rows);
        for i in visible.start * n..(visible.end * n).min(items.len) {
            let x = b.left() + pitch * (i % n) as f32;
            let y = y + high * (i / n) as f32;
            let r = rect(x, y, side, side + 50.);
            if !r.intersects(&u.clip) {
                continue;
            }
            if !self.scroll.moving()
                && matches!(&items.page, Page::Spotify(feed @ Feed::Search(_, Kind::People)) if self.feeds.get(feed).is_some_and(|r| !r.busy && r.error.is_empty()))
                && let Source::User(id) = &items.item(self, i).source
                && items.item(self, i).art.is_empty()
            {
                self.request_avatar(&id.clone());
            }
            let image = items.cover(self, i);
            let t = items.item(self, i);
            let key = (i, &items.page, &t.source);
            let hover = u.hit(("grid", key), r, false);
            let lift = u.motion(
                ("lift", key),
                r,
                f32::from(hover.hovered && !self.scroll.moving()),
                Tuning::SNAP,
            );
            let dy = if u.c.theme.reduce_motion {
                0.
            } else {
                -3. * lift
            };
            let art = rect(x, y + dy, side, side);
            if lift > 0. {
                let radius = if matches!(t.source, Source::User(_) | Source::Artist(_)) {
                    side / 2.
                } else {
                    s.frame(art)
                };
                u.fill(art.expand(3.), radius + 3., s.accent.alpha(0.24 * lift));
            }
            Self::paint_art(u, t, art, image);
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
                if on || (hover.hovered && !self.scroll.moving()) {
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
                // Navigation can evict the old search from the feed cache.
                items.select(self, i);
                break;
            }
        }
        y + rows as f32 * high
    }
    fn table(&mut self, u: &mut Canvas, b: Rect, y: f32, items: &Rows) -> f32 {
        if items.len == 0 {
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
            let column = match &items.page {
                Page::Spotify(Feed::Collection(Source::Show(_))) => "Podcast",
                Page::Spotify(Feed::Collection(Source::Book(_))) => "Sesli kitap",
                _ => "Albüm",
            };
            u.text(rect(album, y, 145., 23.), column, 11.5, Regular, s.muted)
        }
        u.right(rect(duration - 60., y, 60., 23.), "Süre", 11.5, s.muted);
        let height = s.row - 1.8;
        let y = y + 23.;
        for i in visible(u.clip, y, height, items.len) {
            let image = items.cover(self, i);
            let t = items.item(self, i);
            let top = y + height * i as f32;
            let row = rect(x, top, b.width(), height);
            let current = self
                .deck
                .current
                .as_ref()
                .is_some_and(|a| a.source == t.source);
            let q = u.hit(("track", i, &t.source), row, false);
            let action = rect(row.right() - 36., row.center().y - 16., 32., 32.);
            let share = !self.scroll.moving()
                && (q.hovered || u.c.input.pointer.is_some_and(|p| row.contains(p)));
            if share {
                u.fill(row, s.frame(row), s.card.alpha(0.42))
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
            Self::paint_art(u, t, rect(x + 40., row.center().y - 18., 36., 36.), image);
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
            let mut extra = if t.explicit {
                badge(u, x + 90., row.center().y + 0.5);
                23.
            } else {
                0.
            };
            if self.page == Page::Queue && self.is_suggestion(&t.source) {
                u.icon(
                    rect(x + 90. + extra, row.center().y, 16., 18.),
                    14.,
                    Icon::Sparkles,
                    s.accent,
                );
                extra += 20.;
            }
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
                && !t.file()
                && u.tool(&format!("copy-{i}"), action, Icon::Copy, false)
                && let Some(url) = t.link()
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
                    items.select(self, i)
                }
            }
        }
        y + height * items.len as f32
    }
    fn tail(&mut self, u: &mut Canvas, b: Rect, y: f32, f: &Feed) -> f32 {
        let Some(p) = self.feeds.get(f) else { return y };
        let s = u.skin;
        let row = rect(b.left(), y + 7., b.width(), 35.);
        if p.busy {
            let status = match f {
                Feed::Shows | Feed::Books => "Kitaplığın yükleniyor…",
                Feed::Search(_, Kind::Show | Kind::Book) => "Katalog yükleniyor…",
                Feed::Collection(Source::Show(_) | Source::Book(_)) => "Bölümler yükleniyor…",
                _ => "Yükleniyor…",
            };
            u.text(row, status, 14., Regular, s.muted)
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
                if matches!(f, Feed::Shows | Feed::Books) {
                    "Yenile"
                } else {
                    "Tekrar dene"
                },
                false,
            ) {
                self.feed(f.clone(), p.offset > 0)
            }
        } else if matches!(f, Feed::Search(_, Kind::People)) && p.items.is_empty() {
            u.text(
                row,
                "Eşleşen profil yok. @kimlik veya profil bağlantısını dene.",
                13.,
                Regular,
                s.muted,
            );
        } else if p.more {
            if if self.prefs.low || matches!(f, Feed::Search(_, Kind::People)) {
                u.button(row, "Daha fazla", false)
            } else {
                y < u.c.screen.bottom() + 215.
            } {
                self.feed(f.clone(), true)
            }
        } else if p.items.is_empty() {
            u.text(row, empty_message(f), 14., Regular, s.muted);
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
        items: &Rows,
        more: bool,
    ) -> f32 {
        let s = u.skin;
        let y = b.top();
        if y + 211. <= u.clip.top() || y >= u.clip.bottom() {
            return y + if matches!(parent.source, Source::User(_)) {
                190.
            } else {
                211.
            };
        }
        let x = b.left() + 150.;
        let w = b.width() - 150.;
        self.art(u, parent, rect(b.left(), y, 127., 127.));
        u.text(rect(x, y - 1., w, 39.), &parent.title, 28., Bold, s.text);
        let spoken = matches!(parent.source, Source::Book(_) | Source::Show(_));
        let unit = if spoken { "bölüm" } else { "parça" };
        let detail = if items.len == 0 || !items.item(self, 0).playable() {
            parent.detail.clone()
        } else if more {
            format!("{}  ·  {}+ {unit}", parent.detail, items.len)
        } else {
            let minutes = Rows::source(self, &items.page)
                .iter()
                .map(|i| i.duration)
                .sum::<u64>()
                / 60000;
            let duration = if minutes > 59 {
                format!("{} sa {} dk", minutes / 60, minutes % 60)
            } else {
                format!("{minutes} dk")
            };
            format!("{}  ·  {} {unit}  ·  {duration}", parent.detail, items.len)
        };
        u.text(rect(x, y + 38., w, 22.), &detail, 13.4, Regular, s.muted);
        if matches!(parent.source, Source::User(_)) {
            if u.button(rect(x, y + 78., 176., 34.), "Bağlantıyı kopyala", false)
                && let Some(url) = parent.link()
            {
                u.c.copy_text(url);
                self.notice = Some("Profil bağlantısı kopyalandı.".into());
            }
            let fallback = matches!(&items.page, Page::Spotify(feed) if self.feeds.get(feed).is_some_and(|r| !r.error.is_empty() && r.offset == 0 && !r.items.is_empty()));
            let mut heading_text = if fallback {
                "Aramada bulunan listeler"
            } else {
                "Herkese açık çalma listeleri"
            }
            .to_owned();
            if items.len > 0 {
                heading_text.push_str(&format!(" · {}{}", items.len, if more { "+" } else { "" }));
            }
            heading(u, b, y + 151., &heading_text);
            return y + 190.;
        }
        let mut pos = x;
        let first = items.iter(self).position(|t| t.playable() && t.available);
        if let Some(first) = first {
            let playing = !self.deck.paused
                && self
                    .deck
                    .current
                    .as_ref()
                    .is_some_and(|c| items.iter(self).any(|t| t.source == c.source));
            if u.play_button("collection-play", rect(pos, y + 85., 42., 42.), playing) {
                if playing {
                    self.toggle()
                } else {
                    items.select(self, first)
                }
            }
            if u.tool(
                "collection-shuffle",
                rect(pos + 51., y + 87., 39., 39.),
                self.shuffle_icon(),
                self.deck.shuffle,
            ) {
                self.shuffle()
            }
            pos += 100.;
        }
        let on = self.favorite(parent);
        let renew = self.library_access.needs_renewal(&parent.source);
        let busy = self.pending_saves.contains(&parent.source);
        let save = rect(pos, y + 89., if renew { 155. } else { 121. }, 34.);
        let q = u.hit("save-collection", save, false);
        u.glass(save, s.button(save));
        u.icon(
            rect(pos + 6., save.top(), 29., 34.),
            16.,
            if on { Icon::Check } else { Icon::Plus },
            if on { s.accent } else { s.text },
        );
        u.text(
            rect(pos + 36., save.top(), save.width() - 39., 34.),
            if busy {
                "…"
            } else if renew {
                "İzinleri yenile"
            } else if on {
                "Kaydedildi"
            } else {
                "Kaydet"
            },
            13.,
            Bold,
            s.text,
        );
        if q.clicked && !busy {
            self.heart(parent)
        }
        if u.tool(
            "share",
            rect(save.right() + 8., y + 88., 36., 36.),
            Icon::Link,
            false,
        ) && let Some(link) = parent.link()
        {
            u.c.copy_text(link);
            self.notice = Some("Bağlantı kopyalandı.".into())
        }
        let names = items
            .iter(self)
            .filter_map(|i| (!i.detail.is_empty()).then_some(i.detail.as_str()))
            .take(3)
            .collect::<Vec<_>>()
            .join("  ·  ");
        u.text(
            rect(b.left(), y + 134., b.width(), 23.),
            if renew {
                "Kitaplığını değiştirmek için Spotify iznini yenile."
            } else if spoken && items.len > 0 && first.is_none() {
                "Spotify bu bölümleri hesabında oynatmaya açmamış."
            } else if spoken {
                ""
            } else {
                &names
            },
            12.5,
            Regular,
            s.muted,
        );
        let sort = rect(b.left(), y + 168., 230., 34.);
        let q = u.hit("list-sort", sort, false);
        u.glass(sort, s.button(sort));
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
        let (title, feed) = match &self.page {
            Page::Local => ("Dosyalar", None),
            Page::Favorites => ("Beğenilenler", None),
            Page::Queue if self.shuffle_mode() == 2 => ("Akıllı sıra", None),
            Page::Queue => ("Çalma sırası", None),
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
                (title, Some(f.clone()))
            }
            _ => return self.guest_page(u, b),
        };
        let items = Rows::results(self);
        if let Some(Feed::Search(q, Kind::All)) = &feed {
            for k in [
                Kind::Song,
                Kind::Artist,
                Kind::Album,
                Kind::List,
                Kind::People,
                Kind::Show,
                Kind::Book,
            ] {
                let picks = Rows::indexed(
                    items.page.clone(),
                    items
                        .iter(self)
                        .enumerate()
                        .filter_map(|(i, t)| (category(t) == k).then_some(i))
                        .take(if k == Kind::Song { 5 } else { 10 })
                        .collect(),
                );
                if picks.len == 0 {
                    continue;
                }
                if self.all_button(u, b, y, label(k)) {
                    self.go(Page::Spotify(Feed::Search(q.clone(), k)));
                    return y;
                }
                y = heading(u, b, y, label(k));
                y = if k == Kind::Song {
                    self.table(u, b, y, &picks)
                } else {
                    self.grid(u, b, y, &picks, true)
                } + 21.;
                if self.page != items.page {
                    return y;
                }
            }
            return self.tail(u, b, y, feed.as_ref().unwrap());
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
                self.feed(f.clone(), false);
                return self.tail(u, b, y + 58., f);
            }
            y += 58.;
        }
        if items.len > 0 && items.item(self, 0).playable() {
            y = self.table(u, b, y, &items)
        } else {
            y = self.grid(u, b, y, &items, false)
        }
        if let Some(f) = &feed {
            return self.tail(u, b, y, f);
        }
        if items.len == 0 {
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

#[cfg(test)]
mod tests {
    use super::*;

    fn track(title: &str) -> Item {
        Item {
            source: Source::Track(title.into()),
            title: title.into(),
            detail: "Artist".into(),
            duration: 130000,
            art: String::new(),
            album: String::new(),
            motion_hint: Default::default(),
            explicit: false,
            available: true,
        }
    }

    #[test]
    fn viewport_visits_only_intersecting_rows_even_deep_in_a_large_list() {
        let clip = rect(0., 100., 900., 260.);
        assert_eq!(visible(clip, -399_900., 40., 100_000), 10_000..10_007);
        assert_eq!(visible(clip, 20., 40., 10), 2..9);
        assert!(visible(clip, 360., 40., 100).is_empty());
        assert!(visible(clip, -9999., 40., 100).is_empty());
    }

    #[test]
    fn sorted_collections_reuse_the_index_and_grow_without_reordering_source_items() {
        let mut app = Studio::new(Prefs::default());
        let f = Feed::Collection(Source::Album("a".into()));
        app.page = Page::Spotify(f.clone());
        app.feeds.entry(f.clone()).or_default().items = vec![track("B"), track("A")];
        let natural = Rows::results(&mut app);
        assert!(natural.order.is_none());
        assert!(std::ptr::eq(natural.item(&app, 0), &app.feeds[&f].items[0]));
        app.sort = 1;
        let by_title = Rows::results(&mut app);
        let same = Rows::results(&mut app);
        assert!(Arc::ptr_eq(
            by_title.order.as_ref().unwrap(),
            same.order.as_ref().unwrap()
        ));
        assert_eq!(by_title.item(&app, 0).title, "A");
        assert_eq!(app.feeds[&f].items[0].title, "B");
        app.feeds.get_mut(&f).unwrap().items.push(track("0"));
        let next = Rows::results(&mut app);
        assert_eq!(next.item(&app, 0).title, "0");
        app.sort = 0;
        assert_eq!(Rows::results(&mut app).item(&app, 0).title, "B");
    }

    #[test]
    fn spoken_home_and_collections_work_without_saved_items() {
        use rust_glass::headless::Headless;
        let mut h = Headless::new(890, 615, 1.).unwrap();
        for (tab, saved, kind, term, source, episode) in [
            (
                2,
                Feed::Shows,
                Kind::Show,
                "podcast",
                Source::Show("S".into()),
                "EP",
            ),
            (
                3,
                Feed::Books,
                Kind::Book,
                "audiobook",
                Source::Book("B".into()),
                "C",
            ),
        ] {
            let mut app = Studio::new(Prefs::default());
            let (tx, rx) = mpsc::channel();
            app.session = Some(tx);
            app.logged = true;
            app.ready = true;
            app.home_tab = tab;
            let catalog = Feed::Search(term.into(), kind);
            h.step(&mut app, 1. / 60., &[]);
            assert!(matches!(rx.try_recv(),Ok(Action::Read(f,0)) if f==catalog));
            assert!(matches!(rx.try_recv(),Ok(Action::Read(f,0)) if f==saved));
            h.step(&mut app, 1. / 60., &[]);
            assert!(rx.try_recv().is_err());
            let parent = Item {
                source: source.clone(),
                ..track("Series")
            };
            if tab == 2 {
                app.bus.send(Event::Data(saved.clone(), 0, vec![], false));
            } else {
                app.bus
                    .send(Event::Failed(saved.clone(), "Unavailable".into()));
            }
            app.bus
                .send(Event::Data(catalog.clone(), 1, vec![parent], false));
            h.step(&mut app, 1. / 60., &[]);
            assert!(app.feed_items(&saved).is_empty());
            let rows = Rows::natural(&app, Page::Spotify(catalog));
            assert_eq!(rows.len, 1);
            rows.select(&mut app, 0);
            let collection = Feed::Collection(source);
            assert_eq!(app.page, Page::Spotify(collection.clone()));
            assert!(
                rx.try_iter()
                    .any(|a| matches!(a,Action::Read(f,0) if f==collection))
            );
            let row = Item {
                source: Source::Episode(episode.into()),
                album: String::new(),
                ..track("Part")
            };
            let locked = Item {
                source: Source::Episode("locked".into()),
                available: false,
                ..track("Restricted")
            };
            app.bus
                .send(Event::Data(collection.clone(), 2, vec![row, locked], false));
            h.step(&mut app, 1. / 60., &[]);
            let list = Rows::results(&mut app);
            assert_eq!(list.item(&app, 0).album, "Series");
            list.select(&mut app, 1);
            assert!(rx.try_recv().is_err());
            list.select(&mut app, 0);
            assert!(
                matches!(rx.try_recv(),Ok(Action::Play(ids)) if ids==[format!("spotify:episode:{episode}")])
            );
            app.sdk(serde_json::json!({"type":"state","item":{"type":"episode","id":episode,"name":"Part"},"position":500,"paused":false}));
            assert!(app.awaiting.is_none());
            assert_eq!(
                app.deck.current.as_ref().unwrap().source,
                Source::Episode(episode.into())
            );
            assert!(!app.deck.paused);
        }
    }

    #[test]
    fn clicking_a_filtered_view_builds_the_queue_in_display_order() {
        let mut app = Studio::new(Prefs::default());
        let (tx, rx) = mpsc::channel();
        app.session = Some(tx);
        app.logged = true;
        app.ready = true;
        let f = Feed::Search("test".into(), Kind::All);
        app.feeds.entry(f.clone()).or_default().items =
            vec![track("A"), track("B"), track("C"), track("D")];
        let view = Rows::indexed(Page::Spotify(f), vec![2, 0, 3]);
        view.select(&mut app, 1);
        assert_eq!(app.deck.pos, 1);
        assert_eq!(
            app.deck
                .queue
                .iter()
                .map(|t| t.title.as_str())
                .collect::<Vec<_>>(),
            ["C", "A", "D"]
        );
        assert!(
            matches!(rx.try_recv(),Ok(Action::Play(ids)) if ids==["spotify:track:A","spotify:track:D"])
        );
    }

    #[test]
    fn local_favorites_keep_file_order_and_queue_always_uses_current_entries() {
        let mut app = Studio::new(Prefs::default());
        app.page = Page::Favorites;
        app.local = ["1", "2", "3"]
            .map(|n| Item {
                source: Source::File(n.into()),
                ..track(n)
            })
            .into();
        app.prefs.favorites = vec!["3".into(), "2".into()];
        let favorites = Rows::results(&mut app);
        assert_eq!(favorites.item(&app, 0).title, "2");
        assert_eq!(favorites.len, 2);
        app.prefs.favorites = vec!["1".into(), "3".into()];
        app.library_cache.clear();
        assert_eq!(Rows::results(&mut app).item(&app, 0).title, "1");
        app.page = Page::Queue;
        app.deck.queue = vec![track("A")];
        let queue = Rows::results(&mut app);
        assert_eq!(queue.item(&app, 0).title, "A");
        app.deck.queue[0] = track("B");
        assert_eq!(Rows::results(&mut app).item(&app, 0).title, "B");
    }
}
