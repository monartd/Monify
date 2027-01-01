#![cfg_attr(windows, windows_subsystem = "windows")]
mod ambient;
mod appearance;
mod browser;
mod cinema;
mod equalizer;
mod friends;
mod keys;
mod lang;
mod library;
mod lyrics;
#[cfg(target_os = "macos")]
mod mac;
#[cfg(windows)]
#[path = "windows.rs"]
mod mac;
mod model;
mod output;
mod playback;
mod preferences;
mod preview;
mod profiles;
mod scroll;
#[cfg(windows)]
mod setup;
mod shuffle;
mod spotify;
mod style;
mod transition;
mod typography;
mod ui;
#[cfg(any(windows, test))]
mod updater;

use model::*;
use rust_glass::prelude::*;
use scroll::Scroll;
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

#[derive(PartialEq, Eq, Clone, Debug, Hash)]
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
type Background = (appearance::BackgroundKey, ImageId);
struct Studio {
    #[cfg(windows)]
    updates: updater::Updates,
    prefs: Prefs,
    deck: Deck,
    mix: shuffle::Mix,
    page: Page,
    history: Vec<Page>,
    future: Vec<Page>,
    scroll: Scroll,
    side_scroll: Scroll,
    library_cache: library::LibraryCache,
    sidebar_order: Option<ui::SidebarOrder>,
    local: Vec<Item>,
    feeds: HashMap<Feed, Results>,
    names: HashMap<Source, Item>,
    people: profiles::Directory,
    eq_preview: Option<rustify_audio::Player>,
    monitor: Option<output::Monitor>,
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
    // Keep the selection but suspend its timeout while the user grants autoplay.
    awaiting: Option<(Source, Option<Instant>)>,
    browser: Option<browser::Browser>,
    retry_restore: bool,
    reauthorize: bool,
    missing_scope: bool,
    devices: Vec<Device>,
    device_list_error: Option<String>,
    library_access: spotify::LibraryAccess,
    pending_saves: HashSet<Source>,
    return_after_consent: Option<Item>,
    last_notice: Option<(String, Instant)>,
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
    cinema: bool,
    background: Option<Background>,
    last_background_uv: Rect,
    fading: Option<(ImageId, f64, Rect)>,
    patches: HashMap<Source, ambient::Patches>,
    motion: ambient::Motion,
    cache_bytes: usize,
    checked_audio: Option<Instant>,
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
    response: Option<equalizer::ResponseCurve>,
    spectrum: rustify_audio::Spectrum,
    levels: [f32; 40],
    pending_copy: Option<(Source, Item, Instant)>,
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
            let cover = read().map(|image| CoverData {
                colors: style::colors(&image),
                patches: Box::new(ambient::Patches::sample(&image)),
                image,
            });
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
            mix: Default::default(),
            prefs,
            page: Page::Home,
            history: vec![],
            future: vec![],
            scroll: Scroll::default(),
            side_scroll: Scroll::default(),
            library_cache: Default::default(),
            sidebar_order: None,
            local: vec![],
            feeds: HashMap::new(),
            names: HashMap::new(),
            people: profiles::Directory::default(),
            eq_preview: None,
            monitor: None,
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
            awaiting: None,
            browser: None,
            retry_restore: false,
            reauthorize: false,
            missing_scope: false,
            devices: vec![],
            device_list_error: None,
            library_access: Default::default(),
            pending_saves: HashSet::new(),
            return_after_consent: None,
            #[cfg(windows)]
            updates: Default::default(),
            last_notice: None,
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
            cinema: false,
            background: None,
            last_background_uv: rect(0., 0., 1., 1.),
            fading: None,
            patches: Default::default(),
            motion: Default::default(),
            cache_bytes: 0,
            checked_audio: None,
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
            response: None,
            spectrum: Default::default(),
            levels: [0.; 40],
            pending_local: None,
            pending_copy: None,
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
        self.retry_restore = false;
        self.restoring = restore;
        self.login_started = (!restore).then(Instant::now);
        self.prefs.guest = false;
        self.login_error.clear();
        self.session = Some(spotify::connect(self.bus.clone(), restore));
    }
    fn action(&mut self, a: Action) {
        #[cfg(target_os = "macos")]
        if self.bus.1.is_some() && self.remote.is_none() && self.browser.is_none() {
            if let Action::Volume(percent) = &a {
                if self.ready {
                    mac::volume(f32::from(*percent) / 100.);
                }
                return;
            }
            if matches!(a, Action::Play(_) | Action::Resume) {
                mac::dismiss_prompt();
            }
        }
        if self.remote.is_some()
            && matches!(
                a,
                Action::Play(_)
                    | Action::Requeue(..)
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
        if !load_more
            && let Feed::Search(term, Kind::People) = &f
            && !self.feeds.get(&f).is_some_and(|p| p.busy)
        {
            let items = self.people.matches(term);
            self.feeds.insert(
                f.clone(),
                Results {
                    items,
                    busy: true,
                    ..Default::default()
                },
            );
            self.action(Action::Read(f, 0));
            return;
        }
        let data = self.feeds.entry(f.clone()).or_default();
        if data.busy || (load_more && !data.more) {
            return;
        }
        let offset = if load_more { data.offset } else { 0 };
        if !load_more {
            self.library_cache.clear();
            if f == Feed::Lists {
                self.sidebar_order = None;
            }
            *data = Results::default()
        }
        data.busy = true;
        data.error.clear();
        self.action(Action::Read(f, offset));
    }
    fn enter(&mut self, p: Page) {
        self.cinema = false;
        self.eq_preview = None;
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
            && !matches!(source, Source::User(_) | Source::Chapter(_))
            && !self.pending_saves.contains(source)
            && self.logged
            && !self.saved.contains_key(source)
        {
            self.action(Action::Saved(source.clone(), None));
        }
        self.page = p.clone();
        self.scroll = Scroll::default();
        if let Page::Spotify(f) = p
            && (!self.feeds.contains_key(&f)
                || f == Feed::Recent
                || matches!(f, Feed::Lookup(Source::User(_))))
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
        self.eq_preview = None;
        self.mix.resume_queue = false;
        self.pending_local = None;
        self.pending_copy = None;
        self.pending_play = None;
        self.awaiting = None;
        if t.file() {
            #[cfg(target_os = "macos")]
            if self.bus.1.is_some() && self.browser.is_none() {
                mac::dismiss_prompt();
            }
            if self.deck.online() && !self.deck.paused {
                self.action(Action::Pause);
                self.pending_local = Some((t, idx, Instant::now()));
                return;
            }
            if let Err(e) = self.deck.start(t, &self.prefs) {
                self.notice = Some(format!("Dosya çalınamadı. {e}"));
                return;
            }
            self.mix.heard(&self.deck.queue[idx].source);
        } else {
            if !self.ready {
                self.pending_play = Some(idx);
                if self.starting.is_some() {
                    self.notice = Some("Monify oynatıcıya bağlanıyor…".into())
                } else if self.logged && self.browser.is_none() && self.player_error.is_none() {
                    self.start_player();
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
            self.player_error = None;
            self.awaiting = Some((t.source.clone(), Some(Instant::now())));
            self.action(Action::Play(ids));
            if self.deck.shuffle && matches!(t.source, Source::Track(_)) {
                // Smart mode already supplied a complete ordered URI list.
                self.action(Action::Shuffle(!self.prefs.smart));
            }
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
            Source::File(_) | Source::Track(_) | Source::Episode(_) | Source::Chapter(_) => {
                let tracks = list
                    .iter()
                    .filter(|t| t.playable() && t.file() == item.file())
                    .cloned()
                    .collect();
                self.select_queue(tracks, &item.source)
            }
            _ => {
                if !matches!(item.source, Source::User(_))
                    || !self.names.contains_key(&item.source)
                    || !item.art.is_empty()
                {
                    self.names.insert(item.source.clone(), item.clone());
                }
                self.go(Page::Spotify(Feed::Collection(item.source)))
            }
        }
    }
    fn toggle(&mut self) {
        self.pending_copy = None;
        self.eq_preview = None;
        if self.deck.online() {
            if self.deck.paused && self.mix.resume_queue {
                self.resume_mix();
                return;
            }
            if !self.deck.paused {
                self.awaiting = None;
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
        } else if !self.local.is_empty() {
            self.select_queue(self.local.clone(), &self.local[0].source.clone())
        } else if self.logged {
            self.go(Page::Spotify(Feed::Likes))
        } else {
            self.choose()
        }
    }
    fn next_index(&self, next: bool, auto: bool) -> Option<usize> {
        self.deck.next_index(next, auto, self.prefs.smart)
    }
    fn skip(&mut self, next: bool) {
        self.pending_copy = None;
        if self.deck.online() && !self.managed_mix() {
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
        if let Some(then) = self.next_sync {
            if then <= Instant::now() {
                self.action(Action::State);
                self.next_sync = Some(
                    Instant::now()
                        + Duration::from_secs(if self.awaiting.is_some() {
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
                Event::EqCopy(source, file) => {
                    if self.page == Page::Fx
                        && self
                            .deck
                            .current
                            .as_ref()
                            .is_some_and(|t| t.source == source)
                    {
                        if let Some(file) = file {
                            self.continue_locally(file);
                        } else {
                            self.notice = Some("Okunabilir ses dosyası bulunamadı.".into());
                        }
                    }
                }
                Event::EqFile(file) => {
                    if self.page == Page::Fx {
                        if let Some(item) = file {
                            self.prefs.eq = true;
                            self.prefs.sync(&self.deck.eq);
                            self.modified();
                            self.select(item.clone(), std::slice::from_ref(&item));
                        } else {
                            self.notice = Some("Okunabilir ses dosyası bulunamadı.".into());
                        }
                    }
                }
                Event::Local(items) => {
                    if items.is_empty() {
                        self.notice = Some("Okunabilir ses dosyası bulunamadı.".into())
                    }
                    let mut paths: HashSet<_> = self.prefs.files.iter().cloned().collect();
                    let mut seen: HashSet<_> =
                        self.local.iter().map(|x| x.source.clone()).collect();
                    for t in items {
                        if seen.insert(t.source.clone()) {
                            if let Source::File(path) = &t.source
                                && paths.insert(path.clone())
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
                    self.retry_restore =
                        (self.restoring || self.retry_restore) && e != spotify::EXPIRED;
                    self.login_error.clone_from(&e);
                    self.notice = Some(e)
                }
                Event::Profile(t) => {
                    if self.logged {
                        if let Some(mut me) = spotify::user(&t.album, &t.title) {
                            me.art.clone_from(&t.art);
                            self.people.remember(&me);
                        }
                        self.profile = Some(t);
                    }
                }
                Event::AvatarDone(denied) => self.people.image_done(denied),
                Event::UserInfo(t) => {
                    if self.logged {
                        self.people.remember(&t);
                        self.names.insert(t.source.clone(), t.clone());
                        for (feed, page) in &mut self.feeds {
                            if matches!(feed, Feed::Search(_, Kind::People | Kind::All))
                                && let Some(card) =
                                    page.items.iter_mut().find(|i| i.source == t.source)
                            {
                                card.clone_from(&t);
                            }
                        }
                    }
                }
                #[cfg(target_os = "macos")]
                Event::RequestToken(request) => {
                    if self.logged && self.browser.is_none() && self.remote.is_none() {
                        self.action(Action::Token(request))
                    }
                }
                #[cfg(target_os = "macos")]
                Event::SdkToken(request, access) => {
                    if self.logged
                        && self.bus.1.is_some()
                        && self.browser.is_none()
                        && self.remote.is_none()
                    {
                        mac::respond(request, access)
                    }
                }
                #[cfg(target_os = "macos")]
                Event::Sdk(v) => {
                    if self.browser.is_none() {
                        self.sdk(v)
                    }
                }
                Event::Browser(id, v) => {
                    if self.browser.as_ref().is_some_and(|b| b.id() == id) {
                        self.sdk(v)
                    }
                }
                Event::PlaybackFailed { device, uri, error } => {
                    let key = self
                        .remote
                        .as_ref()
                        .map(|d| &d.id)
                        .or(self.device_id.as_ref());
                    let expected = self.awaiting.as_ref().and_then(|(s, _)| s.uri());
                    if key == Some(&device) && expected == uri {
                        self.failed_start(&error);
                    }
                }
                Event::Devices(d) => {
                    self.device_list_error = None;
                    self.devices = d;
                }
                Event::DevicesFailed(e) => self.device_list_error = Some(e),
                Event::Remote(v) => {
                    if self.remote.is_none() || self.ignore_stream_state(v["is_playing"] != true) {
                        continue;
                    }
                    if self.awaiting.is_some() && (v.is_null() || v["is_playing"] != true) {
                        continue;
                    }
                    if let Some(t) = spotify::parse(&v) {
                        if !self.prefs.shuffle {
                            self.deck.shuffle = v["shuffle_state"] == true;
                        }
                        self.deck.repeat = match v["repeat_state"].as_str() {
                            Some("context") => 1,
                            Some("track") => 2,
                            _ => 0,
                        };
                        self.playing(
                            t,
                            v["is_playing"] != true,
                            v["progress_ms"].as_u64().unwrap_or(0),
                        )
                    } else if self.deck.online() {
                        self.deck.stop()
                    }
                }
                Event::LibraryAccess(scopes) => self.library_access = scopes,
                Event::SaveFailed(s, scope, err) => {
                    self.pending_saves.remove(&s);
                    if scope {
                        self.library_access.denied(&s);
                    }
                    self.notice = Some(err);
                }
                Event::Saved(s, on, changed) => {
                    if changed {
                        self.pending_saves.remove(&s);
                    } else if self.pending_saves.contains(&s) {
                        continue;
                    }
                    self.saved.insert(s.clone(), on);
                    if changed {
                        if matches!(s, Source::Track(_)) {
                            self.feed(Feed::Likes, false)
                        }
                        match &s {
                            Source::Show(_) => self.feed(Feed::Shows, false),
                            Source::Book(_) => self.feed(Feed::Books, false),
                            _ => (),
                        }
                        if matches!(s, Source::Playlist(_)) {
                            self.notice = Some(
                                if on {
                                    "Çalma listesi kitaplığına eklendi."
                                } else {
                                    "Çalma listesi kitaplığından kaldırıldı."
                                }
                                .into(),
                            );
                            self.feed(Feed::Lists, false)
                        }
                    }
                }
                Event::Failed(f, e) => {
                    if !self.logged {
                        continue;
                    }
                    if let Feed::Lookup(Source::User(id)) = &f
                        && self.page == Page::Spotify(f.clone())
                        && let Some(user) = self.people.matches(&format!("@{id}")).pop()
                    {
                        self.feeds.remove(&f);
                        self.names.insert(user.source.clone(), user.clone());
                        self.enter(Page::Spotify(Feed::Collection(user.source)));
                        continue;
                    }
                    let page = self.feeds.entry(f.clone()).or_default();
                    page.busy = false;
                    page.error = e;
                    if let Feed::Collection(Source::User(id)) = &f
                        && page.items.is_empty()
                    {
                        page.items = self.people.lists(id);
                    }
                }
                Event::Data(f, offset, mut items, more) => {
                    if !self.logged {
                        continue;
                    }
                    for item in &items {
                        self.people.remember(item);
                    }
                    if matches!(f, Feed::Search(_, Kind::All | Kind::List | Kind::People)) {
                        self.people.remember_search_results(&items);
                    }
                    if let Feed::Search(term, Kind::People) = &f {
                        self.people_page(&f, term, offset, more);
                        continue;
                    }
                    if let Feed::Lookup(_) = &f
                        && self.page == Page::Spotify(f.clone())
                        && let Some(t) = items.first().filter(|t| !t.playable()).cloned()
                    {
                        if matches!(t.source, Source::User(_)) {
                            self.names.insert(t.source.clone(), t.clone());
                            self.enter(Page::Spotify(Feed::Collection(t.source)));
                        } else {
                            self.select(t, &[]);
                        }
                    }
                    if matches!(f, Feed::Likes | Feed::Lists | Feed::Books | Feed::Shows) {
                        for t in &items {
                            if !self.pending_saves.contains(&t.source) {
                                self.saved.insert(t.source.clone(), true);
                            }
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
                    if let Feed::Search(q, Kind::All) = &f {
                        let mut owners = Vec::new();
                        for list in items.iter().chain(self.feed_items(&Feed::Lists)) {
                            if matches!(list.source, Source::Playlist(_))
                                && spotify::matches_user(&list.album, &list.detail, q)
                                && let Some(owner) = spotify::user(&list.album, &list.detail)
                            {
                                owners.push(owner);
                            }
                        }
                        items.extend(owners);
                        let mut seen: HashSet<_> = self
                            .feed_items(&f)
                            .iter()
                            .map(|t| t.source.clone())
                            .collect();
                        items.retain(|t| seen.insert(t.source.clone()));
                    }
                    let page = self.feeds.entry(f).or_default();
                    page.offset = offset;
                    page.more = more;
                    page.busy = false;
                    page.items.extend(items);
                }
                Event::SignedIn { missing_scope } => {
                    self.missing_scope = missing_scope;
                    self.retry_restore = false;
                    if self.login_started.take().is_some() && self.bus.1.is_some() {
                        mac::activate()
                    }

                    self.logged = true;
                    self.login_error.clear();
                    self.restoring = false;
                    self.prefs.guest = false;
                    self.modified();
                    self.start_player();
                    self.action(Action::Profile);
                    self.feed(Feed::Recent, false);
                    self.feed(Feed::Top, false);
                    self.feed(Feed::Lists, false);
                    self.feed(Feed::New, false);
                    if let Some(parent) = self.return_after_consent.take() {
                        // Restore the collection. Never perform a pending write
                        // automatically after a possible account switch.
                        let source = parent.source.clone();
                        self.names.insert(source.clone(), parent);
                        self.enter(Page::Spotify(Feed::Collection(source)));
                    } else if let Page::Spotify(f) = self.page.clone() {
                        self.feed(f, false)
                    }
                }
                Event::SignedOut => {
                    self.library_cache.clear();
                    self.sidebar_order = None;
                    self.login_started = None;
                    self.eq_preview = None;
                    self.stop_monitor();
                    #[cfg(target_os = "macos")]
                    if self.logged && self.bus.1.is_some() {
                        mac::stop()
                    }
                    self.restoring = false;
                    self.device_id = None;
                    self.remote = None;
                    self.browser = None;
                    self.missing_scope = false;
                    self.awaiting = None;
                    self.devices.clear();
                    self.starting = None;
                    self.next_sync = None;
                    self.pending_play = None;
                    self.player_error = None;
                    self.saved.clear();
                    self.pending_saves.clear();
                    self.library_access = Default::default();
                    self.device_list_error = None;
                    if !self.reauthorize {
                        self.return_after_consent = None;
                    }
                    self.profile = None;
                    self.home_tab = 0;
                    self.logged = false;
                    self.ready = false;
                    self.session = None;
                    self.feeds.clear();
                    self.names.clear();
                    self.people = profiles::Directory::default();
                    self.pending_copy = None;
                    self.query.clear();
                    self.future.clear();
                    self.history.clear();
                    self.colors.retain(|s, _| matches!(s, Source::File(_)));
                    self.patches.retain(|s, _| matches!(s, Source::File(_)));
                    self.sizes.retain(|s, _| matches!(s, Source::File(_)));
                    self.cache_bytes = self.sizes.values().sum();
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
                    self.mix.sign_out();
                    self.pending_local = None;
                    if !self.prefs.guest {
                        self.enter(Page::Home)
                    }
                    if std::mem::take(&mut self.reauthorize) {
                        self.sign_in(false);
                        // Cancelling an upgrade leaves the old Keychain entry intact.
                        self.retry_restore = true;
                    }
                }
                Event::Cover(key, img) => {
                    if !self.covers.contains_key(&key) {
                        continue;
                    }
                    if let Some(CoverData {
                        image: i,
                        colors,
                        patches,
                    }) = img
                    {
                        self.colors.insert(key.clone(), colors);
                        self.patches.insert(key.clone(), *patches);
                        let bytes = i.len() + ambient::Patches::BYTES;
                        self.cache_bytes += bytes;
                        self.cache_bytes -= self.sizes.insert(key.clone(), bytes).unwrap_or(0);
                        while self.cache_bytes > (128usize << self.prefs.cache) * 1024 * 1024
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
                            let Some(k) = remove else { break };
                            self.cache_bytes -= self.sizes.remove(&k).unwrap_or(0);
                            self.colors.remove(&k);
                            self.patches.remove(&k);
                            if let Some(Some(id)) = self.covers.remove(&k) {
                                ctx.remove_image(id)
                            }
                        }
                        let image = ctx.add_image(i.width(), i.height(), i.into_raw());
                        if let Some(Some(old)) = self.covers.insert(key, Some(image)) {
                            ctx.remove_image(old);
                        }
                    }
                }
            }
        }
        // The user can start a smart queue without visiting Liked songs first.
        if self.logged
            && self.prefs.smart
            && !self.prefs.low
            && !self.feeds.contains_key(&Feed::Likes)
        {
            self.feed(Feed::Likes, false);
        }
        if self.bus.1.is_none() && (self.session.is_some() || self.images.is_some()) {
            ctx.request_repaint_after(Duration::from_millis(250))
        }
        if let Some(stamp) = self
            .pending_local
            .as_ref()
            .map(|v| v.2)
            .or_else(|| self.pending_copy.as_ref().map(|v| v.2))
        {
            if stamp.elapsed() > Duration::from_secs(6) {
                self.pending_local = None;
                self.pending_copy = None;
                self.notice = Some("Spotify duraklatma isteğini henüz onaylamadı.".into())
            } else {
                ctx.request_repaint_after(Duration::from_millis(500))
            }
        }
        if let Some(p) = &self.eq_preview {
            if self.page != Page::Fx
                || !self.deck.paused
                || self.deck.player.is_some()
                || p.is_finished()
                || p.is_lost()
            {
                self.eq_preview = None;
            } else {
                p.set_volume(self.prefs.volume());
                ctx.request_repaint_after(Duration::from_millis(if self.prefs.reduce {
                    125
                } else {
                    33
                }));
            }
        }
        self.monitor_events(ctx);
        self.local_transition(ctx);
        if let Some(p) = &self.deck.player {
            // Checking a stream error takes the decoder locks. Keep the inexpensive
            // end-of-track and device-loss checks independent of that poll.
            let error = if self
                .checked_audio
                .is_none_or(|t| t.elapsed() >= Duration::from_millis(100))
            {
                self.checked_audio = Some(Instant::now());
                p.stream_error()
            } else {
                None
            };
            if p.is_lost() || error.is_some() {
                self.notice =
                    Some(error.unwrap_or_else(|| "Ses aygıtı bağlantısı kesildi.".into()));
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
        // The embedded player supplies position changes through its own events.
        if !self.deck.paused && (!self.deck.online() || self.deck.remote_clock) {
            ctx.request_repaint_after(Duration::from_millis(
                if self.page == Page::Fx
                    && self.scroll.offset() < 360.
                    && self.deck.player.is_some()
                {
                    if self.prefs.reduce { 125 } else { 33 }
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
        if let Some((_, Some(start))) = &self.awaiting {
            if start.elapsed() > Duration::from_secs(13) {
                self.failed_start(
                    "Oynatma doğrulanamadı. Yeniden dene veya başka bir oynatıcı seç.",
                );
            } else {
                ctx.request_repaint_after(Duration::from_millis(400))
            }
        }
        if let Some(s) = self.notice.take()
            && self
                .last_notice
                .as_ref()
                .is_none_or(|(text, when)| text != &s || when.elapsed() >= Duration::from_secs(4))
        {
            self.last_notice = Some((s.clone(), Instant::now()));
            ctx.toast(None, s)
        }
    }
}
impl Drop for Studio {
    fn drop(&mut self) {
        #[cfg(target_os = "macos")]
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
    fn transparent_window(&self) -> bool {
        !cfg!(windows)
    }
    fn corner_radius(&self) -> f32 {
        f32::from(self.prefs.glass[4]) * 0.28
    }

    fn frame_limit(&self) -> Option<Duration> {
        Some(Duration::from_secs_f64(1. / f64::from(self.prefs.fps)))
    }
    fn zoom(&self) -> f32 {
        [0.88, 1., 1.13][self.prefs.size]
    }
    fn close_requested(&mut self, _: &mut Context) -> bool {
        #[cfg(windows)]
        if self.updates.exiting {
            return true;
        }
        if self.prefs.minimize {
            mac::window(1);
            false
        } else {
            true
        }
    }
    #[cfg(windows)]
    fn host_window(&mut self, w: std::sync::Arc<rust_glass::winit::window::Window>) {
        mac::attach(w)
    }
    #[cfg(windows)]
    fn media_key(&mut self, n: i32) {
        self.bus.send(Event::Media(n))
    }
    #[cfg(target_os = "macos")]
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
            #[cfg(target_os = "macos")]
            mac::media(self.bus.clone());
            #[cfg(windows)]
            self.updates.start(ctx);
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
        self.prefs.apply_typography(ctx);
        let mut skin = Skin::new(self.prefs.flat, self.prefs.palette)
            .custom(self.prefs.glass, self.prefs.button_round);
        let scale = [0.84, 1., 1.19][self.prefs.density];
        skin.row *= scale;
        skin.width *= scale;
        skin.space *= scale;
        ctx.theme.dark = true;
        ctx.theme.reduce_motion = self.prefs.reduce;
        ctx.theme.accent = skin.accent;
        ctx.theme.flat = skin.flat.then_some(skin.surface);
        let full = ctx.screen;
        let login = !self.logged && !self.prefs.guest;
        self.paint_background(ctx, skin, login);
        let layer = ctx.layer(Id::new("studio"), Order::Content);
        self.draw(&mut Canvas {
            c: ctx,
            skin,
            layer,
            clip: full,
            mask: 0,
        });
        #[cfg(windows)]
        self.updates.draw(ctx, skin, &self.prefs);
    }
}
#[cfg(windows)]
fn app_icon() -> Option<rust_glass::WindowIcon> {
    image::load_from_memory(include_bytes!("../assets/MonifyMark@2x.png"))
        .ok()
        .map(|i| rust_glass::WindowIcon {
            width: i.width(),
            height: i.height(),
            rgba: i.into_rgba8().into_raw(),
        })
}
fn main() -> Result<(), String> {
    #[cfg(windows)]
    if let Some(result) = setup::entry() {
        return result;
    }
    let arg = std::env::args().nth(1);
    if arg.as_deref() == Some("--preview") {
        return preview::render();
    }
    let options = Options {
        title: "Monify".into(),
        size: (1434., 860.),
        min_size: if cfg!(windows) {
            (800., 520.)
        } else {
            (890., 615.)
        },
        #[cfg(windows)]
        icon: app_icon(),
        app_id: "app.kidrosse.monify.studio".into(),
        low_power: !cfg!(windows),
        ..Default::default()
    };
    run(options, Studio::new(Prefs::load()))
}

#[cfg(test)]
mod tests;
