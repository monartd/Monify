// Spotify OAuth, catalog and playback controls. The official SDK owns streamed audio.
#[cfg(windows)]
use crate::mac::{open as windows_open, set_generic_password};
use crate::model::{Bus, Device, Event, Feed, Item, Kind, Source};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use reqwest::{Url, blocking::Client};
#[cfg(target_os = "macos")]
use security_framework::passwords::{
    delete_generic_password, get_generic_password, set_generic_password,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::VecDeque,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};
use tiny_http::{Method, Request, Response, Server};

const CLIENT_ID: &str = "f2be2d40fa2546dd81b328e50bd39b02";
pub const LOGIN_SECS: u64 = 240;
const HOST: &str = "127.0.0.1:43851";
pub const REDIRECT: &str = "http://127.0.0.1:43851/callback";
const ORIGIN: &str = "http://127.0.0.1:43851";
const API: &str = "https://api.spotify.com/v1";
const SEARCH_LIMIT: usize = 1000;
const SCOPES: &str = "streaming user-read-email user-read-private user-read-playback-state user-modify-playback-state user-library-read user-library-modify user-top-read playlist-read-private playlist-read-collaborative playlist-modify-public user-follow-read user-follow-modify user-read-recently-played";
pub(crate) fn random() -> String {
    URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>())
}
pub fn user_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s != "."
        && s != ".."
        && s.chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
}
pub fn fold(s: &str) -> String {
    s.to_lowercase().replace(['\u{307}'], "").replace('ı', "i")
}
pub fn matches_user(key: &str, name: &str, term: &str) -> bool {
    let term = fold(term.trim_start_matches('@').trim());
    !term.is_empty() && (fold(key).contains(&term) || fold(name).contains(&term))
}
fn id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
}
pub fn open(url: &str) -> bool {
    #[cfg(windows)]
    {
        windows_open(url)
    }
    #[cfg(target_os = "macos")]
    std::process::Command::new("/usr/bin/open")
        .arg(url)
        .spawn()
        .is_ok_and(|mut child| {
            thread::spawn(move || {
                let _ = child.wait();
            });
            true
        })
}
use std::sync::atomic::{AtomicBool, Ordering};
pub static LOW: AtomicBool = AtomicBool::new(false);
pub static DIRECT: AtomicBool = AtomicBool::new(false);
pub fn client() -> Result<Client, String> {
    let c = Client::builder();
    (if DIRECT.load(Ordering::Relaxed) {
        c.no_proxy()
    } else {
        c
    })
    .timeout(Duration::from_secs(12))
    .connect_timeout(Duration::from_secs(5))
    .redirect(reqwest::redirect::Policy::none())
    .build()
    .map_err(|_| "Ağ istemcisi açılamadı.".to_string())
}
pub fn art_url(s: &str) -> bool {
    Url::parse(s).is_ok_and(|u| {
        u.scheme() == "https"
            && matches!(
                u.host_str(),
                Some(
                    "i.scdn.co"
                        | "mosaic.scdn.co"
                        | "image-cdn-ak.spotifycdn.com"
                        | "image-cdn-fa.spotifycdn.com"
                )
            )
            && u.port().is_none()
            && u.username().is_empty()
            && u.password().is_none()
    })
}
fn text(v: &Value) -> String {
    v.as_str().unwrap_or("").to_string()
}
fn picture(v: &Value) -> String {
    if let Some(images) = v["images"].as_array() {
        return images
            .iter()
            .rev()
            .find(|s| LOW.load(Ordering::Relaxed) || s["width"].as_u64().unwrap_or(320) >= 240)
            .or_else(|| images.first())
            .map(|i| text(&i["url"]))
            .unwrap_or_default();
    }
    String::new()
}
pub fn parse(v: &Value) -> Option<Item> {
    // Saved shows are wrapped, saved audiobooks normally arrive directly.
    // A full episode also has a nested show, which must not replace the episode.
    let item = if v["item"].is_object() {
        &v["item"]
    } else if v["track"].is_object() {
        &v["track"]
    } else if !v["type"].is_string() {
        ["episode", "chapter", "show", "audiobook"]
            .iter()
            .map(|key| &v[key])
            .find(|item| item.is_object())
            .unwrap_or(v)
    } else {
        v
    };
    let key = text(&item["id"]);
    if item["type"] == "user" {
        let mut profile = user(&key, &text(&item["display_name"]))?;
        profile.art = picture(item);
        if let Some(count) = item["followers"]["total"].as_u64() {
            profile.detail.push_str(&format!(" · {count} takipçi"));
        }
        return Some(profile);
    }
    if !id(&key) || item["is_local"] == true {
        return None;
    }
    let mut detail = item["artists"]
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|s| s["name"].as_str())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    let mut art = picture(item);
    let source = match item["type"].as_str()? {
        "playlist" => {
            detail = text(&item["owner"]["display_name"]);
            Source::Playlist(key)
        }
        "track" => {
            art = picture(&item["album"]);
            Source::Track(key)
        }
        "album" => Source::Album(key),
        "show" => {
            detail = text(&item["publisher"]);
            Source::Show(key)
        }
        "episode" | "chapter" => {
            let parent = if item["type"] == "chapter" {
                &item["audiobook"]
            } else {
                &item["show"]
            };
            if let Some(name) = parent["name"]
                .as_str()
                .or_else(|| item["album"]["name"].as_str())
            {
                detail = name.to_string();
            }
            if art.is_empty() {
                art = picture(parent);
                if art.is_empty() {
                    art = picture(&item["album"]);
                }
            }
            // Spotify can expose a chapter as a playable episode URI. Keep
            // the URI's actual identity so SDK and Connect state match it.
            if item["type"] == "chapter" {
                match item["uri"].as_str().and_then(link) {
                    Some(source @ (Source::Episode(_) | Source::Chapter(_))) => source,
                    _ => Source::Chapter(key),
                }
            } else {
                Source::Episode(key)
            }
        }
        "audiobook" => {
            detail = item["authors"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|a| a["name"].as_str())
                .collect::<Vec<_>>()
                .join(", ");
            Source::Book(key)
        }
        "artist" => {
            detail = "Sanatçı".into();
            Source::Artist(key)
        }
        _ => return None,
    };
    Some(Item {
        source,
        title: text(&item["name"]),
        detail,
        duration: item["duration_ms"].as_u64().unwrap_or(0),
        art,
        album: if matches!(item["type"].as_str(), Some("playlist")) {
            let owner = &item["owner"];
            owner["id"]
                .as_str()
                .filter(|id| user_id(id))
                .map(str::to_owned)
                .or_else(|| {
                    [
                        owner["uri"].as_str(),
                        owner["external_urls"]["spotify"].as_str(),
                    ]
                    .into_iter()
                    .flatten()
                    .find_map(|url| match link(url) {
                        Some(Source::User(key)) => Some(key),
                        _ => None,
                    })
                })
                .unwrap_or_default()
        } else {
            text(&item["album"]["name"])
        },
        motion_hint: item["genres"]
            .as_array()
            .or_else(|| item["album"]["genres"].as_array())
            .and_then(|genres| {
                genres
                    .iter()
                    .filter_map(Value::as_str)
                    .find_map(crate::ambient::MotionHint::genre)
            })
            .unwrap_or_default(),
        explicit: item["explicit"].as_bool().unwrap_or(false),
        available: item["is_playable"] != false && !item["restrictions"]["reason"].is_string(),
    })
}
fn query(feed: &Feed, offset: usize) -> Result<(Url, &'static str), String> {
    let mut search = None;
    let (path, field) = match feed {
        Feed::Shows => ("me/shows".into(), ""),
        Feed::Books => ("me/audiobooks".into(), ""),
        Feed::Top => ("me/top/tracks".into(), ""),
        Feed::Likes => ("me/tracks".into(), ""),
        Feed::Lists => ("me/playlists".into(), ""),
        Feed::Recent => ("me/player/recently-played".into(), ""),
        Feed::New => {
            search = Some(("tag:new", "album"));
            ("search".into(), "albums")
        }
        Feed::Search(q, k) => {
            let (item, field) = match k {
                Kind::All => ("track,album,artist,playlist,show,audiobook", "all"),
                Kind::Show => ("show", "shows"),
                Kind::Book => ("audiobook", "audiobooks"),
                Kind::Song => ("track", "tracks"),
                Kind::Artist => ("artist", "artists"),
                Kind::Album => ("album", "albums"),
                Kind::People => return Err("Kullanıcılar katalogda aranamaz.".into()),
                Kind::List => ("playlist", "playlists"),
            };
            search = Some((q.as_str(), item));
            ("search".into(), field)
        }
        Feed::Lookup(Source::User(k)) if user_id(k) => {
            let mut url = Url::parse(&format!("{API}/users")).unwrap();
            url.path_segments_mut().unwrap().push(k);
            return Ok((url, "item"));
        }
        Feed::Lookup(s) => {
            let uri = s.uri().ok_or("Bağlantı açılamadı.")?;
            let mut p = uri.split(':').skip(1);
            let (kind, key) = (p.next().unwrap(), p.next().unwrap());
            if !id(key) || p.next().is_some() {
                return Err("Spotify bağlantısı geçersiz.".into());
            }
            return Ok((Url::parse(&format!("{API}/{kind}s/{key}")).unwrap(), "item"));
        }
        Feed::Collection(Source::User(k)) if user_id(k) => (format!("users/{k}/playlists"), ""),
        Feed::Collection(Source::Show(k)) if id(k) => (format!("shows/{k}/episodes"), ""),
        Feed::Collection(Source::Book(k)) if id(k) => (format!("audiobooks/{k}/chapters"), ""),
        Feed::Collection(Source::Playlist(k)) if id(k) => (format!("playlists/{k}/items"), ""),
        Feed::Collection(Source::Album(k)) if id(k) => (format!("albums/{k}/tracks"), ""),
        Feed::Collection(Source::Artist(k)) if id(k) => (format!("artists/{k}/albums"), ""),
        _ => return Err("Bu sayfa kullanılamıyor.".into()),
    };
    let mut url = Url::parse(&format!("{API}/{path}")).unwrap();
    let mut qs = url.query_pairs_mut();
    if let Some((q, t)) = search {
        if offset >= SEARCH_LIMIT {
            return Err("Spotify arama sonuçlarının sonuna ulaşıldı.".into());
        }
        qs.append_pair("q", q)
            .append_pair("type", t)
            .append_pair("limit", &(SEARCH_LIMIT - offset).min(10).to_string());
    } else {
        qs.append_pair("limit", "50");
    }
    if !matches!(feed, Feed::Recent) {
        qs.append_pair("offset", &offset.to_string());
    }
    drop(qs);
    Ok((url, field))
}
pub fn link(term: &str) -> Option<Source> {
    let url;
    let (kind, key) = if let Some(uri) = term.strip_prefix("spotify:") {
        uri.split_once(':')?
    } else {
        url = Url::parse(term).ok()?;
        if url.scheme() != "https" || url.host_str() != Some("open.spotify.com") {
            return None;
        }
        let mut parts = url.path_segments()?;
        let mut kind = parts.next()?;
        if kind.starts_with("intl-") {
            kind = parts.next()?
        }
        (kind, parts.next()?)
    };
    if kind == "user" {
        return user_id(key).then(|| Source::User(key.into()));
    }
    if !id(key) {
        return None;
    }
    Some(match kind {
        "track" => Source::Track(key.into()),
        "album" => Source::Album(key.into()),
        "playlist" => Source::Playlist(key.into()),
        "artist" => Source::Artist(key.into()),
        "show" => Source::Show(key.into()),
        "episode" => Source::Episode(key.into()),
        "audiobook" => Source::Book(key.into()),
        "chapter" => Source::Chapter(key.into()),
        _ => return None,
    })
}
pub enum Action {
    Read(Feed, usize),
    UserImage(String),
    #[cfg(target_os = "macos")]
    Token(u64),
    BrowserToken(mpsc::SyncSender<String>),
    Profile,
    Devices,
    State,
    Target(String),
    Saved(Source, Option<bool>),
    Play(Vec<String>),
    Requeue(Vec<String>, u64),
    Pause,
    Resume,
    Seek(u64),
    Volume(u8),
    Shuffle(bool),
    Repeat(usize),
    Next,
    Previous,
    Reopen,
    Close,
    Logout,
}
pub type Handle = mpsc::Sender<Action>;
const SERVICE: &str = "app.kidrosse.monify.studio.spotify";
const NETWORK: &str = "Spotify’a ulaşılamadı. İnternet bağlantını kontrol et.";
pub const EXPIRED: &str = "Spotify izninin süresi doldu. Tekrar giriş yap.";
#[cfg(windows)]
const STORE_ERROR: &str = "Windows oturumu kaydedilemedi. Tekrar giriş gerekebilir.";
#[cfg(windows)]
fn saved() -> Result<Option<String>, String> {
    crate::mac::load(SERVICE, CLIENT_ID)
}
#[cfg(windows)]
fn forget() -> Result<(), String> {
    crate::mac::forget(SERVICE, CLIENT_ID)
}
#[cfg(target_os = "macos")]
const STORE_ERROR: &str =
    "Oturum Anahtar Zinciri’ne kaydedilemedi. Yeniden açtığında giriş gerekebilir.";
