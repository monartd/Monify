mod desktop;
mod equalizer;
mod friends;
mod keys;
mod lang;
mod library;
mod lyrics;
mod mac;
mod model;
mod preferences;
mod preview;
mod spotify;
mod style;
mod ui;

use model::*;
use rust_glass::prelude::*;
use spotify::Action;
use std::{
    collections::{HashMap, HashSet},
    io::Read,
    path::{Path, PathBuf},
    sync::mpsc::{self, Receiver, SyncSender},
    thread,
    time::{Duration, Instant},
};
use style::{Canvas, Skin};

#[derive(PartialEq, Eq, Clone, Debug)]
enum Page {
    Home,
    Browse,
    Devices,
    Spotify(Feed),
    Local,
    Favorites,
    Queue,
    Fx,
    Themes,
    Settings,
    Languages,
    Lyrics,
}
#[derive(Default)]
struct Results {
    items: Vec<Item>,
    offset: usize,
    more: bool,
    busy: bool,
    error: String,
}
struct Studio {
    prefs: Prefs,
    deck: Deck,
    page: Page,
    history: Vec<Page>,
    future: Vec<Page>,
    scroll: f32,
    side_scroll: f32,
    local: Vec<Item>,
    feeds: HashMap<Feed, Results>,
    names: HashMap<Source, Item>,
    query: String,
    focus_search: bool,
    editing_query: bool,
    session: Option<spotify::Handle>,
    logged: bool,
    ready: bool,
    restoring: bool,
    login_started: Option<Instant>,
    login_error: String,
    device_id: Option<String>,
    remote: Option<Device>,
    desktop: desktop::Desktop,
    devices: Vec<Device>,
    next_sync: Option<Instant>,
    starting: Option<Instant>,
    player_error: Option<String>,
    pending_play: Option<usize>,
    profile: Option<Item>,
    saved: HashMap<Source, bool>,
    query_at: Option<Instant>,
    list_filter: Option<String>,
    sort: usize,
    home_tab: usize,
    background: Option<((usize, Option<(u32, u32)>), bool, ImageId)>,
    colors: HashMap<Source, (u32, u32)>,
    sizes: HashMap<Source, usize>,
    friends: friends::Panel,
    capture: Option<usize>,
    outputs: Vec<(String, String)>,
    lyrics: lyrics::Lyrics,
    band: usize,
    bus: Bus,
    events: Receiver<Event>,
    covers: HashMap<Source, Option<ImageId>>,
    images: Option<SyncSender<Item>>,

