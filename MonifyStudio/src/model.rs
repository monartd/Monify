use rust_glass::Waker;
use rustify_audio::{
    EqShared, Player, StreamDecoder,
    eq::{BASIC, EqConfig, EqEffect},
};
use serde::{Deserialize, Serialize};
use std::{
    path::PathBuf,
    sync::{Arc, mpsc::Sender},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Source {
    File(PathBuf),
    Track(String),
    Album(String),
    Playlist(String),
    Artist(String),
    Show(String),
    Episode(String),
    Book(String),
    Chapter(String),
    User(String),
    Profile,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub source: Source,
    pub title: String,
    pub detail: String,
    pub duration: u64,
    pub art: String,
    pub album: String,
    pub(super) motion_hint: crate::ambient::MotionHint,
    pub explicit: bool,
    pub available: bool,
}
impl Item {
    pub fn local(path: PathBuf) -> Option<Self> {
        let info = rustify_audio::probe_info(&path)?;
        let title = if info.title.trim().is_empty() {
            path.file_stem()?.to_string_lossy().into_owned()
        } else {
            info.title
        };
        let detail = if info.artist.is_empty() {
            "Bu Mac".into()
        } else {
            info.artist
        };
        Some(Self {
            source: Source::File(path),
            title,
            detail,
            duration: info.duration_ms,
            art: String::new(),
            album: info.album,
            motion_hint: crate::ambient::MotionHint::from_tags(&info.genre, info.bpm),
            explicit: false,
            available: true,
        })
    }
    pub fn file(&self) -> bool {
        matches!(self.source, Source::File(_))
    }
    pub fn playable(&self) -> bool {
        matches!(
            self.source,
            Source::Track(_) | Source::File(_) | Source::Episode(_) | Source::Chapter(_)
        )
    }
    pub fn link(&self) -> Option<String> {
        let (kind, id) = self.source.parts()?;
        Some(format!("https://open.spotify.com/{kind}/{id}"))
    }
}
impl Source {
    fn parts(&self) -> Option<(&'static str, &str)> {
        Some(match self {
            Self::File(_) | Self::Profile => return None,
            Self::User(id) => ("user", id),
            Self::Track(id) => ("track", id),
            Self::Album(id) => ("album", id),
            Self::Playlist(id) => ("playlist", id),
            Self::Artist(id) => ("artist", id),
            Self::Show(id) => ("show", id),
            Self::Episode(id) => ("episode", id),
            Self::Book(id) => ("audiobook", id),
            Self::Chapter(id) => ("chapter", id),
        })
    }
    pub fn uri(&self) -> Option<String> {
        let (kind, id) = self.parts()?;
        Some(format!("spotify:{kind}:{id}"))
    }
}
#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Kind {
    All,
    Show,
    Book,
    Song,
    Artist,
    Album,
    List,
    People,
}
#[derive(Clone, Debug, Hash, PartialEq, Eq)]
pub enum Feed {
    Shows,
    Books,
    Top,
    Lists,
    Likes,
    New,
    Recent,
    Search(String, Kind),
    Collection(Source),
    Lookup(Source),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub active: bool,
}
pub enum Event {
    EqFile(Option<Item>),
    EqCopy(Source, Option<Item>),
    Local(Vec<Item>),
    Listen(String, Option<(String, u64)>),
    Media(i32),
    Data(Feed, usize, Vec<Item>, bool),
    Failed(Feed, String),
    Error(String),
    #[cfg(target_os = "macos")]
    RequestToken(u64),
    #[cfg(target_os = "macos")]
    SdkToken(u64, String),
    #[cfg(target_os = "macos")]
    Sdk(serde_json::Value),
    Profile(Item),
    UserInfo(Item),
    AvatarDone(bool),
    Saved(Source, bool, bool),
    SaveFailed(Source, bool, String),
    LibraryAccess(crate::spotify::LibraryAccess),
    DevicesFailed(String),
    Browser(u64, serde_json::Value),
    PlaybackFailed {
        device: String,
        uri: Option<String>,
        error: String,
    },
    Devices(Vec<Device>),
    Remote(serde_json::Value),
    LoginFailed(String),
    SignedIn {
        missing_scope: bool,
    },
    SignedOut,

    Cover(Source, Option<CoverData>),
}
pub struct CoverData {
    pub image: image::RgbaImage,
    pub colors: (u32, u32),
    pub patches: Box<crate::ambient::Patches>,
}
#[derive(Clone)]
pub struct Bus(pub Sender<Event>, pub Option<Waker>);
impl Bus {
    pub fn send(&self, event: Event) {
        if self.0.send(event).is_ok()
            && let Some(w) = &self.1
        {
            w.wake()
        }
    }
}