#[cfg(target_os = "macos")]
fn saved() -> Result<Option<String>, String> {
    match get_generic_password(SERVICE, CLIENT_ID) {
        Ok(data) => String::from_utf8(data)
            .map(Some)
            .map_err(|_| "Oturum bilgisi geçersiz.".into()),
        Err(e) if e.code() == -25300 => Ok(None),
        Err(_) => Err("Mac’in Anahtar Zinciri açılamadı.".into()),
    }
}
#[cfg(target_os = "macos")]
fn forget() -> Result<(), String> {
    match delete_generic_password(SERVICE, CLIENT_ID) {
        Ok(()) => Ok(()),
        Err(e) if e.code() == -25300 => Ok(()),
        Err(_) => Err("Oturum Anahtar Zinciri’nden silinemedi.".into()),
    }
}
// Tokens restored from older releases can play normally even when a
// particular library operation needs fresh consent. Omitted scopes are unknown.
#[derive(Clone, Copy, Default)]
pub struct LibraryAccess {
    playlist_denied: bool,
    follow_denied: bool,
    library_denied: bool,
}
impl LibraryAccess {
    fn from_scope(scope: Option<&str>) -> Self {
        let missing = |needed| scope.is_some_and(|s| !s.split_whitespace().any(|v| v == needed));
        Self {
            playlist_denied: missing("playlist-modify-public"),
            follow_denied: missing("user-follow-modify"),
            library_denied: missing("user-library-modify"),
        }
    }
    pub fn needs_renewal(&self, source: &Source) -> bool {
        match source {
            Source::Playlist(_) => self.playlist_denied,
            Source::Artist(_) | Source::User(_) => self.follow_denied,
            Source::Track(_)
            | Source::Album(_)
            | Source::Show(_)
            | Source::Episode(_)
            | Source::Book(_) => self.library_denied,
            _ => false,
        }
    }
    pub fn denied(&mut self, source: &Source) {
        match source {
            Source::Playlist(_) => self.playlist_denied = true,
            Source::Artist(_) | Source::User(_) => self.follow_denied = true,
            _ => self.library_denied = true,
        }
    }
}