    save_at: Option<Instant>,
    spectrum: rustify_audio::Spectrum,
    levels: [f32; 40],
    pending_local: Option<(Item, usize, Instant)>,
    notice: Option<String>,
}
fn load_files(bus: Bus, paths: Vec<PathBuf>) {
    thread::spawn(move || {
        let mut entries = Vec::new();
        for path in paths {
            if path.is_dir() {
                if let Ok(iter) = path.read_dir() {
                    entries.extend(iter.flatten().map(|p| p.path()).filter(|p| p.is_file()))
                }
            } else {
                entries.push(path)
            }
        }
        let items = entries.into_iter().filter_map(Item::local).collect();
        bus.send(Event::Local(items));
    });
}
fn image_worker(bus: Bus) -> SyncSender<Item> {
    let (tx, rx) = mpsc::sync_channel::<Item>(48);
    thread::spawn(move || {
        let c = spotify::client().ok();
        while let Ok(item) = rx.recv() {
            let read = || -> Option<image::RgbaImage> {
                let bytes = if let Source::File(p) = &item.source {
                    rustify_audio::local::probe_embedded_cover(p)?
                } else {
                    if !spotify::art_url(&item.art) {
                        return None;
                    }
                    let mut data = vec![];
                    c.as_ref()?
                        .get(&item.art)
                        .send()
                        .ok()?
                        .error_for_status()
                        .ok()?
                        .take(6_000_001)
                        .read_to_end(&mut data)
                        .ok()?;
                    data
                };
                if bytes.len() > 6_000_000 {
                    return None;
                }
                let mut dec = image::ImageReader::new(std::io::Cursor::new(bytes))
                    .with_guessed_format()
                    .ok()?;
                let mut lim = image::Limits::default();
                lim.max_image_width = Some(4096);
                lim.max_image_height = Some(4096);
                lim.max_alloc = Some(64 * 1024 * 1024);
                dec.limits(lim);
                Some(dec.decode().ok()?.thumbnail(360, 360).to_rgba8())
            };
            let cover = read();
            bus.send(Event::Cover(item.source, cover));
        }
    });
    tx
}
impl Studio {
    fn new(prefs: Prefs) -> Self {
        let (tx, events) = mpsc::channel();
        Self {
            deck: Deck::new(&prefs),
            prefs,
            page: Page::Home,
            history: vec![],
            future: vec![],
            scroll: 0.,
            side_scroll: 0.,
            local: vec![],
            feeds: HashMap::new(),
            names: HashMap::new(),
            query: String::new(),
            focus_search: false,
            editing_query: false,
            session: None,
            logged: false,
            ready: false,
            restoring: false,
            login_started: None,
            login_error: String::new(),
            device_id: None,
            remote: None,
            desktop: Default::default(),
            devices: vec![],
            next_sync: None,
            starting: None,
            player_error: None,
            pending_play: None,
            profile: None,
            saved: HashMap::new(),
            query_at: None,
            list_filter: None,
            sort: 0,
            home_tab: 0,
            background: None,
            colors: Default::default(),
            sizes: Default::default(),
            friends: Default::default(),
            capture: None,
            outputs: vec![],
            lyrics: Default::default(),
            band: 1,
            bus: Bus(tx, None),
            events,
            covers: HashMap::new(),
            images: None,

            save_at: None,
            spectrum: Default::default(),
            levels: [0.; 40],
            pending_local: None,
            notice: None,
        }
    }
    fn modified(&mut self) {
        if self.bus.1.is_some() {
            self.save_at = Some(Instant::now() + Duration::from_millis(400))
        }
    }
    fn sign_in(&mut self, restore: bool) {
        if self.session.is_some() {
            return;
        }
        self.restoring = restore;
        self.login_started = (!restore).then(Instant::now);
        self.prefs.guest = false;
        self.login_error.clear();
        self.session = Some(spotify::connect(self.bus.clone(), restore));
    }
    fn start_player(&mut self) {
        self.ready = false;
        self.device_id = None;
        self.player_error = None;
        self.starting = Some(Instant::now());
        if self.bus.1.is_some() {
            mac::start(self.bus.clone(), self.prefs.level)
        }
    }
    fn choose_device(&mut self, d: Option<Device>) {
        self.desktop.finding = None;
        self.desktop.retry = None;
        self.desktop.awaiting = None;
        self.desktop.preferred = false;
        self.player_error = None;
        self.remote = d;
        self.next_sync = None;
        if let Some(remote) = &self.remote {
            self.action(Action::Target(remote.id.clone()));
            self.ready = true;
            self.next_sync = Some(Instant::now())
        } else if let Some(key) = &self.device_id {
            self.action(Action::Target(key.clone()));
            self.ready = true;
        } else {
            self.start_player()
        }
        if self.ready
            && let Some(i) = self.pending_play.take()
        {
            self.play(i)
        }
    }
    fn sdk(&mut self, v: serde_json::Value) {
        if !self.logged {
            return;
        }
        match v["type"].as_str().unwrap_or_default() {
            "ready" => {
                let Some(key) = v["device_id"].as_str().filter(|k| !k.is_empty()) else {
                    return;
                };
                self.device_id = Some(key.into());
                self.starting = None;
                self.player_error = None;
                if self.remote.is_none() && !self.desktop.preferred {
                    self.choose_device(None)
                }
            }
            "state" if self.remote.is_none() && !self.desktop.preferred => {
                if let Some(t) = spotify::parse(&v) {
                    self.deck.shuffle = v["shuffle"].as_bool().unwrap_or(false);
                    self.deck.repeat = v["repeat"].as_u64().unwrap_or(0) as usize % 3;
                    self.bus.send(Event::Playing(
                        t,
                        v["paused"].as_bool().unwrap_or(true),
                        v["position"].as_u64().unwrap_or(0),
                    ))
                }
            }
            "empty" if self.remote.is_none() && !self.desktop.preferred => {
                if self.deck.online() {
                    self.deck.stop()
                }
            }
            "playback_error" | "autoplay_failed"
                if self.remote.is_none() && !self.desktop.preferred =>
            {
                self.deck.paused = true;
                self.desktop.awaiting = None;
                self.notice = Some("Spotify bu parçayı başlatamadı.".into())
            }
            error @ ("initialization_error"
            | "authentication_error"
            | "account_error"
            | "closed"
            | "timeout") => {
                let msg = match error {
                    "account_error" => {
                        "Spotify bu hesapta çalmaya izin vermedi. Premium gerekiyor."
                    }
                    "authentication_error" => "Oynatıcı Spotify oturumunu doğrulayamadı.",
                    "closed" => "Bu Mac’in oynatıcı bağlantısı kesildi.",
                    _ => "Spotify bu Mac’teki oynatıcıyı başlatamadı.",
                };
                self.device_id = None;
                self.starting = None;
                if self.remote.is_some() || self.desktop.preferred {
                    return;
                }
                self.player_error = Some(msg.into());
                if self.remote.is_none() {
                    self.ready = false;

                    if self.deck.online() {
                        self.deck.stop()
                    }
                    if self.pending_play.is_some() {
                        self.go(Page::Devices)
                    }
                }
            }
            _ => (),
        }
    }
    fn action(&mut self, a: Action) {
        if self.remote.is_some()
            && matches!(
                a,
                Action::Play(_)
                    | Action::Pause
                    | Action::Resume
                    | Action::Next
                    | Action::Previous
                    | Action::Seek(_)
                    | Action::Shuffle(_)
                    | Action::Repeat(_)
            )
        {
            self.next_sync = Some(Instant::now() + Duration::from_millis(500));
        }
        if !self.session.as_ref().is_some_and(|s| s.send(a).is_ok()) {
            self.notice = Some("Önce Spotify hesabını bağla.".into())
        }
    }
    fn feed(&mut self, f: Feed, load_more: bool) {
        if !self.logged {
            return;
        }
        if self.feeds.len() >= 36
            && !self.feeds.contains_key(&f)
            && let Some(remove) = self.feeds.iter().find_map(|(f, p)| {
                (!p.busy && matches!(f, Feed::Search(..) | Feed::Collection(_) | Feed::Lookup(_)))
                    .then_some(f.clone())
            })
        {
            self.feeds.remove(&remove);
        }
        let data = self.feeds.entry(f.clone()).or_default();
        if data.busy || (load_more && !data.more) {
            return;
        }
        let offset = if load_more { data.offset } else { 0 };
        if !load_more {
            *data = Results::default()
        }
        data.busy = true;
        data.error.clear();
        self.action(Action::Read(f, offset));
    }
    fn enter(&mut self, p: Page) {
        self.capture = None;
        self.query_at = None;
        self.sort = 0;
        if let Page::Spotify(Feed::Search(term, ..)) = &p {
            self.query.clone_from(term);
        } else if !matches!(p, Page::Spotify(Feed::Lookup(_))) {
            self.query.clear()
        }
        if p == Page::Devices && self.logged {
            self.action(Action::Devices)
        }
        if let Page::Spotify(Feed::Collection(source)) = &p
            && self.logged
            && !self.saved.contains_key(source)
        {
            self.action(Action::Saved(source.clone(), None));
        }
        self.page = p.clone();
        self.scroll = 0.;
        if let Page::Spotify(f) = p
            && (!self.feeds.contains_key(&f) || f == Feed::Recent)
        {
            self.feed(f, false)
        }
    }
    fn go(&mut self, p: Page) {
        if self.page == p {
            return;
        }
        if self.history.len() >= 60 {
            self.history.remove(0);
        }
        self.history.push(self.page.clone());
        self.future.clear();
        self.enter(p)
    }
    fn back(&mut self, previous: bool) {
        if previous {
            if let Some(p) = self.history.pop() {
                self.future.push(self.page.clone());
                self.enter(p)
            }
        } else if let Some(p) = self.future.pop() {
            self.history.push(self.page.clone());
            self.enter(p)
        }
    }
    fn choose(&mut self) {
        if let Some(paths) = rfd::FileDialog::new()
            .add_filter("Ses", &["wav", "mp3", "flac", "ogg", "m4a", "aac"])
            .pick_files()
        {
            load_files(self.bus.clone(), paths);
            self.go(Page::Local)
        }
    }
    fn cover(&mut self, t: &Item) -> Option<ImageId> {
        if let Some(img) = self.covers.get(&t.source) {
            return *img;
        }
        if (t.file() || !t.art.is_empty())
            && self
                .images
                .as_ref()
                .is_some_and(|q| q.try_send(t.clone()).is_ok())
        {
            self.covers.insert(t.source.clone(), None);
        }
        None
    }
    fn play(&mut self, idx: usize) {
        let Some(t) = self.deck.queue.get(idx).cloned() else {
            return;
        };
        if !t.available {
            self.notice = Some("Spotify bu içeriği hesabında çalmaya izin vermiyor.".into());
            return;
        }
        self.pending_play = None;
        self.desktop.awaiting = None;
        if t.file() {
            self.desktop.finding = None;
            self.desktop.retry = None;
            if self.deck.online() && !self.deck.paused {
                self.action(Action::Pause);
                self.pending_local = Some((t, idx, Instant::now()));
                return;
            }
            if let Err(e) = self.deck.start(t, &self.prefs) {
                self.notice = Some(format!("Dosya çalınamadı. {e}"));
                return;
            }
        } else {
            if self.desktop.preferred && self.remote.is_none() {
                self.pending_play = Some(idx);
                self.find_desktop();
                return;
            }
            if !self.ready {
                self.pending_play = Some(idx);
                if self.starting.is_some() {
                    self.notice = Some("Bu Mac’te Spotify oynatıcısı başlatılıyor…".into())
                } else {
                    self.go(Page::Devices)
                }
                return;
            }
            let ids = self.deck.queue[idx..]
                .iter()
                .filter(|t| t.playable() && t.available)
                .filter_map(|t| t.source.uri())
                .take(100)
                .collect();
            if !self.deck.online() {
                self.deck.stop()
            }
            self.desktop.awaiting = Some((t.source.clone(), Instant::now()));
            self.action(Action::Play(ids));
        }
        self.deck.pos = idx;
        if let Some(w) = &self.bus.1 {
            w.wake()
        }
    }
    fn select(&mut self, item: Item, list: &[Item]) {
        if !item.available && item.playable() {
            self.notice = Some("Bu içerik hesabında çalınamıyor.".into());
            return;
        }
        match item.source {
            Source::User(_) => {
                if let Some(url) = item.link() {
                    spotify::open(&url);
                }
            }
            Source::File(_) | Source::Track(_) | Source::Episode(_) | Source::Chapter(_) => {
                self.deck.queue = list
                    .iter()
                    .filter(|t| t.playable() && t.file() == item.file())
                    .cloned()
                    .collect();
                if let Some(i) = self.deck.queue.iter().position(|t| t.source == item.source) {
                    self.play(i)
                }
            }
            _ => {
                self.names.insert(item.source.clone(), item.clone());
                self.go(Page::Spotify(Feed::Collection(item.source)))
            }
        }
    }
    fn toggle(&mut self) {
        if self.deck.online() {
            if !self.deck.paused {
                self.desktop.awaiting = None;
            }
            self.action(if self.deck.paused {
                Action::Resume
            } else {
                Action::Pause
            })
        } else if let Some(p) = &self.deck.player {
            self.deck.paused = !p.toggle_pause()
        } else if !self.deck.queue.is_empty() {
            self.play(self.deck.pos)
        } else if let Some(t) = self.local.first().cloned() {
            self.deck.queue = self.local.clone();
            self.select(t, &self.local.clone())
        } else if self.logged {
            self.go(Page::Spotify(Feed::Likes))
        } else {
            self.choose()
        }
    }
    fn next_index(&self, next: bool, auto: bool) -> Option<usize> {
        if next
            && self.prefs.smart
            && self.deck.shuffle
            && !(auto && self.deck.repeat == 2)
            && let Some(current) = self.deck.queue.get(self.deck.pos)
        {
            let ids = self
                .deck
                .queue
                .iter()
                .enumerate()
                .filter(|(_, t)| t.detail != current.detail)
                .map(|(i, _)| i)
                .collect::<Vec<_>>();
            if !ids.is_empty() {
                return Some(ids[rand::random_range(0..ids.len())]);
            }
        }
        self.deck.adjacent(next, auto)
    }
    fn skip(&mut self, next: bool) {
        if self.deck.online() {
            self.action(if next { Action::Next } else { Action::Previous })
        } else if let Some(idx) = self.next_index(next, false) {
            self.play(idx)
        }
    }
    fn events(&mut self, ctx: &mut Context) {
        if self
            .starting
            .is_some_and(|t| t.elapsed() > Duration::from_secs(18))
        {
            self.sdk(serde_json::json!({"type":"timeout"}))
        } else if self.starting.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500))
        }
        self.watch_desktop(ctx);
        if let Some(then) = self.next_sync {
            if then <= Instant::now() {
                self.action(Action::State);
                self.next_sync = Some(
                    Instant::now()
                        + Duration::from_secs(if self.desktop.awaiting.is_some() {
                            2
                        } else if self.deck.paused {
                            15
                        } else {
                            5
                        }),
                );
            }
            if let Some(at) = self.next_sync {
                ctx.request_repaint_after(at.saturating_duration_since(Instant::now()))
            }
        }
        while let Ok(ev) = self.events.try_recv() {
            match ev {
                Event::Media(n) => {
                    if self.prefs.media {
                        match n {
                            0 => self.toggle(),
                            1 => self.skip(false),
                            2 => self.skip(true),
                            _ => (),
                        }
                    }
                }
                Event::Listen(name, song) => {
                    if self.prefs.friends.contains(&name) {
                        self.friends.latest.insert(name, song);
                    }
                }
                Event::Local(items) => {
                    if items.is_empty() {
                        self.notice = Some("Okunabilir ses dosyası bulunamadı.".into())
                    }
                    let mut seen: HashSet<_> =
                        self.local.iter().map(|x| x.source.clone()).collect();
                    for t in items {
                        if seen.insert(t.source.clone()) {
                            if let Source::File(path) = &t.source
                                && !self.prefs.files.contains(path)
                            {
                                self.prefs.files.push(path.clone());
                                self.modified()
                            }
                            self.local.push(t);
                        }
                    }
                }
                Event::Error(e) => self.notice = Some(e),
                Event::LoginFailed(e) => {
                    self.login_error.clone_from(&e);
                    self.notice = Some(e)
                }
                Event::Profile(t) => self.profile = Some(t),
                Event::RequestToken(request) => {
                    if self.logged {
                        self.action(Action::Token(request))
                    }
                }
                Event::SdkToken(request, access) => {
                    if self.logged && self.bus.1.is_some() {
                        mac::respond(request, access)
                    }
                }
                Event::Sdk(v) => self.sdk(v),
                Event::Desktop(names, ok) => {
                    if self.desktop.finding.is_some() {
                        self.desktop.names = names;
                        if ok {
                            self.action(Action::Devices)
                        } else {
                            self.desktop_failed("Spotify masaüstü açılamadı. Bir oynatıcı seç.")
                        }
                    }
                }
                Event::PlaybackFailed(e) => {
                    self.desktop.awaiting = None;
                    self.notice = Some(e);
                    if self.remote.is_some() {
                        self.go(Page::Devices)
                    }
                }
                Event::Devices(d) => self.device_list(d),
                Event::Remote(v) => {
                    if self.remote.is_none() {
                        continue;
                    }
                    if self.desktop.awaiting.is_some() && (v.is_null() || v["is_playing"] != true) {
                        continue;
                    }
                    if let Some(t) = spotify::parse(&v) {
                        self.deck.shuffle = v["shuffle_state"] == true;
                        self.deck.repeat = match v["repeat_state"].as_str() {
                            Some("context") => 1,
                            Some("track") => 2,
                            _ => 0,
                        };
                        self.bus.send(Event::Playing(
                            t,
                            v["is_playing"] != true,
                            v["progress_ms"].as_u64().unwrap_or(0),
                        ))
                    } else if self.deck.online() {
                        self.deck.stop()
                    }
                }
                Event::Saved(s, on, changed) => {
                    self.saved.insert(s.clone(), on);
                    if changed {
                        if matches!(s, Source::Track(_)) {
                            self.feed(Feed::Likes, false)
                        }
                        if matches!(s, Source::Playlist(_)) {
                            self.feed(Feed::Lists, false)
                        }
                    }
                }
                Event::Failed(f, e) => {
                    let page = self.feeds.entry(f).or_default();
                    page.busy = false;
                    page.error = e.clone();
                }
                Event::Data(f, offset, mut items, more) => {
                    if !self.logged {
                        continue;
                    }
                    if let Feed::Lookup(_) = &f
                        && self.page == Page::Spotify(f.clone())
                        && let Some(t) = items
                            .first()
                            .filter(|t| !t.playable() && !matches!(t.source, Source::User(_)))
                            .cloned()
                    {
                        self.select(t, &[]);
                    }
                    if f == Feed::Likes {
                        for t in &items {
                            self.saved.insert(t.source.clone(), true);
                        }
                    }
                    if let Feed::Collection(key) = &f
                        && let Some(parent) = self.names.get(key)
                    {
                        for i in &mut items {
                            if i.album.is_empty()
                                && matches!(
                                    key,
                                    Source::Album(_) | Source::Show(_) | Source::Book(_)
                                )
                            {
                                i.album.clone_from(&parent.title)
                            }
                            if i.detail.is_empty() {
                                i.detail.clone_from(&parent.detail)
                            }
                            if i.art.is_empty() {
                                i.art.clone_from(&parent.art)
                            }
                        }
                    }
                    if let Feed::Search(q, Kind::People) = &f {
                        let term = q.to_lowercase();
                        for list in self.items(&Feed::Lists) {
                            if (list.detail.to_lowercase().contains(&term)
                                || list.album.to_lowercase().contains(&term))
                                && let Some(owner) = spotify::user(&list.album, &list.detail)
                            {
                                items.push(owner)
                            }
                        }
                        let mut seen: HashSet<_> =
                            self.items(&f).into_iter().map(|t| t.source).collect();
                        items.retain(|t| seen.insert(t.source.clone()));
                    }
                    let page = self.feeds.entry(f).or_default();
                    page.offset = offset;
                    page.more = more;
                    page.busy = false;
                    page.items.extend(items);
                }
                Event::SignedIn => {
                    if self.login_started.take().is_some() && self.bus.1.is_some() {
                        mac::activate()
                    }

                    self.logged = true;
                    self.login_error.clear();
                    self.restoring = false;
                    self.prefs.guest = false;
                    self.modified();
                    self.desktop.preferred = self.bus.1.is_some() && desktop::Desktop::installed();
                    if !self.desktop.preferred {
                        self.start_player();
                    }
                    self.action(Action::Profile);
                    self.feed(Feed::Recent, false);
                    self.feed(Feed::Top, false);
                    self.feed(Feed::Lists, false);
                    self.feed(Feed::New, false);
                    if let Page::Spotify(f) = self.page.clone() {
                        self.feed(f, false)
                    }
                }
                Event::SignedOut => {
                    self.login_started = None;
                    if self.logged && self.bus.1.is_some() {
                        mac::stop()
                    }
                    self.restoring = false;
                    self.device_id = None;
                    self.remote = None;
                    self.desktop = Default::default();
                    self.devices.clear();
                    self.starting = None;
                    self.next_sync = None;
                    self.pending_play = None;
                    self.player_error = None;
                    self.saved.clear();
                    self.profile = None;
                    self.home_tab = 0;
                    self.logged = false;
                    self.ready = false;
                    self.session = None;
                    self.feeds.clear();
                    self.names.clear();
                    self.query.clear();
                    self.future.clear();
                    self.history.clear();
                    self.colors.retain(|s, _| matches!(s, Source::File(_)));
                    self.sizes.retain(|s, _| matches!(s, Source::File(_)));
                    self.covers.retain(|s, v| {
                        if matches!(s, Source::File(_)) {
                            true
                        } else {
                            if let Some(i) = v {
                                ctx.remove_image(*i)
                            }
                            false
                        }
                    });
                    if self.deck.online() {
                        self.deck.stop()
                    }
                    self.deck.queue.retain(Item::file);
                    self.pending_local = None;
                    if !self.prefs.guest {
                        self.enter(Page::Home)
                    }
                }
                Event::Playing(t, paused, progress) => {
                    if !self.logged || (!self.deck.online() && self.deck.player.is_some() && paused)
                    {
                        continue;
                    }
                    if let Some((source, _)) = &self.desktop.awaiting {
                        if *source != t.source {
                            continue;
                        }
                        if !paused && progress > 0 {
                            self.desktop.awaiting = None;
                        }
                    }
                    if let Some(i) = self.deck.queue.iter().position(|x| x.source == t.source) {
                        self.deck.pos = i
                    }
                    if !self.saved.contains_key(&t.source)
                        && self
                            .deck
                            .current
                            .as_ref()
                            .is_none_or(|old| old.source != t.source)
                    {
                        self.action(Action::Saved(t.source.clone(), None))
                    }
                    self.deck.remote_clock =
                        self.remote.is_some() && self.desktop.awaiting.is_none();
                    self.deck.player = None;
                    self.deck.current = Some(t);
                    self.deck.paused = paused;
                    self.deck.progress = progress;
                    self.deck.stamp = Instant::now();
                    if paused && let Some((_, idx, _)) = self.pending_local.take() {
                        self.play(idx)
                    }
                }
                Event::Cover(key, img) => {
                    if !self.covers.contains_key(&key) {
                        continue;
                    }
                    if let Some(i) = img {
                        self.colors.insert(key.clone(), style::colors(&i));
                        self.sizes.insert(key.clone(), i.len());
                        while self.sizes.values().sum::<usize>()
                            > (128usize << self.prefs.cache) * 1024 * 1024
                            && self.sizes.len() > 1
                        {
                            let remove = self
                                .sizes
                                .keys()
                                .find(|s| {
                                    **s != key
                                        && !self
                                            .deck
                                            .current
                                            .as_ref()
                                            .is_some_and(|t| t.source == **s)
                                })
                                .cloned();
                            if remove.is_none() {
                                break;
                            }
                            if let Some(ref k) = remove {
                                self.sizes.remove(k);
                                self.colors.remove(k);
                            }
                            if let Some(k) = remove
                                && let Some(Some(id)) = self.covers.remove(&k)
                            {
                                ctx.remove_image(id)
                            }
                        }
                        let image = ctx.add_image(i.width(), i.height(), i.into_raw());
                        self.covers.insert(key, Some(image));
                    }
                }
            }
        }
        if self.bus.1.is_none() && (self.session.is_some() || self.images.is_some()) {
            ctx.request_repaint_after(Duration::from_millis(250))
        }
        if let Some((_, _, stamp)) = &self.pending_local {
            if stamp.elapsed() > Duration::from_secs(6) {
                self.pending_local = None;
                self.notice = Some("Spotify duraklatma isteğini henüz onaylamadı.".into())
            } else {
                ctx.request_repaint_after(Duration::from_millis(500))
            }
        }
        if let Some(p) = &self.deck.player {
            if p.is_lost() || p.stream_error().is_some() {
                self.notice = Some(
                    p.stream_error()
                        .unwrap_or_else(|| "Ses aygıtı bağlantısı kesildi.".into()),
                );
                self.deck.stop()
            } else if p.is_finished() {
                self.deck.stop();
                if self.prefs.auto_next
                    && let Some(i) = self.next_index(true, true)
                {
                    self.play(i)
                } else {
                    self.deck.pos = 0
                }
            }
        }
        if !self.deck.paused {
            ctx.request_repaint_after(Duration::from_millis(
                if self.page == Page::Fx && !self.prefs.reduce && !self.deck.online() {
                    60
                } else {
                    250
                },
            ))
        }
        if let Some(t) = self.save_at {
            if let Some(d) = t.checked_duration_since(Instant::now()) {
                ctx.request_repaint_after(d)
            } else {
                self.save_at = None;
                if self.prefs.save().is_err() {
                    self.notice = Some("Ayarlar kaydedilemedi.".into())
                }
            }
        }
        if self.desktop.awaiting.is_some() || self.desktop.finding.is_some() {
            ctx.request_repaint_after(Duration::from_millis(400))
        }
        if let Some(s) = self.notice.take() {
            ctx.toast(None, s)
        }
    }
}
impl Drop for Studio {
    fn drop(&mut self) {
        if self.logged && self.bus.1.is_some() {
            mac::stop()
        }
        if let Some(s) = &self.session {
            let _ = s.send(Action::Close);
        }
        if self.save_at.is_some() {
            let _ = self.prefs.save();
        }
    }
}
impl App for Studio {
    fn zoom(&self) -> f32 {
        [0.88, 1., 1.13][self.prefs.size]
    }
    fn close_requested(&mut self, _: &mut Context) -> bool {
        if self.prefs.minimize {
            mac::window(1);
            false
        } else {
            true
        }
    }
    fn window_created(&mut self, window: &rust_glass::winit::window::Window) {
        mac::title(window)
    }
    fn woken(&mut self, ctx: &mut Context) {
        self.events(ctx);
        ctx.request_repaint()
    }