pub const FPS_LIMITS: [u16; 6] = [30, 60, 120, 165, 180, 200];
const DEFAULT_FPS: u16 = 200;

fn read_fps<'de, D: serde::Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    let value = serde_json::Value::deserialize(d)?;
    Ok(value
        .as_u64()
        .and_then(|n| u16::try_from(n).ok())
        .filter(|n| FPS_LIMITS.contains(n))
        .unwrap_or(DEFAULT_FPS))
}

#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    #[serde(deserialize_with = "read_fps")]
    pub fps: u16,
    pub density: usize,
    pub size: usize,
    pub font: usize,
    pub font_weight: usize,
    pub lang: usize,
    // None preserves the legacy ambient switch until a mode is selected.
    pub ambient: bool,
    pub backdrop: Option<crate::appearance::Backdrop>,
    pub fixed_hsv: [f32; 3],
    pub button_round: u8,
    pub low: bool,
    pub reduce: bool,
    pub lightweight_panels: bool,
    pub minimize: bool,
    pub direct: bool,
    pub cache: usize,
    pub friends: Vec<String>,
    pub auto_next: bool,
    pub transition: usize,
    pub quality: bool,
    pub output: String,
    pub loud: usize,
    pub pitch: i32,
    pub tempo: i32,
    pub preamp: f32,
    pub response: bool,
    pub slots: [Option<Snapshot>; 3],
    pub keys: Vec<String>,
    pub normalize: bool,
    pub kana: bool,
    pub latin: bool,
    pub lyric_size: usize,
    pub highlight: usize,
    pub smart: bool,
    pub shuffle: bool,
    pub media: bool,

    pub palette: usize,
    pub flat: bool,
    pub level: f32,
    pub compact: bool,
    pub glass: [u8; 5],
    pub guest: bool,
    pub sort_library: bool,
    pub eq: bool,
    pub gains: [f32; 12],
    pub pro: bool,
    pub auto: bool,
    pub fx: usize,
    pub files: Vec<PathBuf>,
    pub favorites: Vec<PathBuf>,
}
impl Default for Prefs {
    fn default() -> Self {
        Self {
            fps: DEFAULT_FPS,
            density: 1,
            size: 1,
            font: 0,
            font_weight: 1,
            lang: 0,
            ambient: true,
            backdrop: None,
            fixed_hsv: [0.63, 0.62, 0.23],
            button_round: 100,
            low: false,
            reduce: false,
            lightweight_panels: true,
            minimize: false,
            direct: false,
            cache: 2,
            friends: vec![],
            auto_next: true,
            transition: 2,
            quality: true,
            output: String::new(),
            loud: 1,
            pitch: 0,
            tempo: 100,
            preamp: 0.,
            response: false,
            slots: Default::default(),
            keys: crate::keys::defaults(),
            normalize: false,
            kana: false,
            latin: false,
            lyric_size: 1,
            highlight: 1,
            smart: false,
            shuffle: false,
            media: true,
            palette: 0,
            flat: false,
            level: 0.55,
            compact: false,
            glass: [78, 50, 50, 50, 61],
            guest: false,
            sort_library: false,
            eq: true,
            gains: [0.; 12],
            pro: false,
            auto: true,
            fx: 0,
            files: vec![],
            favorites: vec![],
        }
    }
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Snapshot {
    pub gains: [f32; 12],
    pub pro: bool,
    pub fx: usize,
    pub auto: bool,
    pub preamp: f32,
}
// Keep the first five IDs stable for existing settings.
pub const FONTS: [&str; 16] = [
    if cfg!(windows) {
        "Inter"
    } else {
        "Avenir Next"
    },
    if cfg!(windows) {
        "Calibri"
    } else {
        "Helvetica Neue"
    },
    "Georgia",
    if cfg!(windows) { "Consolas" } else { "Menlo" },
    "Verdana",
    "Avenir",
    "Baskerville",
    "Palatino",
    "Trebuchet MS",
    "Courier New",
    "Times New Roman",
    "Arial",
    "American Typewriter",
    "Charter",
    "Didot",
    "Seravek",
];
impl Prefs {
    pub fn transition_ms(&self) -> u64 {
        [0, 1000, 3000, 6000]
            .get(self.transition)
            .copied()
            .unwrap_or(0)
    }
    pub fn volume(&self) -> f32 {
        self.level * [0.63, 1., 1.22][self.loud]
    }
    pub fn shift(&self) -> f32 {
        self.pitch as f32 - 12. * (self.tempo as f32 / 100.).log2()
    }
    pub fn network(&self) {
        crate::spotify::LOW.store(self.low, std::sync::atomic::Ordering::Relaxed);
        crate::spotify::DIRECT.store(self.direct, std::sync::atomic::Ordering::Relaxed);
    }
    fn path() -> Option<PathBuf> {
        #[cfg(windows)]
        {
            Some(
                PathBuf::from(std::env::var_os("APPDATA")?)
                    .join("Monify")
                    .join("settings.json"),
            )
        }
        #[cfg(target_os = "macos")]
        Some(
            PathBuf::from(std::env::var_os("HOME")?)
                .join("Library/Application Support/Monify Studio/settings.json"),
        )
    }
    pub fn load() -> Self {
        let mut s: Self = Self::path()
            .and_then(|p| std::fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        s.smart &= s.shuffle;
        s.level = s.level.clamp(0., 1.);
        s.glass = s.glass.map(|v| v.min(100));
        s.palette = s.palette.min(crate::style::COLORS.len() - 1);
        s.fixed_hsv = s.fixed_hsv.map(|v| v.clamp(0., 1.));
        s.button_round = s.button_round.min(100);
        s.font = s.font.min(FONTS.len() - 1);
        s.font_weight = s.font_weight.min(3);
        s.lang = s.lang.min(crate::lang::NAMES.len() - 1);
        s.cache = s.cache.min(4);
        s.pitch = s.pitch.clamp(-7, 7);
        s.tempo = s.tempo.clamp(80, 125);
        s.density = s.density.min(2);
        s.size = s.size.min(2);
        s.transition = s.transition.min(3);
        s.loud = s.loud.min(2);
        s.highlight = s.highlight.min(2);
        s.lyric_size = s.lyric_size.min(2);
        s.preamp = s.preamp.clamp(-18., 6.);
        if s.keys.len() != crate::keys::defaults().len() {
            s.keys = crate::keys::defaults()
        }
        s.friends.retain(|v| crate::friends::valid(v));
        s.friends.truncate(24);
        s.fx = EqEffect::from_index(s.fx).index();
        s.gains = s.gains.map(|v| v.clamp(-6., 6.));
        s
    }
    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = Self::path() else {
            return Ok(());
        };
        std::fs::create_dir_all(path.parent().unwrap())?;
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, serde_json::to_vec(self)?)?;
        std::fs::rename(tmp, path)
    }
    pub fn sync(&self, eq: &EqShared) {
        eq.configure(self.config())
    }
    pub fn config(&self) -> EqConfig {
        let mut gains = self.gains;
        if !self.pro {
            for (i, g) in gains.iter_mut().enumerate() {
                if !BASIC.contains(&i) {
                    *g = 0.;
                }
            }
        }
        EqConfig {
            enabled: self.eq,
            gains,
            effect: EqEffect::from_index(self.fx),
            preamp: if self.auto { None } else { Some(self.preamp) },
        }
    }
    pub fn preset(&mut self, idx: usize) {
        self.gains = [0.; 12];
        for (i, g) in BASIC.iter().zip(PRESETS[idx].1) {
            self.gains[*i] = g;
        }
        self.eq = true;
    }
}
pub const PRESETS: [(&str, [f32; 6]); 25] = [
    ("Sıfırla", [0.; 6]),
    ("Derin bas", [5., 3., 0., -1., 0., 1.]),
    ("Vokal", [-2., -1., 1., 3., 4., 1.]),
    ("Parlak", [-1., -1., 0., 1., 3., 5.]),
    ("Sıcak", [2., 3., 2., 0., -1., -2.]),
    ("Gece", [-3., -2., 1., 2., 0., -3.]),
    ("Akustik", [1., 0., -1., 1., 3., 2.]),
    ("Rock", [4., 2., -2., -1., 2., 4.]),
    ("Dans", [4., 3., -1., 1., 3., 2.]),
    ("Caz", [2., 1., 0., 2., -1., 3.]),
    ("Elektronik", [5., 2., -3., 0., 2., 4.]),
    ("Klasik", [1., 1., 0., 0., 1., 2.]),
    ("Podcast", [-5., -2., 1., 4., 3., -2.]),
    ("Hip-Hop", [5., 2., -1., 2., 1., 2.]),
    ("Trap", [6., 1., -2., 0., 3., 3.]),
    ("R&B", [3., 2., 0., 2., 1., 1.]),
    ("Pop", [2., 1., -1., 2., 3., 2.]),
    ("Metal", [3., 1., -2., 2., 4., 2.]),
    ("Techno", [4., 4., -2., -1., 1., 3.]),
    ("House", [3., 4., -1., 0., 2., 2.]),
    ("Indie", [0., 1., 2., 1., 2., 3.]),
    ("Piyano", [-2., 1., 2., 2., 1., 0.]),
    ("Sinema", [4., 1., -1., 3., 2., 1.]),
    ("Bas azalt", [-5., -3., -1., 0., 0., 0.]),
    ("Yumuşak tiz", [0., 0., 1., 0., -3., -4.]),
];