struct Token {
    library: LibraryAccess,
    access: String,
    refresh: String,
    expiry: Instant,
    missing_scope: bool,
}
fn decoded(v: &Value, prior: &str) -> Result<Token, String> {
    if v["error"] == "invalid_grant" {
        return Err(EXPIRED.into());
    }
    let access = text(&v["access_token"]);
    if access.is_empty() {
        return Err("Spotify girişe izin vermedi.".into());
    }
    let refresh = v["refresh_token"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or(prior)
        .to_owned();
    let ttl = v["expires_in"].as_u64().unwrap_or(3600).clamp(60, 86400) - 45;
    Ok(Token {
        library: LibraryAccess::from_scope(v["scope"].as_str()),
        access,
        refresh,
        expiry: Instant::now() + Duration::from_secs(ttl),
        // A refresh response can omit unchanged scopes. Never invalidate a working
        // session just because the original login predates SDK email permission.
        missing_scope: v["scope"].as_str().is_some_and(|scopes| {
            [
                "streaming",
                "user-read-private",
                "user-read-email",
                "user-modify-playback-state",
            ]
            .iter()
            .any(|needed| !scopes.split_whitespace().any(|s| s == *needed))
        }),
    })
}
fn exchange(c: &Client, params: &[(&str, &str)], prior: &str) -> Result<Token, String> {
    let r = c
        .post("https://accounts.spotify.com/api/token")
        .form(params)
        .send()
        .map_err(|_| NETWORK)?;
    if r.status().is_server_error() {
        return Err(NETWORK.into());
    }
    let v: Value = r.json().map_err(|_| NETWORK)?;
    decoded(&v, prior)
}
fn remember(t: &Token, prior: &str, b: &Bus) {
    if t.refresh.is_empty()
        || (t.refresh != prior
            && set_generic_password(SERVICE, CLIENT_ID, t.refresh.as_bytes()).is_err())
    {
        b.send(Event::Error(STORE_ERROR.into()))
    }
}
fn refresh(c: &Client, prior: &str, b: &Bus) -> Result<Token, String> {
    if prior.is_empty() {
        return Err(EXPIRED.into());
    }
    let result = exchange(
        c,
        &[
            ("grant_type", "refresh_token"),
            ("client_id", CLIENT_ID),
            ("refresh_token", prior),
        ],
        prior,
    );
    match &result {
        Ok(t) => remember(t, prior, b),
        Err(e) if e == EXPIRED => forget()?,
        _ => (),
    }
    result
}
fn http_error(code: u16) -> String {
    match code {
        401 => EXPIRED.into(),
        403 => "Spotify bu işlem için erişim vermedi.".into(),
        404 => "Spotify bu içeriğe veya cihaza ulaşamadı.".into(),
        429 => "Spotify istek sınırına ulaştı. Biraz sonra tekrar dene.".into(),
        n => format!("Spotify isteği tamamlanamadı ({n})."),
    }
}
const SCOPE_ERROR: &str = "Spotify izni eksik. İzinleri yenile.";
const BAD_DATA: &str = "Spotify beklenen veriyi döndürmedi. Tekrar dene.";

fn request(r: reqwest::blocking::RequestBuilder, auth: &str) -> Result<Value, String> {
    let (client, req) = r
        .bearer_auth(auth)
        .header(reqwest::header::ACCEPT, "application/json")
        .header(reqwest::header::ACCEPT_ENCODING, "identity")
        .build_split();
    let mut req = req.map_err(|_| NETWORK)?;
    if matches!(
        *req.method(),
        reqwest::Method::PUT | reqwest::Method::POST | reqwest::Method::DELETE
    ) && req.body().is_none()
    {
        req.headers_mut().insert(
            reqwest::header::CONTENT_LENGTH,
            reqwest::header::HeaderValue::from_static("0"),
        );
    }
    // Only reads consume JSON. Successful playback and library commands
    // acknowledge via status alone, including 200 OK with plain text.
    let read = req.method() == reqwest::Method::GET;
    let response = client.execute(req).map_err(|_| NETWORK)?;
    let status = response.status();
    if !status.is_success() {
        if status.as_u16() == 403 {
            let challenge = response
                .headers()
                .get(reqwest::header::WWW_AUTHENTICATE)
                .and_then(|v| v.to_str().ok())
                .is_some_and(|s| s.contains("insufficient_scope"));
            let message = response
                .json::<Value>()
                .ok()
                .and_then(|v| v["error"]["message"].as_str().map(str::to_ascii_lowercase));
            if challenge
                || message.is_some_and(|msg| msg.contains("insufficient") && msg.contains("scope"))
            {
                return Err(SCOPE_ERROR.into());
            }
        }
        return Err(http_error(status.as_u16()));
    }
    if response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("text/html"))
    {
        return Err("Spotify yerine bir web sayfası döndü. Ağ bağlantını kontrol et.".into());
    }
    if !read || matches!(status.as_u16(), 204 | 205) {
        return Ok(Value::Null);
    }
    let bytes = response.bytes().map_err(|_| NETWORK)?;
    let data = bytes
        .strip_prefix(&[0xef, 0xbb, 0xbf])
        .unwrap_or(&bytes)
        .trim_ascii();
    if data.is_empty() {
        return Err(BAD_DATA.into());
    }
    serde_json::from_slice(data).map_err(|_| BAD_DATA.into())
}