    fn setup(&mut self, ctx: &mut Context) {
        if self.prefs.guest {
            self.page = Page::Local;
        }
        self.prefs.network();
        self.bus.1 = ctx.waker();
        if self.bus.1.is_some() {
            mac::media(self.bus.clone());
            self.images = Some(image_worker(self.bus.clone()));
            if !self.prefs.guest {
                self.sign_in(true)
            }
            if !self.prefs.files.is_empty() {
                load_files(self.bus.clone(), self.prefs.files.clone())
            }
        }
    }
    fn file_dropped(&mut self, _: &mut Context, p: &Path) {
        if !self.logged {
            self.prefs.guest = true;
            self.modified()
        }
        load_files(self.bus.clone(), vec![p.to_owned()]);
        self.go(Page::Local)
    }
    fn update(&mut self, ctx: &mut Context, _: &FrameInfo) {
        self.events(ctx);
        lang::set(self.prefs.lang);
        let font = FONTS[self.prefs.font];
        if ctx.text.sans != font {
            ctx.text.sans = font.into();
            ctx.text.title = font.into();
        }
        let mut skin = Skin::new(self.prefs.flat, self.prefs.palette).custom(self.prefs.glass);
        let scale = [0.84, 1., 1.19][self.prefs.density];
        skin.row *= scale;
        skin.width *= scale;
        skin.space *= scale;
        let art = self
            .deck
            .current
            .as_ref()
            .filter(|_| self.prefs.ambient)
            .and_then(|t| self.colors.get(&t.source))
            .copied();
        if let Some((top, bottom)) = art {
            skin.top = Color::hex(top);
            skin.bottom = Color::hex(bottom);
        }
        let key = (self.prefs.palette, art);
        ctx.theme.dark = true;
        ctx.theme.accent = skin.accent;
        ctx.theme.flat = skin.flat.then_some(Color::hex(0x252527));
        ctx.clear_color = skin.bottom;
        let full = ctx.screen;
        let login = !self.logged && !self.prefs.guest;
        if skin.flat && !login && art.is_none() {
            ctx.clear_color = skin.bottom
        } else {
            if self
                .background
                .is_none_or(|(palette, gate, _)| palette != key || gate != login)
            {
                if let Some((_, _, old)) = self.background.take() {
                    ctx.remove_image(old)
                }
                self.background = Some((key, login, style::backdrop(ctx, skin, login)));
            }
            let image = self.background.unwrap().2;
            ctx.background()
                .image(full, 0., image, rect(0., 0., 1., 1.), Color::WHITE)
        }
        let layer = ctx.layer(Id::new("studio"), Order::Content);
        self.draw(&mut Canvas {
            c: ctx,
            skin,
            layer,
            clip: full,
            mask: 0,
        })
    }
}
fn main() -> Result<(), String> {
    let arg = std::env::args().nth(1);
    if arg.as_deref() == Some("--preview") {
        return preview::render();
    }
    let options = Options {
        title: "Monify Studio".into(),
        size: (1434., 860.),
        min_size: (890., 615.),
        app_id: "app.kidrosse.monify.studio".into(),
        low_power: true,
        ..Default::default()
    };
    run(options, Studio::new(Prefs::load()))
}

#[cfg(test)]
mod tests;