pub struct Deck {
    pub eq: Arc<EqShared>,
    pub player: Option<Player>,
    pub cue: Option<crate::transition::Cue>,
    pub current: Option<Item>,
    pub paused: bool,
    pub queue: Vec<Item>,
    pub pos: usize,
    pub shuffle: bool,
    pub repeat: usize,
    pub progress: u64,
    pub stamp: std::time::Instant,
    pub remote_clock: bool,
}
impl Deck {
    pub fn new(p: &Prefs) -> Self {
        let eq = Arc::new(EqShared::new());
        p.sync(&eq);
        Self {
            eq,
            player: None,
            cue: None,
            current: None,
            paused: true,
            queue: vec![],
            pos: 0,
            shuffle: p.shuffle,
            repeat: 0,
            progress: 0,
            stamp: std::time::Instant::now(),
            remote_clock: false,
        }
    }
    pub fn online(&self) -> bool {
        self.current.as_ref().is_some_and(|t| !t.file())
    }
    pub fn position(&self) -> u64 {
        if let Some(p) = &self.player {
            return p.position_ms();
        }
        self.progress
            + if self.paused || !self.remote_clock {
                0
            } else {
                self.stamp.elapsed().as_millis().min(5000) as u64
            }
    }
    #[cfg(test)]
    pub fn local(&mut self, t: Item, volume: f32) -> Result<(), String> {
        self.start(
            t,
            &Prefs {
                level: volume,
                ..Default::default()
            },
        )
    }
    pub fn start_copy(&mut self, t: Item, p: &Prefs, at: u64) -> Result<(), String> {
        let Source::File(path) = &t.source else {
            return Err("Geçersiz kaynak".into());
        };
        let reader = StreamDecoder::file(path)?
            .transposed(p.shift())
            .cubic(p.quality);
        // Cue paused so the beginning of the local recording is never audible.
        let player = Player::cue_decoder(
            reader,
            t.duration,
            (!p.output.is_empty()).then_some(&p.output),
            self.eq.clone(),
            p.volume(),
        )?;
        player.seek_ms(at)?;
        self.stop();
        self.player = Some(player);
        self.apply(p);
        self.current = Some(t);
        self.stamp = std::time::Instant::now();
        self.paused = false;
        if let Some(player) = &self.player {
            player.resume();
        }
        Ok(())
    }
    pub fn start(&mut self, t: Item, p: &Prefs) -> Result<(), String> {
        let Source::File(path) = &t.source else {
            return Err("Geçersiz kaynak".into());
        };
        let reader = StreamDecoder::file(path)?
            .transposed(p.shift())
            .cubic(p.quality);
        self.stop();
        self.player = Some(Player::play_decoder(
            reader,
            t.duration,
            (!p.output.is_empty()).then_some(&p.output),
            self.eq.clone(),
            p.volume(),
            &t.title,
        )?);
        self.apply(p);
        self.current = Some(t);
        self.stamp = std::time::Instant::now();
        self.paused = false;
        Ok(())
    }
    pub fn apply(&self, p: &Prefs) {
        p.sync(&self.eq);
        if let Some(player) = &self.player {
            player.normalize(p.normalize);
            player.set_volume(p.volume());
            player.set_timing(p.tempo as f32 / 100., p.shift());
        }
    }
    pub fn stop(&mut self) {
        self.cue = None;
        self.player = None;
        self.current = None;
        self.paused = true;
        self.progress = 0
    }
    #[cfg(test)]
    pub fn adjacent(&self, next: bool, automatic: bool) -> Option<usize> {
        self.next_index(next, automatic, false)
    }
    pub fn next_index(&self, next: bool, automatic: bool, smart: bool) -> Option<usize> {
        let len = self.queue.len();
        if len == 0 {
            return None;
        }
        if automatic && self.repeat == 2 {
            return Some(self.pos);
        }
        if self.shuffle && !smart && next && len > 1 {
            return Some((self.pos + rand::random_range(1..len)) % len);
        }
        if next && automatic && self.pos + 1 >= len && self.repeat == 0 {
            return None;
        }
        Some((self.pos + if next { 1 } else { len - 1 }) % len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profiles_are_distinct_and_safe() {
        for (i, (_, g)) in PRESETS.iter().enumerate() {
            assert!(g.iter().all(|v| v.abs() <= 6.));
            assert!(!PRESETS[..i].iter().any(|p| p.1 == *g));
        }
        let p = Prefs::default();
        let d = Deck::new(&p);
        assert_eq!(d.adjacent(true, true), None);
        assert_eq!(d.eq.preamp_db(), 0.);
    }
}
