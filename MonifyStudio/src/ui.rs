use super::*;
use Weight::{Bold, Regular};
use rust_glass::input::Key;
pub(super) struct SidebarOrder {
    logged: bool,
    count: usize,
    sorted: bool,
    filter: String,
    rows: library::Rows,
}

impl Studio {
    fn sidebar_rows(&mut self, compact: bool) -> library::Rows {
        let filter = if compact {
            ""
        } else {
            self.list_filter.as_deref().unwrap_or("")
        };
        let sorted = self.prefs.sort_library;
        let page = if self.logged {
            Page::Spotify(Feed::Lists)
        } else {
            Page::Local
        };
        if !sorted && filter.is_empty() {
            return library::Rows::natural(self, page);
        }
        let items = if self.logged {
            self.feed_items(&Feed::Lists)
        } else {
            &self.local
        };
        let count = items.len();
        if let Some(cache) = &self.sidebar_order
            && cache.logged == self.logged
            && cache.sorted == sorted
            && cache.count == count
            && cache.filter == filter
        {
            return cache.rows.clone();
        }
        let term = filter.to_lowercase();
        let mut indices: Vec<_> = (0..count)
            .filter(|&i| term.is_empty() || items[i].title.to_lowercase().contains(&term))
            .collect();
        if sorted {
            indices.sort_by_cached_key(|&i| items[i].title.to_lowercase());
        }
        let rows = library::Rows::indexed(page, indices);
        self.sidebar_order = Some(SidebarOrder {
            logged: self.logged,
            sorted,
            count,
            filter: filter.to_owned(),
            rows: rows.clone(),
        });
        rows
    }
}