fn saved_request(
    c: &Client,
    base: &str,
    auth: &str,
    source: &Source,
    change: Option<bool>,
) -> Result<bool, String> {
    let uri = source.uri().ok_or("Spotify bağlantısı eksik.")?;
    let url = format!("{base}/me/library");
    let req = match change {
        Some(true) => c.put(url),
        Some(false) => c.delete(url),
        None => c.get(format!("{url}/contains")),
    };
    let data = request(req.query(&[("uris", uri)]), auth)?;
    change
        .or_else(|| data[0].as_bool())
        .ok_or_else(|| "Kitaplık durumu okunamadı.".into())
}
pub fn user(key: &str, name: &str) -> Option<Item> {
    if !user_id(key) {
        return None;
    }
    Some(Item {
        source: Source::User(key.into()),
        title: if name.is_empty() { key } else { name }.into(),
        detail: format!("Profil · {key}"),
        duration: 0,
        art: String::new(),
        album: String::new(),
        motion_hint: Default::default(),
        explicit: false,
        available: true,
    })
}
fn page(v: &Value, f: &Feed, field: &str, offset: usize) -> Result<Event, String> {
    if field == "item" {
        let item = parse(v).ok_or("Spotify bağlantısı açılamadı.")?;
        return Ok(Event::Data(f.clone(), 1, vec![item], false));
    }
    if field == "all" {
        let items = [
            "tracks",
            "artists",
            "albums",
            "playlists",
            "shows",
            "audiobooks",
        ]
        .iter()
        .flat_map(|k| {
            v[k]["items"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(parse)
        })
        .collect();
        return Ok(Event::Data(f.clone(), 0, items, false));
    }
    let part = if field.is_empty() { v } else { &v[field] };
    let entries = part["items"]
        .as_array()
        .ok_or("Spotify bu listeyi döndürmedi.")?;
    let next = offset + entries.len();
    let more = !entries.is_empty()
        && part["next"].is_string()
        && !matches!(f, Feed::Recent)
        && (!matches!(f, Feed::Search(..) | Feed::New) || next < SEARCH_LIMIT);
    Ok(Event::Data(
        f.clone(),
        next,
        entries.iter().filter_map(parse).collect(),
        more,
    ))
}
fn devices(v: &Value) -> Vec<Device> {
    v["devices"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| {
            let key = text(&d["id"]);
            (id(&key) && d["is_restricted"] != true).then(|| Device {
                id: key,
                name: text(&d["name"]),
                active: d["is_active"] == true,
            })
        })
        .collect()
}
fn api(c: &Client, auth: &str, device: &str, action: &Action, b: &Bus) -> Result<(), String> {
    let read = |path: &str| request(c.get(format!("{API}/{path}")), auth);
    let route = match action {
        Action::Read(f, offset) => {
            let load = |feed: &Feed, at| {
                let (url, field) = query(feed, at)?;
                let v = request(c.get(url), auth)?;
                page(&v, feed, field, at)
            };
            if let Feed::Collection(user @ Source::User(_)) = f
                && *offset == 0
            {
                match load(&Feed::Lookup(user.clone()), 0) {
                    Ok(Event::Data(_, _, mut data, _)) => {
                        if let Some(profile) = data.pop().filter(|p| p.source == *user) {
                            b.send(Event::UserInfo(profile));
                        }
                    }
                    Err(e) if e == EXPIRED || e == http_error(429) => return Err(e),
                    _ => {}
                }
            }
            if let Feed::Search(term, Kind::People) = f {
                // Request the exact ID once. Further pages are catalog searches
                // for playlists, whose owners are indexed by the native UI.
                let key = term.trim_start_matches('@').trim();
                let exact = term.starts_with('@');
                if *offset == 0 && user_id(key) {
                    let mut found = vec![];
                    match load(&Feed::Lookup(Source::User(key.into())), 0) {
                        Ok(Event::Data(_, _, data, _)) => found = data,
                        Err(e) if e == http_error(404) => (),
                        // A display name may not be a valid ID, and some
                        // clients cannot access other users' profile endpoint.
                        Err(e) if exact || e == EXPIRED || e == NETWORK || e == http_error(429) => {
                            return Err(e);
                        }
                        _ => (),
                    }
                    b.send(Event::Data(f.clone(), 1, found, !exact));
                } else if exact || key.is_empty() {
                    b.send(Event::Data(f.clone(), 0, vec![], false));
                } else {
                    let lists = Feed::Search(key.to_owned(), Kind::List);
                    if let Event::Data(_, next, entries, more) =
                        load(&lists, offset.saturating_sub(1))?
                    {
                        b.send(Event::Data(f.clone(), next + 1, entries, more));
                    }
                }
                return Ok(());
            }
            b.send(load(f, *offset)?);
            return Ok(());
        }
        Action::UserImage(key) => {
            let (url, _) = query(&Feed::Lookup(Source::User(key.clone())), 0)?;
            let profile = request(c.get(url), auth)?;
            if let Some(item) = parse(&profile)
                && matches!(&item.source, Source::User(id) if id == key)
            {
                b.send(Event::UserInfo(item));
            }
            return Ok(());
        }
        #[cfg(target_os = "macos")]
        Action::Token(key) => {
            b.send(Event::SdkToken(*key, auth.to_owned()));
            return Ok(());
        }
        Action::BrowserToken(reply) => {
            let _ = reply.try_send(auth.to_owned());
            return Ok(());
        }
        Action::Profile => {
            let v = read("me")?;
            b.send(Event::Profile(Item {
                source: Source::Profile,
                title: text(&v["display_name"]),
                art: picture(&v),
                detail: "Spotify".into(),
                duration: 0,
                album: text(&v["id"]),
                motion_hint: Default::default(),
                explicit: false,
                available: true,
            }));
            return Ok(());
        }
        Action::Devices => {
            b.send(Event::Devices(devices(&read("me/player/devices")?)));
            return Ok(());
        }
        Action::State => {
            let v = read("me/player?additional_types=track,episode")?;
            if v["device"]["id"] == device || v.is_null() {
                b.send(Event::Remote(v))
            } else {
                b.send(Event::Remote(Value::Null))
            }
            return Ok(());
        }
        Action::Saved(source, change) => {
            let value = saved_request(c, API, auth, source, *change)?;
            b.send(Event::Saved(source.clone(), value, change.is_some()));
            return Ok(());
        }
        Action::Play(_) | Action::Requeue(..) | Action::Resume => "play",
        Action::Pause => "pause",
        Action::Next => "next",
        Action::Previous => "previous",
        Action::Volume(_) => "volume",
        Action::Seek(_) => "seek",
        Action::Shuffle(_) => "shuffle",
        Action::Repeat(_) => "repeat",
        _ => return Ok(()),
    };
    if !id(device) {
        return Err("Oynatma cihazı seç.".into());
    }
    let url = format!("{API}/me/player/{route}");
    let req = if matches!(action, Action::Next | Action::Previous) {
        c.post(url)
    } else {
        c.put(url)
    }
    .query(&[("device_id", device)]);
    let req = match action {
        Action::Requeue(uris, position) => req.json(&json!({"uris":uris,"position_ms":position})),
        Action::Play(uris) => req.json(&json!({"uris":uris.iter().take(100).collect::<Vec<_>>()})),
        Action::Seek(ms) => req.query(&[("position_ms", ms)]),
        Action::Volume(p) => req.query(&[("volume_percent", p)]),
        Action::Shuffle(s) => req.query(&[("state", s)]),
        Action::Repeat(n) => req.query(&[("state", ["off", "context", "track"][n % 3])]),
        _ => req,
    };
    request(req, auth)?;
    Ok(())
}
fn authorize_url(state: &str, verifier: &str) -> String {
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    let mut url = Url::parse("https://accounts.spotify.com/authorize").unwrap();
    url.query_pairs_mut().extend_pairs([
        ("client_id", CLIENT_ID),
        ("response_type", "code"),
        ("redirect_uri", REDIRECT),
        ("scope", SCOPES),
        ("code_challenge_method", "S256"),
        ("code_challenge", &challenge),
        ("state", state),
    ]);
    url.into()
}
fn code(path: &str, state: &str) -> Option<String> {
    let u = Url::parse(&format!("{ORIGIN}{path}")).ok()?;
    if u.path() != "/callback"
        || u.query_pairs().any(|(k, _)| k == "error")
        || u.query_pairs().filter(|(k, _)| k == "code").count() != 1
        || u.query_pairs().filter(|(k, _)| k == "state").count() != 1
        || !u.query_pairs().any(|(k, v)| k == "state" && v == state)
    {
        return None;
    }
    u.query_pairs()
        .find(|(k, v)| k == "code" && !v.is_empty())
        .map(|(_, v)| v.into_owned())
}
pub(crate) fn reply(r: Request, status: u16, body: &str) {
    let kind = if r.method() == &Method::Get {
        "text/html; charset=utf-8"
    } else {
        "text/plain; charset=utf-8"
    };
    let mut result = Response::from_string(body).with_status_code(status);
    for (k, v) in [
        ("Content-Type", kind),
        ("Cache-Control", "no-store"),
        ("X-Content-Type-Options", "nosniff"),
        ("X-Frame-Options", "DENY"),
        ("Content-Security-Policy", "frame-ancestors 'none'"),
        ("Referrer-Policy", "no-referrer"),
        ("Cross-Origin-Resource-Policy", "same-origin"),
    ] {
        result.add_header(tiny_http::Header::from_bytes(k, v).unwrap());
    }

    let _ = r.respond(result);
}
pub(crate) fn has(r: &Request, k: &'static str, v: &str) -> bool {
    let mut h = r.headers().iter().filter(|h| h.field.equiv(k));
    h.next().is_some_and(|h| h.value.as_str() == v) && h.next().is_none()
}
fn login(c: &Client, b: &Bus, rx: &mpsc::Receiver<Action>) -> Result<Option<Token>, String> {
    let server =
        Server::http(HOST).map_err(|_| "Yerel Spotify bağlantı noktası 43851 kullanılıyor.")?;
    let (state, verifier) = (random(), random());
    let url = authorize_url(&state, &verifier);
    if !open(&url) {
        return Err("Tarayıcı açılamadı.".into());
    }
    wait_for_callback(
        server,
        &state,
        rx,
        || {
            if !open(&url) {
                b.send(Event::Error("Tarayıcı açılamadı.".into()))
            }
        },
        |value| {
            exchange(
                c,
                &[
                    ("grant_type", "authorization_code"),
                    ("client_id", CLIENT_ID),
                    ("redirect_uri", REDIRECT),
                    ("code", value),
                    ("code_verifier", &verifier),
                ],
                "",
            )
        },
    )
}
fn wait_for_callback(
    server: Server,
    state: &str,
    rx: &mpsc::Receiver<Action>,
    reopen: impl Fn(),
    redeem: impl FnOnce(&str) -> Result<Token, String>,
) -> Result<Option<Token>, String> {
    let start = Instant::now();
    loop {
        match rx.try_recv() {
            Ok(Action::Close | Action::Logout) | Err(mpsc::TryRecvError::Disconnected) => {
                return Ok(None);
            }
            Ok(Action::Reopen) => reopen(),
            _ => (),
        }
        if start.elapsed() > Duration::from_secs(LOGIN_SECS) {
            return Err("Spotify girişi zaman aşımına uğradı.".into());
        }
        let Some(r) = server
            .recv_timeout(Duration::from_millis(150))
            .map_err(|_| "Oturum sunucusu durdu.")?
        else {
            continue;
        };
        let path = r.url().to_owned();
        if r.method() != &Method::Get || !has(&r, "Host", HOST) || !path.starts_with("/callback?") {
            reply(r, 404, "");
            continue;
        }
        let Some(value) = code(&path, state) else {
            reply(r, 400, "Giriş tamamlanamadı. Monify’a dönebilirsin.");
            if let Ok(u) = Url::parse(&format!("{ORIGIN}{path}"))
                && u.query_pairs().filter(|(k, _)| k == "state").count() == 1
                && u.query_pairs().any(|(k, v)| k == "state" && v == state)
                && u.query_pairs().any(|(k, _)| k == "error")
            {
                return Ok(None);
            }
            continue;
        };
        let token = redeem(&value);
        // A click on Cancel during the token request must not save a new session.
        if rx
            .try_iter()
            .any(|a| matches!(a, Action::Close | Action::Logout))
        {
            reply(r, 400, "Giriş iptal edildi.");
            return Ok(None);
        }
        if token.is_ok() {
            reply(r, 200, include_str!("../assets/Connected.html"))
        } else {
            reply(r, 400, "Giriş tamamlanamadı. Monify’a dön.")
        }
        return token.map(Some);
    }
}
// Let the player authenticate even when several library views are loading.
// Keep device selection and playback commands in their original order.
fn next_action(rx: &mpsc::Receiver<Action>, pending: &mut VecDeque<Action>) -> Option<Action> {
    if pending.is_empty() {
        pending.push_back(rx.recv().ok()?);
    }
    pending.extend(rx.try_iter());
    let priority = pending
        .iter()
        .position(|a| matches!(a, Action::Close | Action::Logout))
        .or_else(|| {
            pending.iter().position(|a| match a {
                #[cfg(target_os = "macos")]
                Action::Token(_) => true,
                _ => matches!(a, Action::BrowserToken(_)),
            })
        })
        // Keep transport commands and their target in order, ahead of catalog reads.
        .or_else(|| {
            pending.iter().position(|a| {
                !matches!(
                    a,
                    Action::Read(..)
                        | Action::UserImage(_)
                        | Action::Profile
                        | Action::Saved(..)
                        | Action::Devices
                        | Action::State
                )
            })
        });
    pending.remove(priority.unwrap_or(0))
}
fn serve(b: &Bus, rx: mpsc::Receiver<Action>, restore: bool) -> Result<(), String> {
    let c = client()?;
    let mut token = if restore {
        let Some(prior) = saved()? else { return Ok(()) };
        refresh(&c, &prior, b)?
    } else {
        let Some(t) = login(&c, b, &rx)? else {
            return Ok(());
        };
        remember(&t, "", b);
        t
    };
    b.send(Event::LibraryAccess(token.library));
    b.send(Event::SignedIn {
        missing_scope: token.missing_scope,
    });
    let mut device = String::new();
    let mut pending = VecDeque::new();
    while let Some(action) = next_action(&rx, &mut pending) {
        match action {
            Action::Close => break,
            Action::Logout => {
                forget()?;
                break;
            }
            Action::Target(d) => {
                device = d;
                continue;
            }
            _ => (),
        }
        let mut run = || {
            if Instant::now() >= token.expiry {
                token = refresh(&c, &token.refresh, b)?
            }
            let result = api(&c, &token.access, &device, &action, b);
            if result.as_ref().is_err_and(|e| e == EXPIRED) {
                token = refresh(&c, &token.refresh, b)?;
                return api(&c, &token.access, &device, &action, b);
            }
            result
        };
        let result = run();
        if matches!(action, Action::UserImage(_)) {
            let denied = result
                .as_ref()
                .is_err_and(|e| *e == http_error(403) || *e == http_error(429));
            b.send(Event::AvatarDone(denied));
        }
        if let Err(e) = result {
            if e == EXPIRED {
                return Err(e);
            }
            match action {
                Action::Read(f, _) => b.send(Event::Failed(f, e)),
                #[cfg(target_os = "macos")]
                Action::Token(k) => b.send(Event::SdkToken(k, String::new())),
                Action::BrowserToken(_) => (), // Dropping the reply closes the receiver.
                Action::Play(_) | Action::Resume => b.send(Event::PlaybackFailed {
                    device: device.clone(),
                    uri: if let Action::Play(ids) = action {
                        ids.into_iter().next()
                    } else {
                        None
                    },
                    error: e,
                }),
                // A read-only heart lookup must not raise a global alert on
                // navigation or track changes. Explicit saves always report errors.
                Action::Saved(_, None) | Action::State | Action::Profile | Action::UserImage(_) => {
                }
                Action::Saved(source, Some(_)) => {
                    let error = if matches!(source, Source::Playlist(_)) && e == http_error(403) {
                        "Spotify liste değişikliğini reddetti. Oynatma cihazı ekranından izinleri yenileyebilirsin.".into()
                    } else {
                        e
                    };
                    b.send(Event::SaveFailed(source, error == SCOPE_ERROR, error));
                }
                Action::Devices => b.send(Event::DevicesFailed(e)),
                _ => b.send(Event::Error(e)),
            }
        }
    }
    Ok(())
}
pub fn connect(b: Bus, restore: bool) -> Handle {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        if let Err(e) = serve(&b, rx, restore) {
            b.send(Event::LoginFailed(e))
        }
        b.send(Event::SignedOut)
    });
    tx
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn callback_requires_unique_state() {
        assert_eq!(code("/callback?code=c&state=a", "a").as_deref(), Some("c"));
        for u in [
            "/callback?code=c&state=a&state=b",
            "/callback?state=a&code=1&code=2",
            "/callback?state=a&code=1&error=invalid",
            "/callback?code=c",
            "/c?code=c&state=a",
            "/callback?error=access_denied&state=a",
        ] {
            assert!(code(u, "a").is_none())
        }
        assert!(authorize_url("abc", "def").contains("code_challenge_method=S256"));
    }
    #[test]
    fn login_listener_accepts_only_the_pending_redirect_and_exits() {
        let server = Server::http("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.server_addr());
        let (_tx, rx) = mpsc::channel();
        let handler = thread::spawn(move || {
            wait_for_callback(
                server,
                "nonce",
                &rx,
                || {},
                |code| {
                    assert_eq!(code, "answer");
                    decoded(
                        &json!({"access_token":"fake-access","refresh_token":"fake-refresh"}),
                        "",
                    )
                },
            )
        });
        let c = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(2))
            .build()
            .unwrap();
        let request = |path: &str| c.get(format!("{url}{path}")).header("Host", HOST);
        for (path, status) in [
            ("/token", 404),
            ("/", 404),
            ("/callback?code=other&state=foreign", 400),
            ("/callback?error=denied&state=stale&state=nonce", 400),
        ] {
            assert_eq!(request(path).send().unwrap().status(), status);
        }
        let response = request("/callback?code=answer&state=nonce").send().unwrap();
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()["Cache-Control"], "no-store");
        assert!(
            response.headers()["Content-Type"]
                .to_str()
                .unwrap()
                .starts_with("text/html")
        );
        let body = response.text().unwrap();
        assert!(body.contains("Spotify hesabın bağlandı"));
        assert!(!body.contains("fake-") && !body.contains("answer"));
        let token = handler.join().unwrap().unwrap().unwrap();
        assert_eq!(token.refresh, "fake-refresh");
    }
    #[test]
    fn cancel_during_token_exchange_discards_the_session() {
        let server = Server::http("127.0.0.1:0").unwrap();
        let url = format!(
            "http://{}/callback?code=answer&state=nonce",
            server.server_addr()
        );
        let (tx, rx) = mpsc::channel();
        let handler = thread::spawn(move || {
            wait_for_callback(
                server,
                "nonce",
                &rx,
                || {},
                |_| {
                    tx.send(Action::Close).unwrap();
                    decoded(
                        &json!({"access_token":"fake-access","refresh_token":"fake-refresh"}),
                        "",
                    )
                },
            )
        });
        let c = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(2))
            .build()
            .unwrap();
        let response = c.get(url).header("Host", HOST).send().unwrap();
        assert_eq!(response.status(), 400);
        assert!(handler.join().unwrap().unwrap().is_none());
    }
    #[test]
    fn parses_both_playlist_formats() {
        let v = json!({"type":"track","id":"123abc","name":"Deneme"});
        assert_eq!(parse(&json!({"item":v})), parse(&json!({"track":v})));
        assert!(parse(&json!({"item":null})).is_none());
        assert!(!art_url("https://i.scdn.co.example.org/a"));
        assert!(!art_url("http://127.0.0.1/a"));
    }
    #[test]
    fn spoken_feeds_use_separate_library_catalog_and_collection_endpoints() {
        for (feed, path) in [
            (Feed::Shows, "/v1/me/shows"),
            (Feed::Books, "/v1/me/audiobooks"),
            (
                Feed::Collection(Source::Show("S".into())),
                "/v1/shows/S/episodes",
            ),
            (
                Feed::Collection(Source::Book("B".into())),
                "/v1/audiobooks/B/chapters",
            ),
        ] {
            let (url, field) = query(&feed, 50).unwrap();
            assert_eq!(url.path(), path);
            assert!(field.is_empty());
            assert!(url.query_pairs().any(|(k, v)| k == "offset" && v == "50"));
        }
        let show = json!({"id":"S","name":"S","type":"show","publisher":"Studio"});
        let book = json!({"id":"B","name":"B","type":"audiobook","authors":[{"name":"Yazar"}]});
        assert_eq!(parse(&json!({"show":show})), parse(&show));
        assert_eq!(parse(&json!({"audiobook":book})), parse(&book));
        let v = json!({"shows":{"items":[show]},"audiobooks":{"items":[book]}});
        for (kind, source, parameter) in [
            (Kind::Show, Source::Show("S".into()), "show"),
            (Kind::Book, Source::Book("B".into()), "audiobook"),
        ] {
            let f = Feed::Search("Türkçe & English".into(), kind);
            let (url, field) = query(&f, 0).unwrap();
            assert_eq!(url.path(), "/v1/search");
            assert!(
                url.query_pairs()
                    .any(|(k, v)| k == "type" && v == parameter)
            );
            assert!(
                matches!(page(&v,&f,field,0),Ok(Event::Data(_,1,items,false)) if items[0].source == source)
            );
        }
        let f = Feed::Search("Örnek".into(), Kind::All);
        let (url, field) = query(&f, 0).unwrap();
        assert!(
            url.query_pairs()
                .any(|(k, v)| k == "type" && v.split(',').any(|t| t == "audiobook"))
        );
        assert!(matches!(page(&v,&f,field,0),Ok(Event::Data(_,_,items,false)) if items.len()==2));
        assert!(
            matches!(page(&json!({"items":[]}),&Feed::Books,"",0),Ok(Event::Data(_,0,items,false)) if items.is_empty())
        );
        assert!(page(&json!({"error":{}}), &Feed::Shows, "", 0).is_err());
    }

    #[test]
    fn spoken_items_respect_the_playable_uri_and_account_restrictions() {
        let episode =
            json!({"type":"episode","id":"EP","show":{"name":"Show","type":"show","id":"S"}});
        let parsed = parse(&episode).unwrap();
        assert_eq!(parsed.source, Source::Episode("EP".into()));
        assert_eq!(parsed.detail, "Show");
        let chapter =
            json!({"type":"chapter","id":"C","uri":"spotify:episode:EP","is_playable":true});
        let t = parse(&chapter).unwrap();
        assert_eq!(t.source.uri().as_deref(), Some("spotify:episode:EP"));
        assert!(t.playable() && t.available);
        let locked =
            json!({"type":"chapter","id":"X","restrictions":{"reason":"payment_required"}});
        let unavailable = json!({"type":"episode","id":"Y","is_playable":false});
        let f = Feed::Collection(Source::Book("B".into()));
        let v = json!({"items":[null,locked,chapter,unavailable],"next":"more"});
        let Event::Data(_, next, items, more) = page(&v, &f, "", 1).unwrap() else {
            panic!()
        };
        assert!(more);
        assert_eq!(next, 5);
        assert_eq!(
            items.iter().map(|t| t.available).collect::<Vec<_>>(),
            [false, true, false]
        );
    }

    #[test]
    fn search_and_new_releases_are_catalog_queries() {
        let (u, _) = query(&Feed::Search("A & B".into(), Kind::Song), 10).unwrap();
        assert_eq!(u.path(), "/v1/search");
        assert!(u.query_pairs().any(|(k, v)| k == "q" && v == "A & B"));
        let (u, f) = query(&Feed::New, 0).unwrap();
        assert_eq!(f, "albums");
        assert!(u.as_str().contains("tag%3Anew"));
        assert!(query(&Feed::Collection(Source::Playlist("../a".into())), 0).is_err());
    }
    #[test]
    fn last_search_page_respects_the_catalog_limit() {
        let f = Feed::Search("song".into(), Kind::Song);
        let (url, field) = query(&f, 999).unwrap();
        assert!(url.query_pairs().any(|(k, v)| k == "limit" && v == "1"));
        let v = json!({"tracks":{"items":[null],"next":"more"}});
        assert!(matches!(
            page(&v, &f, field, 999),
            Ok(Event::Data(_, 1000, _, false))
        ));
        assert!(query(&f, 1000).is_err());
    }
    #[test]
    #[cfg(target_os = "macos")]
    fn sdk_sign_in_precedes_library_fetches_without_reordering_controls() {
        let (tx, rx) = mpsc::channel();
        let mut pending = VecDeque::new();
        for a in [
            Action::Profile,
            Action::Target("mac".into()),
            Action::Resume,
            #[cfg(target_os = "macos")]
            Action::Token(1),
        ] {
            tx.send(a).unwrap();
        }
        assert!(matches!(
            next_action(&rx, &mut pending),
            Some(Action::Token(1))
        ));
        assert!(matches!(
            next_action(&rx, &mut pending),
            Some(Action::Target(_))
        ));
        assert!(matches!(
            next_action(&rx, &mut pending),
            Some(Action::Resume)
        ));
        assert!(matches!(
            next_action(&rx, &mut pending),
            Some(Action::Profile)
        ));
        tx.send(Action::Devices).unwrap();
        tx.send(Action::Logout).unwrap();
        assert!(matches!(
            next_action(&rx, &mut pending),
            Some(Action::Logout)
        ));
    }
    #[test]
    fn sdk_scopes_are_requested_without_discarding_old_sessions() {
        let auth = Url::parse(&authorize_url("state", "verifier")).unwrap();
        let scopes = auth.query_pairs().find(|(k, _)| k == "scope").unwrap().1;
        for name in [
            "streaming",
            "user-read-email",
            "user-read-private",
            "user-modify-playback-state",
            "playlist-modify-public",
            "user-follow-read",
            "user-follow-modify",
        ] {
            assert!(scopes.split_whitespace().any(|s| s == name));
        }
        for (scope, missing) in [
            (json!(SCOPES), false),
            (Value::Null, false),
            (json!("streaming user-read-private"), true),
        ] {
            let t = decoded(&json!({"access_token":"ok","scope":scope}), "prior").unwrap();
            assert_eq!(t.missing_scope, missing);
            assert_eq!(t.refresh, "prior");
        }
    }
    #[test]
    fn refresh_keeps_or_rotates_only_with_valid_response() {
        let old = decoded(&json!({"access_token":"a","expires_in":3600}), "prior").unwrap();
        assert_eq!(old.refresh, "prior");
        assert!(old.expiry > Instant::now() + Duration::from_secs(3500));
        let rotated =
            decoded(&json!({"access_token":"a","refresh_token":"next"}), "prior").unwrap();
        assert_eq!(rotated.refresh, "next");
        assert!(decoded(&json!({"error":"invalid_grant"}), "prior").is_err_and(|e| e == EXPIRED));
        assert!(decoded(&json!({"error":"temporary"}), "prior").is_err_and(|e| e != EXPIRED));
    }
    #[test]
    fn search_keeps_market_restrictions_and_pagination() {
        let song = json!({"type":"track","id":"t","name":"Örnek","is_playable":false,"explicit":true,"album":{"name":"Albüm"}});
        let v = json!({"tracks":{"items":[null,song],"next":"more"},"artists":{"items":[{"type":"artist","id":"a","name":"İsim"}]}});
        let f = Feed::Search("ş".into(), Kind::Song);
        let Event::Data(_, offset, items, more) = page(&v, &f, "tracks", 10).unwrap() else {
            panic!()
        };
        assert_eq!(offset, 12);
        assert!(more);
        assert_eq!(items[0].album, "Albüm");
        assert!(items[0].explicit && !items[0].available);
        let Event::Data(_, _, all, more) = page(&v, &f, "all", 0).unwrap() else {
            panic!()
        };
        assert!(!more);
        assert_eq!(all.len(), 2);
    }
    #[test]
    fn spotify_links_are_limited_to_known_entities() {
        let t = Source::Track("abc".into());
        assert_eq!(link("spotify:track:abc"), Some(t.clone()));
        assert_eq!(
            link("https://open.spotify.com/intl-tr/track/abc?si=1"),
            Some(t)
        );
        assert!(link("https://open.spotify.com.invalid/album/abc").is_none());
        assert!(link("spotify:track:abc/def").is_none());
    }
    #[test]
    fn device_picker_drops_restricted_devices() {
        let list = devices(&json!({"devices":[{"name":"n","id":"123","is_active":true},
            {"name":"x","id":"456","is_restricted":true},{"name":"missing id"}]}));
        assert_eq!(list.len(), 1);
        assert!(list[0].active);
    }
    #[test]
    #[ignore = "uses a separate disposable macOS Keychain item"]
    #[cfg(target_os = "macos")]
    fn keychain_round_trip() {
        let service = format!("{}.test.{}", SERVICE, random());
        set_generic_password(&service, "test", b"temporary").unwrap();
        let first = get_generic_password(&service, "test");
        let rotated = set_generic_password(&service, "test", b"rotated");
        let second = get_generic_password(&service, "test");
        delete_generic_password(&service, "test").unwrap();
        assert_eq!(first.unwrap(), b"temporary");
        rotated.unwrap();
        assert_eq!(second.unwrap(), b"rotated");
        assert_eq!(
            get_generic_password(&service, "test").unwrap_err().code(),
            -25300
        )
    }
}
#[cfg(test)]
mod wire_tests {
    use super::*;
    #[test]
    fn library_grants_are_separate_from_playback_access() {
        let source = Source::Playlist("p".into());
        let scope = SCOPES.replace("playlist-modify-public", "");
        let old = decoded(&json!({"access_token":"ok","scope":scope}), "old").unwrap();
        assert!(!old.missing_scope);
        assert!(old.library.needs_renewal(&source));
        assert!(!old.library.needs_renewal(&Source::Track("t".into())));
        let current = LibraryAccess::from_scope(Some(SCOPES));
        assert!(!current.needs_renewal(&source));
        assert!(!current.needs_renewal(&Source::Artist("a".into())));
        assert!(!LibraryAccess::from_scope(None).needs_renewal(&source));
    }

