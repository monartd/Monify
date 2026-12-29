use super::*;
use Weight::{Bold, Regular};
#[derive(Default)]
pub struct Panel {
    pub open: bool,
    name: String,
    pub latest: HashMap<String, Option<(String, u64)>>,
    refresh: Option<Instant>,
    scroll: Scroll,
}
pub fn valid(s: &str) -> bool {
    !s.is_empty() && s.len() <= 64 && s.chars().all(|c| c.is_alphanumeric() || "_- ".contains(c))
}
fn listen(c: &reqwest::blocking::Client, name: &str) -> Option<(String, u64)> {
    let mut url = reqwest::Url::parse("https://api.listenbrainz.org/1/user").ok()?;
    url.path_segments_mut().ok()?.push(name).push("listens");
    let r = c
        .get(url)
        .header("User-Agent", concat!("Monify/", env!("CARGO_PKG_VERSION")))
        .query(&[("count", 1)])
        .send()
        .ok()?
        .error_for_status()
        .ok()?;
    let json: serde_json::Value = serde_json::from_reader(r.take(262144)).ok()?;
    let last = &json["payload"]["listens"][0];
    let m = &last["track_metadata"];
    Some((
        format!(
            "{} · {}",
            m["track_name"].as_str()?,
            m["artist_name"].as_str()?
        ),
        last["listened_at"].as_u64()?,
    ))
}
impl Studio {
    pub fn activity(&mut self, u: &mut Canvas, r: Rect) {
        let s = u.skin;
        u.panel(r, self.prefs.lightweight_panels);
        let x = r.left() + 16.;
        let w = r.width() - 32.;
        let y = r.top() + 14.;
        u.text(
            rect(x, y, w - 32., 28.),
            "Arkadaş etkinliği",
            17.,
            Bold,
            s.text,
        );
        if u.tool(
            "close-friends",
            rect(x + w - 30., y, 30., 30.),
            Icon::Close,
            false,
        ) {
            self.friends.open = false;
            return;
        }
        u.text(
            rect(x, y + 33., w, 22.),
            "ListenBrainz · Herkese açık dinlemeler",
            11.5,
            Regular,
            s.muted,
        );
        let a = rect(x, y + 65., w - 40., 34.);
        u.fill(a, 17., Color::white(0.09));
        let enter = u.c.input.key(rust_glass::input::Key::Enter);
        let edit = ui::field(
            u.c,
            "friend-name",
            a,
            &mut self.friends.name,
            "ListenBrainz adı",
        );
        if u.tool(
            "add-friend",
            rect(a.right() + 5., a.top(), 34., 34.),
            Icon::Plus,
            true,
        ) || edit.focused && enter
        {
            let name = self.friends.name.trim().to_owned();
            if valid(&name) && self.prefs.friends.len() < 24 && !self.prefs.friends.contains(&name)
            {
                self.prefs.friends.push(name);
                self.friends.name.clear();
                self.friends.refresh = None;
                self.modified()
            } else {
                self.notice = Some("Geçerli ve yeni bir ListenBrainz kullanıcı adı gir.".into())
            }
        }
        let view = rect(x, y + 111., w, r.bottom() - y - 169.);
        let old = u.clip;
        u.clip = view;
        self.friends
            .scroll
            .set_limit(self.prefs.friends.len() as f32 * 64. - view.height());
        let offset = self.friends.scroll.update(u, "friend-scroll", view);
        let mut remove = None;
        for i in library::visible(view, view.top() - offset, 64., self.prefs.friends.len()) {
            let name = &self.prefs.friends[i];
            let top = view.top() + 64. * i as f32 - offset;
            let area = rect(x, top, w - 26., 60.);
            if !area.intersects(&view) {
                continue;
            }
            let avatar = rect(x, top + 10., 40., 40.);
            u.gradient(avatar, 20., s.accent.alpha(0.42), Color::black(0.42));
            u.center(
                avatar,
                &name[..name.chars().next().unwrap().len_utf8()].to_uppercase(),
                16.,
                Bold,
                s.text,
            );
            let mut title = name.clone();
            let mut sub = "Yükleniyor…".to_owned();
            if let Some(record) = self.friends.latest.get(name) {
                if let Some((song, stamp)) = record {
                    let mins = std::time::UNIX_EPOCH
                        .elapsed()
                        .unwrap_or_default()
                        .as_secs()
                        .saturating_sub(*stamp)
                        / 60;
                    title += &if mins < 60 {
                        format!(" · {mins} dk")
                    } else if mins < 1440 {
                        format!(" · {} sa", mins / 60)
                    } else {
                        format!(" · {} g", mins / 1440)
                    };
                    sub = song.clone();
                    if u.hit(("record", i), area, false).clicked {
                        self.go(Page::Spotify(Feed::Search(
                            song.replace(" · ", " "),
                            Kind::Song,
                        )))
                    }
                } else {
                    sub = "Dinleme bulunamadı".into()
                }
            }
            u.text(
                rect(x + 49., top + 7., w - 77., 23.),
                &title,
                14.,
                Bold,
                s.text,
            );
            u.text(
                rect(x + 49., top + 30., w - 77., 22.),
                &sub,
                12.,
                Regular,
                s.muted,
            );
            let del = rect(x + w - 25., top + 18., 25., 25.);
            u.icon(del, 13., Icon::Close, s.muted);
            if u.hit(("remove", i), del, false).clicked {
                remove = Some(i)
            }
        }
        u.clip = old;
        if let Some(i) = remove {
            let name = self.prefs.friends.remove(i);
            self.friends.latest.remove(&name);
            self.modified()
        }
        if u.button(rect(x, r.bottom() - 47., w, 32.), "Yenile", false) {
            self.friends.refresh = None
        }
        if !self.prefs.friends.is_empty()
            && self
                .friends
                .refresh
                .is_none_or(|t| !self.prefs.low && t.elapsed().as_secs() >= 300)
        {
            self.friends.refresh = Some(Instant::now());
            let names = self.prefs.friends.clone();
            let bus = self.bus.clone();
            thread::spawn(move || {
                let c = spotify::client().ok();
                for name in names {
                    let data = c.as_ref().and_then(|c| listen(c, &name));
                    bus.send(Event::Listen(name, data));
                    thread::sleep(Duration::from_millis(1050));
                }
            });
        }
        if !self.prefs.low {
            u.c.request_repaint_after(Duration::from_secs(60))
        }
    }
}