fn time(ms: u64) -> String {
    format!("{}:{:02}", ms / 60000, (ms / 1000) % 60)
}
pub(super) fn field(
    ctx: &mut Context,
    id: &str,
    r: Rect,
    text: &mut String,
    hint: &str,
) -> Response {
    let (size, h) = (ctx.theme.body_size, ctx.theme.control_height);
    ctx.theme.body_size = if r.height() < 32. { 13. } else { 14.5 };
    ctx.theme.control_height = r.height();
    let q = region(ctx, id, r, |ui| {
        ui.add(
            TextEdit::new(text)
                .hint(lang::tr(hint))
                .search()
                .plain()
                .width(r.width()),
        )
    });
    ctx.theme.body_size = size;
    ctx.theme.control_height = h;
    q
}
impl Studio {
    pub(super) fn draw(&mut self, u: &mut Canvas) {
        let s = u.skin;
        let screen = u.c.screen;
        if !self.logged && !self.prefs.guest {
            self.login(u, screen);
            return;
        }
        let (w, h) = (screen.width(), screen.height());
        if h < 240. {
            self.shortcuts(u.c);
            let bar = rect(6., h - 84., w - 12., 80.);
            self.transport(u, bar);
            if u.tool("restore", rect(w - 48., 0., 36., 28.), Icon::Close, false) {
                mac::window(3)
            }
            return;
        }
        let gap = s.gap;
        let top = 38.;
        let compact = self.prefs.compact || (self.friends.open && w < 1170.);
        let side = if compact {
            67.
        } else {
            (s.side * 0.885).min(w * 0.256)
        };
        let bar = rect(gap, h - 80. - gap, w - 2. * gap, 80.);
        let left = rect(gap, top, side, bar.top() - top - gap);
        let x = left.right() + 2. * gap;
        let panel = if self.friends.open {
            (w * 0.24).clamp(241., 294.) + 2. * gap
        } else {
            0.
        };
        let body = rect(x, top + 58., w - x - 2. * gap - panel, h - top - 58.);
        if self.friends.open {
            self.activity(
                u,
                rect(w - panel + gap, top, panel - 2. * gap, left.height()),
            )
        }
        self.shortcuts(u.c);
        self.sidebar(u, left, compact);
        self.header(u, x, body.right(), top);
        if s.flat {
            u.fill(
                body.expand(8.),
                s.radius,
                if self.prefs.ambient && self.deck.current.is_some() {
                    Color::black(0.26)
                } else {
                    Color::hex(0x121214)
                },
            )
        }
        let filters = matches!(self.page, Page::Spotify(Feed::Search(..)));
        let start = body.top() + if filters { self.filters(u, body) } else { 0. };
        let view = rect(x, start, body.width(), bar.top() - start);
        u.clip = if self.prefs.lightweight_panels || s.flat {
            view
        } else {
            rect(x, start, body.width(), bar.bottom() - start)
        };
        let offset = self.scroll.update(u, "main-scroll", view);
        let y = start - offset;
        let b = rect(x, y, body.width(), view.height());
        let width = b.width().min(848.);
        let centered = rect(b.center().x - width / 2., y, width, b.height());
        let end = match self.page {
            Page::Languages => self.languages(u, centered),
            Page::Lyrics => self.lyric_view(u, b),
            Page::Home => self.home(u, b),
            Page::Browse => self.browse(u, b),
            Page::Themes => self.themes(u, b),
            Page::Settings => self.settings(u, centered),
            Page::Devices => self.devices(u, centered),
            Page::Fx => self.fx(u, centered),
            _ => self.results(u, b),
        };
        let limit = (end - y + 22. - view.height()).max(0.);
        if self.scroll.set_limit(limit) {
            u.c.request_relayout();
        }
        u.clip = screen;
        self.scroll.scrollbar(u, view);
        u.layer = u.c.layer(Id::new("bottom"), Order::Bar);
        u.c.interact(Id::new("bar-block"), bar, screen, u.layer, Sense::Hover);
        self.transport(u, bar);
        if u.c.input.take_back() {
            self.back(true)
        }
        if u.c.input.take_forward() {
            self.back(false)
        }
    }
    fn login(&mut self, u: &mut Canvas, screen: Rect) {
        let (cx, cy) = (screen.center().x, screen.center().y);
        let r = rect(cx - 257., cy - 203., 514., 406.);
        let y = r.top();
        let s = u.skin;
        u.glass(r, 27.);
        let paint = |u: &mut Canvas, x: f32, w: f32, h: f32, a: f32| {
            u.c.painter(u.layer, u.clip).gradient(
                rect(x - w / 2., y + 56. - h / 2., w, h),
                w / 2.,
                Color::hex(0xf8d6ff).alpha(a),
                Color::hex(0x875bff).alpha(a),
                vec2(0., 1.),
            )
        };
        for i in -2i32..=2 {
            paint(
                u,
                cx + i as f32 * 10.6,
                7.6,
                [56., 37.5, 19.3][i.unsigned_abs() as usize],
                1.,
            )
        }
        let phase = if self.prefs.reduce {
            0.
        } else {
            u.c.time as f32
        };
        for side in [-1., 1.] {
            for n in 0..17 {
                let i = n as f32;
                let h = 5.
                    + (0.8 * i + phase * 2.8 + side * 0.75).sin().abs().powf(3.)
                        * (6. + 22. * (0.46 * i + phase * 1.5).sin().powi(4));
                paint(u, cx + side * (52. + 9.65 * i), 3.85, h, 0.51 - i * 0.03);
            }
        }
        if !self.prefs.reduce {
            u.c.request_repaint_after(Duration::from_millis(33));
        }
        let row = |offset: f32, h: f32| rect(r.left() + 28., y + offset - h / 2., 458., h);
        let waiting = self.session.is_some();
        u.center(
            row(110., 42.),
            if waiting {
                "Spotify’a bağlan"
            } else {
                "Monify’a hoş geldin"
            },
            28.,
            Bold,
            s.text,
        );
        u.center(
            row(141., 24.),
            if waiting {
                if self.restoring {
                    "Hesabınla güvenli bağlantı kuruluyor."
                } else {
                    "Spotify’da Monify’ın erişimini onayla."
                }
            } else {
                "Spotify Premium ile doğrudan bu Mac’te dinle."
            },
            13.3,
            Regular,
            s.muted,
        );
        if waiting && self.restoring {
            u.center(row(223., 42.), "Oturumun açılıyor…", 18., Bold, s.text);
        } else if waiting {
            let elapsed = self
                .login_started
                .map_or(Duration::ZERO, |start| start.elapsed());
            let left = spotify::LOGIN_SECS.saturating_sub(elapsed.as_secs());
            if self.prefs.reduce && left > 0 {
                let next_tick = Duration::from_secs(elapsed.as_secs() + 1);
                u.c.request_repaint_after(next_tick - elapsed);
            }
            let counter = rect(cx - 152., y + 169.5, 304., 65.);
            u.gradient(counter, 22., Color::white(0.135), Color::white(0.063));
            u.stroke(counter, 22., Color::white(0.15));
            u.center(
                counter,
                &format!("{:02}:{:02}", left / 60, left % 60),
                34.,
                Bold,
                s.accent,
            );
            u.center(
                row(255., 24.),
                "accounts.spotify.com",
                13.5,
                Regular,
                s.text,
            );
            u.center(
                row(282., 24.),
                "Onay bekleniyor · Kalan süre",
                13.3,
                Regular,
                s.muted,
            );
            for (k, (label, area, color)) in [
                (
                    "İptal",
                    rect(cx - 229., y + 322., 125., 56.),
                    Color::white(0.13),
                ),
                (
                    "Tarayıcıda aç",
                    rect(cx - 92., y + 322., 321., 56.),
                    Color::BLUE,
                ),
            ]
            .into_iter()
            .enumerate()
            {
                let q = u.hit(("login-action", k), area, false);
                u.fill(area, 28., color);
                if q.hovered {
                    u.fill(area, 28., Color::white(0.12))
                }
                u.center(area, label, 16., Bold, s.text);
                if q.clicked || (k == 0 && u.c.input.take_key(Key::Escape)) {
                    self.action(if k == 0 {
                        Action::Close
                    } else {
                        Action::Reopen
                    })
                }
            }
        } else {
            let retry = self.retry_restore;
            u.center(
                row(214., 33.),
                if retry {
                    "Kayıtlı oturum açılamadı"
                } else {
                    "Spotify erişimini bir kez onayla"
                },
                17.,
                Bold,
                s.text,
            );
            u.center(
                row(247., 26.),
                if self.login_error.is_empty() {
                    "Tarayıcıda onay verdikten sonra Monify oturumunu bu Mac’te saklar."
                } else {
                    &self.login_error
                },
                13.2,
                Regular,
                s.muted,
            );
            let secondary = if retry {
                let authorize = rect(cx - 17., y + 273., 205., 33.);
                if u.button(authorize, "Spotify ile giriş yap", false) {
                    self.sign_in(false);
                    u.c.request_repaint();
                }
                rect(cx - 188., y + 273., 159., 33.)
            } else {
                rect(cx - 76., y + 273., 152., 33.)
            };
            let alt = u.hit("local-only", secondary, false);
            u.fill(
                secondary,
                17.,
                Color::white(if alt.hovered { 0.2 } else { 0.13 }),
            );
            u.middle(secondary, "Yerel dosyalar", 13., s.text);
            if alt.clicked {
                self.prefs.guest = true;
                self.modified();
                self.enter(Page::Local);
                u.c.request_repaint()
            }
            let primary = row(350., 56.);
            let q = u.hit("login", primary, false);
            u.fill(
                primary,
                28.,
                if q.hovered {
                    Color::hex(0x309aff)
                } else {
                    Color::BLUE
                },
            );
            u.center(
                primary,
                if retry {
                    "Tekrar dene"
                } else {
                    "Spotify ile giriş yap"
                },
                16.,
                Bold,
                s.text,
            );
            if q.clicked || u.c.input.take_key(Key::Enter) {
                self.sign_in(retry);
                u.c.request_repaint()
            }
        }
    }
    fn sidebar(&mut self, u: &mut Canvas, r: Rect, compact: bool) {
        let s = u.skin;
        u.panel(r, self.prefs.lightweight_panels);
        let (x, y, w) = (r.left(), r.top(), r.width());
        let nav = [
            (Icon::Search, "Ara", Page::Browse),
            (
                Icon::Heart,
                "Beğenilenler",
                if self.logged {
                    Page::Spotify(Feed::Likes)
                } else {
                    Page::Favorites
                },
            ),
            (Icon::Clock, "Son dinlenenler", Page::Spotify(Feed::Recent)),
            (Icon::Folder, "Dosyalar", Page::Local),
            (Icon::Palette, "Temalar", Page::Themes),
            (Icon::Gear, "Ayarlar", Page::Settings),
        ];
        let step = if compact { 34.7 } else { 36.5 };
        for (i, (icon, label, dest)) in nav.into_iter().enumerate() {
            let row = rect(
                x + 7.5,
                if i == 5 {
                    r.bottom() - 44.
                } else {
                    y + 7.5 + i as f32 * step
                },
                w - 15.,
                36.5,
            );
            let active = self.page == dest
                || (i == 0
                    && matches!(self.page, Page::Spotify(Feed::Search(..) | Feed::Lookup(_))))
                || (i == 5 && self.page == Page::Fx);
            let q = u.hit(("nav", i), row, false);
            let selected = u.motion(("nav-selected", i), row, f32::from(active), Tuning::SNAP);
            let hover = u.motion(("nav-hover", i), row, f32::from(q.hovered), Tuning::SNAP);
            if selected > 0. || hover > 0. {
                u.fill(
                    row,
                    19.,
                    Color::white(0.07 * hover).lerp(s.accent.alpha(0.16), selected),
                )
            }
            let spot = if compact {
                row
            } else {
                rect(x + 13., row.top(), 31., row.height())
            };
            u.icon(
                spot,
                18.5,
                icon,
                if i == 1 {
                    Color::hex(0xff83ac)
                } else if active {
                    s.accent
                } else {
                    s.muted
                },
            );
            if !compact {
                u.text(
                    rect(x + 50., row.top(), w - 62., row.height()),
                    label,
                    14.,
                    Bold,
                    if active { s.text } else { s.muted },
                )
            }
            if q.clicked {
                if i == 0 {
                    self.focus_search = true;
                    self.query.clear()
                }
                self.go(dest.clone());
            }
        }
        let mut top = y + 199.;
        if !compact {
            u.fill(rect(x + 15., top, w - 30., 1.), 0., Color::white(0.1));
            top += 9.;
        } else {
            top -= 16.
        }
        let head = rect(x + 8., top, if compact { w - 16. } else { w - 108. }, 35.);
        let toggle = u.hit("compact", head, false);
        u.icon(
            if compact {
                head
            } else {
                rect(x + 13., top, 31., 35.)
            },
            19.,
            if toggle.hovered {
                if compact {
                    Icon::PanelOpen
                } else {
                    Icon::PanelClose
                }
            } else {
                Icon::Library
            },
            s.muted,
        );
        if toggle.clicked {
            self.prefs.compact = !compact;
            self.modified();
            u.c.request_repaint()
        }
        if !compact {
            u.text(
                rect(x + 50., top, w - 148., 35.),
                "Kitaplığın",
                14.,
                Bold,
                s.muted,
            );
            if u.tool(
                "library-find",
                rect(r.right() - 104., top + 3., 28., 29.),
                Icon::Search,
                self.list_filter.is_some(),
            ) {
                self.list_filter = if self.list_filter.is_some() {
                    None
                } else {
                    Some(String::new())
                };
                self.side_scroll.jump(0.);
            }
            if u.tool(
                "library-sort",
                rect(r.right() - 74., top + 3., 28., 29.),
                Icon::Sort,
                self.prefs.sort_library,
            ) {
                self.prefs.sort_library = !self.prefs.sort_library;
                self.modified();
            }
            if u.tool(
                "add-file",
                rect(r.right() - 43., top + 3., 28., 29.),
                Icon::Plus,
                false,
            ) {
                self.choose()
            }
            top += 42.;
            if let Some(q) = self.list_filter.as_mut() {
                let a = rect(x + 14., top, w - 28., 29.);
                u.fill(a, 14., Color::white(0.09));
                let edit = field(u.c, "search-lists", a, q, "Kitaplıkta ara");
                if edit.changed {
                    self.side_scroll.jump(0.)
                }
                if edit.focused && u.c.input.take_key(Key::Escape) {
                    self.list_filter = None
                }
            } else {
                let tag = if self.logged {
                    "Çalma listeleri"
                } else {
                    "Bu Mac"
                };
                let width = u.words(tag, 12.) + 28.;
                let a = rect(x + 15., top, width, 27.);
                let q = u.hit("show-lists", a, false);
                u.fill(a, 14., Color::white(if q.hovered { 0.17 } else { 0.105 }));
                u.middle(a, tag, 12., s.text);
                if q.clicked {
                    self.go(if self.logged {
                        Page::Spotify(Feed::Lists)
                    } else {
                        Page::Local
                    })
                }
            }
            top += 34.;
        } else {
            top += 47.
        }
        let clip = rect(x + 7., top, w - 14., r.bottom() - top - 49.);
        let list = self.sidebar_rows(compact);
        let stride = if compact { 52. } else { 44.25 };
        let total = list.len as f32 * stride;
        self.side_scroll.set_limit(total - clip.height());
        let offset = self.side_scroll.update(u, "library-scroll", clip);
        let old = u.clip;
        u.clip = clip;
        let old_mask = u.mask;
        if total > clip.height() {
            u.mask = u.c.painter(u.layer, clip).add_mask(
                clip,
                0.,
                false,
                rust_glass::paint::Feather {
                    top: offset.min(14.),
                    bottom: (total - clip.height() - offset).clamp(0., 23.),
                    ..Default::default()
                },
            );
        }
        for i in (offset / stride) as usize..list.len {
            let yy = top + i as f32 * stride - offset;
            if yy > clip.bottom() {
                break;
            }
            let a = rect(clip.left(), yy, clip.width(), stride);
            let q = u.hit(("library", i), a, false);
            let image = list.cover(self, i);
            let t = list.item(self, i);
            let on = matches!(&self.page,Page::Spotify(Feed::Collection(key)) if *key==t.source);
            if on || (q.hovered && !self.side_scroll.moving()) {
                u.fill(a, 10., Color::white(if on { 0.12 } else { 0.07 }))
            }
            let cover = if compact {
                rect(r.center().x - 22., yy + 4., 44., 44.)
            } else {
                rect(x + 15., yy + 5., 34.5, 34.5)
            };
            Self::paint_art(u, t, cover, image);
            if !compact {
                u.raw_text(
                    rect(x + 59., yy + 4., w - 74., 19.),
                    &t.title,
                    14.,
                    Bold,
                    s.text,
                );
                let detail = if self.logged {
                    format!(
                        "Çalma listesi · {}",
                        if self.profile.as_ref().is_some_and(|p| p.title == t.detail) {
                            "Sen"
                        } else {
                            &t.detail
                        }
                    )
                } else {
                    t.detail.clone()
                };
                u.text(
                    rect(x + 59., yy + 22., w - 74., 18.),
                    &detail,
                    12.,
                    Regular,
                    s.muted,
                )
            }
            if q.clicked {
                list.select(self, i)
            }
        }
        u.mask = old_mask;
        u.clip = old;
        if self.logged
            && offset + clip.height() + 100. > total
            && self
                .feeds
                .get(&Feed::Lists)
                .is_some_and(|f| f.more && !f.busy && f.error.is_empty())
        {
            self.feed(Feed::Lists, true)
        }
        u.fill(
            rect(r.right() + 4.5, r.center().y - 21., 3., 42.),
            1.5,
            Color::white(0.17),
        )
    }
    fn header(&mut self, u: &mut Canvas, x: f32, right: f32, y: f32) {
        let s = u.skin;
        u.glass(rect(x, y, 84., 42.), 21.);
        for (i, icon) in [Icon::ChevronLeft, Icon::ChevronRight]
            .into_iter()
            .enumerate()
        {
            let a = rect(x + i as f32 * 42., y, 42., 42.);
            let q = u.hit(("history", i), a, false);
            let enabled = if i == 0 {
                !self.history.is_empty()
            } else {
                !self.future.is_empty()
            };
            u.icon(
                a,
                18.,
                icon,
                if !enabled {
                    Color::white(0.22)
                } else if q.hovered {
                    s.text
                } else {
                    s.muted
                },
            );
            if q.clicked {
                self.back(i == 0)
            }
        }
        u.fill(rect(x + 41.5, y + 9., 1., 24.), 0.5, Color::white(0.08));
        let length = (right - x - 247.).min(501.);
        let area = rect((x + right - length + 50.) / 2., y, length, 42.);
        let home = rect(area.left() - 50., y, 42., 42.);
        u.glass(home, 21.);
        if self.page == Page::Home {
            u.fill(home, 21., s.accent.alpha(0.18))
        }
        if u.tool("home", home, Icon::Home, self.page == Page::Home) {
            self.go(Page::Home);
            self.scroll.jump(0.)
        }
        u.glass(area, 21.);
        let inner = area.shrink(3.5);
        u.fill(inner, 18., Color::white(0.115));
        let enter = u.c.input.key(Key::Enter);
        let was = self.editing_query;
        let edit = field(
            u.c,
            "catalog",
            inner,
            &mut self.query,
            "Şarkı, sanatçı, @kullanıcı veya bağlantı ara",
        );
        self.editing_query = edit.focused || self.focus_search;
        if u.c.input.modifiers.command && u.c.input.take_key(Key::Char('f')) {
            self.focus_search = true
        }
        if self.focus_search {
            u.c.set_focus(Some(edit.id));
            self.focus_search = false;
            u.c.request_repaint()
        }
        if edit.changed {
            self.query_at = Some(Instant::now() + Duration::from_millis(290))
        }
        let submitted = enter && (was || self.editing_query);
        if (edit.changed && self.query.trim().is_empty())
            || ((was || edit.focused) && u.c.input.take_key(Key::Escape))
        {
            self.query.clear();
            self.go(Page::Browse);
            self.query_at = None;
        } else if submitted || self.query_at.is_some_and(|t| Instant::now() >= t) {
            self.query_at = None;
            let term = self.query.trim().to_owned();
            if !term.is_empty() {
                let kind = match self.page {
                    Page::Spotify(Feed::Search(_, k)) => k,
                    _ => Kind::All,
                };
                let f = if term.starts_with('@') && !term.trim_start_matches('@').trim().is_empty()
                {
                    Feed::Search(term, Kind::People)
                } else if let Some(key) = spotify::link(&term) {
                    Feed::Lookup(key)
                } else {
                    Feed::Search(term, kind)
                };
                let target = Page::Spotify(f.clone());
                if target == self.page {
                    if submitted {
                        self.feed(f, false)
                    }
                } else if matches!(self.page, Page::Spotify(Feed::Search(..) | Feed::Lookup(_))) {
                    self.enter(target)
                } else {
                    self.go(target)
                }
            }
            if submitted {
                u.c.set_focus(None);
                self.editing_query = false
            }
            u.c.request_repaint()
        } else if let Some(at) = self.query_at {
            u.c.request_repaint_after(at.saturating_duration_since(Instant::now()))
        }
        let friends = rect(right - 94., y, 42., 42.);
        u.glass(friends, 21.);
        let q = u.hit("friends", friends, false);
        let col = if self.friends.open || q.hovered {
            s.accent
        } else {
            s.muted
        };
        u.icon(friends.translate(vec2(5., -1.)), 16., Icon::User, col);
        u.icon(friends.translate(vec2(-4., 1.)), 19., Icon::User, col);
        if q.clicked {
            self.friends.open = !self.friends.open;
            u.c.request_repaint()
        }
        let user = rect(right - 39., y + 3., 36., 36.);
        let q = u.hit("account", user, false);
        if let Some(t) = self.profile.clone()
            && let Some(pic) = self.cover(&t)
        {
            u.image(user, 18., pic)
        } else {
            u.fill(user, 18., Color::black(0.28));
            u.icon(user, 20., Icon::User, s.muted)
        }
        if q.hovered {
            u.stroke(user, 18., s.accent)
        }
        if q.clicked {
            self.go(Page::Settings)
        }
    }
    pub(super) fn art(&mut self, u: &mut Canvas, t: &Item, r: Rect) {
        if !r.intersects(&u.clip) {
            return;
        }
        Self::paint_art(u, t, r, self.cover(t));
    }
    pub(super) fn paint_art(u: &mut Canvas, t: &Item, r: Rect, image: Option<ImageId>) {
        let radius = if matches!(
            t.source,
            Source::Artist(_) | Source::User(_) | Source::Profile
        ) {
            r.width() / 2.
        } else if r.width() <= 60. {
            8.
        } else {
            u.skin.cover
        };
        if let Some(image) = image {
            u.image(r, radius, image)
        } else if let Source::User(id) = &t.source {
            // Do not substitute a playlist cover for an unavailable user photo.
            let hue = id
                .bytes()
                .fold(0u32, |h, c| h.wrapping_mul(31).wrapping_add(c as u32))
                % 360;
            let a = hue as f32 / 360.;
            u.gradient(
                r,
                radius,
                Color::from_hsv(a, 0.46, 0.58),
                Color::from_hsv((a + 0.085).fract(), 0.60, 0.23),
            );
            let initials: String = t
                .title
                .split_whitespace()
                .filter_map(|part| part.chars().next())
                .take(2)
                .collect();
            u.middle(r, &initials.to_uppercase(), r.width() * 0.32, u.skin.text);
        } else {
            u.gradient(r, radius, Color::hex(0x46405e), Color::hex(0x201e32));
            u.icon(
                r,
                r.width() * 0.41,
                if matches!(
                    t.source,
                    Source::Artist(_) | Source::User(_) | Source::Profile
                ) {
                    Icon::User
                } else {
                    Icon::Music
                },
                u.skin.text,
            )
        }
        u.stroke(r, radius, Color::white(0.075));
    }
    pub(super) fn shuffle(&mut self) {
        self.deck.shuffle = !self.deck.shuffle;
        if self.deck.online() {
            self.action(Action::Shuffle(self.deck.shuffle))
        }
    }
    pub(super) fn favorite(&self, t: &Item) -> bool {
        if let Source::File(p) = &t.source {
            self.prefs.favorites.contains(p)
        } else {
            self.saved.get(&t.source).copied().unwrap_or(false)
        }
    }
    pub(super) fn heart(&mut self, t: &Item) {
        let on = self.favorite(t);
        if let Source::File(p) = &t.source {
            self.library_cache.clear();
            if on {
                self.prefs.favorites.retain(|f| f != p)
            } else {
                self.prefs.favorites.push(p.clone())
            }
            self.modified()
        } else if self.library_access.needs_renewal(&t.source) {
            if t.playable() {
                self.go(Page::Devices);
            } else {
                self.return_after_consent = Some(t.clone());
                self.reauthorize = true;
                self.action(Action::Close);
            }
        } else if self.session.is_some() && self.pending_saves.insert(t.source.clone()) {
            self.action(Action::Saved(t.source.clone(), Some(!on)))
        }
    }
    fn transport(&mut self, u: &mut Canvas, r: Rect) {
        let s = u.skin;
        u.panel(r, self.prefs.lightweight_panels);
        u.fill(r, s.radius, Color::black(0.33));
        let (cx, cy) = (r.center().x, r.center().y);
        let cover = rect(r.left() + 13., cy - 27., 54., 54.);
        let compact = r.width() < 1040.;
        let extent = (r.width() * 0.275).min(375.);
        let x = cover.right() + 13.;
        let space = (cx - extent / 2. - x - 54.).min(184.);
        if let Some(t) = self.deck.current.clone() {
            self.art(u, &t, cover);
            if u.hit("current", cover, false).clicked {
                self.go(Page::Queue)
            }
            u.raw_text(rect(x, cy - 21., space, 22.), &t.title, 14., Bold, s.text);
            let mut offset = 0.;
            if t.explicit {
                badge(u, x, cy + 1.);
                offset = 23.
            }
            u.raw_text(
                rect(x + offset, cy, space - offset, 20.),
                &t.detail,
                12.,
                Regular,
                s.muted,
            );
            let heart = rect(x + space + 3., cy - 17., 34., 34.);
            let like = u.hit("favorite", heart, false);
            let saved = self.favorite(&t);
            let amount = u.motion(("heart", &t.source), heart, f32::from(saved), Tuning::PRESS);
            let pulse = if self.prefs.reduce {
                0.
            } else {
                (amount - f32::from(saved)).abs()
            };
            let color = if like.hovered { s.text } else { s.muted };
            u.icon(
                heart,
                17. + 5. * pulse,
                Icon::Heart,
                color.lerp(Color::hex(0xff83ac), amount.clamp(0., 1.)),
            );
            if like.clicked {
                self.heart(&t)
            }
        } else {
            u.note(cover, false);
            u.text(
                rect(x, cy - 20., space + 36., 21.),
                "Monify",
                14.,
                Bold,
                s.text,
            );
            let direction = if self.pending_play.is_some() {
                "Bağlanıyor…"
            } else if self.logged {
                "Spotify"
            } else {
                "Bu Mac"
            };
            u.text(
                rect(x, cy, space + 36., 20.),
                direction,
                12.,
                Regular,
                s.muted,
            );
        }
        let spot = |dx: f32| rect(cx + dx - 18., r.top() + 10., 36., 36.);
        if u.tool("shuffle", spot(-86.), Icon::Shuffle, self.deck.shuffle) {
            self.shuffle()
        }
        if u.tool("previous", spot(-45.), Icon::Backward, false) {
            self.skip(false)
        }
        if u.play_button("toggle", spot(0.), !self.deck.paused) {
            self.toggle()
        }
        if u.tool("next", spot(45.), Icon::Forward, false) {
            self.skip(true)
        }
        if u.tool(
            "repeat",
            spot(86.),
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
        let len = self.deck.current.as_ref().map_or(0, |t| t.duration);
        let position = self.deck.position().min(len);
        let rail = rect(cx - extent / 2. + 34., r.top() + 49., extent - 68., 22.);
        u.right(
            rect(rail.left() - 54., rail.top(), 44., 22.),
            &time(position),
            12.,
            s.muted,
        );
        u.text(
            rect(rail.right() + 10., rail.top(), 44., 22.),
            &time(len),
            12.,
            Regular,
            s.muted,
        );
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
        let step = if compact { 29. } else { 35. };
        let vl = if compact { 70. } else { 104. };
        let vr = rect(r.right() - 53. - vl, cy - 13., vl, 26.);
        let icon = |i: f32| rect(vr.left() - step * i - 1., cy - step / 2., step, step);
        if !compact
            && u.tool(
                "eq",
                icon(5.),
                Icon::Sliders,
                self.page == Page::Fx || self.monitor.is_some(),
            )
        {
            self.go(Page::Fx)
        }
        if u.tool(
            "queue",
            icon(4.),
            Icon::MusicQueue,
            self.page == Page::Queue,
        ) {
            self.go(Page::Queue)
        }
        if u.tool(
            "devices",
            icon(3.),
            Icon::Connect,
            self.page == Page::Devices || self.remote.is_some(),
        ) {
            self.go(Page::Devices)
        }
        if u.tool(
            "expand",
            icon(2.),
            if compact {
                Icon::Sliders
            } else {
                Icon::TrackDetails
            },
            compact && self.monitor.is_some(),
        ) {
            if compact {
                self.go(Page::Fx)
            } else if self.deck.current.as_ref().is_some_and(Item::file) {
                self.go(Page::Lyrics)
            } else if let Some(t) = self.deck.current.clone() {
                self.go(if t.file() {
                    Page::Local
                } else {
                    Page::Spotify(Feed::Lookup(t.source))
                })
            } else {
                self.go(Page::Local)
            }
        }
        let v = u.slider("volume", vr, self.prefs.level);
        let muted = self.prefs.level == 0.;
        let mute = u.tool(
            "mute",
            icon(1.),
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
        if u.tool(
            "more",
            rect(r.right() - 43., cy - 17., 34., 34.),
            Icon::Ellipsis,
            self.page == Page::Settings,
        ) {
            self.go(Page::Settings)
        }
    }
}
pub(super) fn badge(u: &mut Canvas, x: f32, y: f32) {
    let a = rect(x, y, 18., 17.);
    u.fill(a, 4., Color::white(0.28));
    u.middle(a, "E", 11.5, u.skin.text)
}