    #[test]
    fn playlist_commands_accept_success_bodies_and_enforce_get_json() {
        let server = Server::http("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.server_addr());
        let worker = thread::spawn(move || {
            for (verb, status, body) in [
                ("GET", 200, "\u{feff} [false] "),
                ("PUT", 200, "OK"),
                ("GET", 200, "[true]"),
                ("DELETE", 200, "  "),
                ("GET", 200, "bad data"),
                (
                    "PUT",
                    403,
                    r#"{"error":{"status":403,"message":"Insufficient client scope"}}"#,
                ),
                ("PUT", 403, "{}"),
                ("PUT", 429, ""),
            ] {
                let r = server
                    .recv_timeout(Duration::from_secs(4))
                    .unwrap()
                    .unwrap();
                assert_eq!(r.method().as_str(), verb);
                let path = if verb == "GET" {
                    "/me/library/contains"
                } else {
                    "/me/library"
                };
                let parsed = Url::parse(&format!("http://localhost{}", r.url())).unwrap();
                assert_eq!(parsed.path(), path);
                assert_eq!(parsed.query_pairs().count(), 1);
                assert_eq!(
                    parsed.query_pairs().next().unwrap().1,
                    "spotify:playlist:Test123"
                );
                r.respond(Response::from_string(body).with_status_code(status))
                    .unwrap();
            }
        });
        let c = Client::builder().no_proxy().build().unwrap();
        let source = Source::Playlist("Test123".into());
        let call = |flag| saved_request(&c, &url, "fixture", &source, flag);
        assert_eq!(call(None), Ok(false));
        assert_eq!(call(Some(true)), Ok(true));
        assert_eq!(call(None), Ok(true));
        assert_eq!(call(Some(false)), Ok(false));
        assert_eq!(call(None).unwrap_err(), BAD_DATA);
        assert_eq!(call(Some(true)).unwrap_err(), SCOPE_ERROR);
        assert_eq!(call(Some(true)).unwrap_err(), http_error(403));
        assert_eq!(call(Some(true)).unwrap_err(), http_error(429));
        worker.join().unwrap()
    }

    #[test]
    fn mutations_have_correct_lengths() {
        let s = Server::http("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", s.server_addr());
        let worker = thread::spawn(move || {
            for i in 0..4 {
                let mut req = s.recv_timeout(Duration::from_secs(4)).unwrap().unwrap();
                let length = req
                    .headers()
                    .iter()
                    .find(|h| h.field.equiv("Content-Length"))
                    .unwrap()
                    .value
                    .as_str()
                    .parse::<usize>()
                    .unwrap();
                let mut data = vec![];
                req.as_reader().read_to_end(&mut data).unwrap();
                assert_eq!(length, data.len());
                assert_eq!(length > 0, i == 3);
                req.respond(Response::empty(204)).unwrap();
            }
        });
        let c = Client::builder().no_proxy().build().unwrap();
        for req in [
            c.put(&url),
            c.post(&url),
            c.delete(&url),
            c.put(&url).json(&json!({"uris":["spotify:track:test"]})),
        ] {
            request(req, "test").unwrap();
        }
        worker.join().unwrap()
    }
    #[test]
    fn playlist_owner_id_is_resolved_without_opening_links() {
        for (owner, expected) in [
            (json!({"uri":"spotify:user:ali.one"}), "ali.one"),
            (
                json!({"external_urls":{"spotify":"https://open.spotify.com/user/ali.two"}}),
                "ali.two",
            ),
            (json!({"uri":"spotify:artist:test"}), ""),
            (
                json!({"external_urls":{"spotify":"https://example.com/user/ali"}}),
                "",
            ),
        ] {
            let t = parse(&json!({"type":"playlist","id":"mix","owner":owner})).unwrap();
            assert_eq!(t.album, expected);
        }
    }

    #[test]
    fn profile_paths_and_empty_results() {
        let user = Source::User("ali.one".into());
        assert_eq!(
            link("https://open.spotify.com/intl-tr/user/ali.one?si=abc"),
            Some(user.clone())
        );
        for bad in [
            "spotify:user:..",
            "spotify:user:a/b",
            "spotify:user:%2f",
            "spotify:user:",
        ] {
            assert_eq!(link(bad), None);
        }
        let (url, field) = query(&Feed::Lookup(user.clone()), 0).unwrap();
        assert_eq!(url.path(), "/v1/users/ali.one");
        assert_eq!(field, "item");
        let (url, _) = query(&Feed::Collection(user), 0).unwrap();
        assert_eq!(url.path(), "/v1/users/ali.one/playlists");
    }
}
