// Explicit browser output. Only the static shell is public. Its one-use launch
// fragment is exchanged for a per-tab capability, never a cookie or a URL query.
use crate::{
    model::{Bus, Event},
    spotify::{self, Action, Handle, has, random, reply},
};
use serde_json::{Value, json};
use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};
use tiny_http::{Method, Request, Server};

pub struct Browser {
    id: u64,
    live: Arc<AtomicBool>,
    transition: Arc<AtomicU64>,
}

impl Browser {
    pub fn start(bus: Bus, session: Handle, volume: f32, ms: u64) -> Result<Self, String> {
        let server = Server::http("127.0.0.1:0").map_err(|_| "Yerel oynatıcı başlatılamadı.")?;
        let launch = random();
        let url = format!("http://{}/#{launch}", server.server_addr());
        let id = rand::random();
        let live = Arc::new(AtomicBool::new(true));
        let transition = Arc::new(AtomicU64::new(ms));
        let tab = Self {
            id,
            live: live.clone(),
            transition: transition.clone(),
        };
        thread::Builder::new()
            .name("monify-browser".into())
            .spawn(move || {
                serve(
                    server,
                    &launch,
                    &page(volume),
                    &session,
                    &live,
                    &transition,
                    |v| bus.send(Event::Browser(id, v)),
                );
            })
            .map_err(|_| "Yerel oynatıcı başlatılamadı.")?;
        if !spotify::open(&url) {
            return Err("Tarayıcı açılamadı.".into());
        }
        Ok(tab)
    }

    pub fn transition(&self, ms: u64) {
        self.transition.store(ms, Ordering::Relaxed)
    }
    pub fn id(&self) -> u64 {
        self.id
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        // Don't wait for an in-flight network request on the UI thread.
        self.live.store(false, Ordering::Release)
    }
}

fn page(volume: f32) -> String {
    include_str!("../assets/Player.html")
        .replace("connect-src ", "connect-src 'self' ")
        // Keep the SDK inert until the loopback server accepts this tab.
        .replace("<script src=", "<script id=\"sdk\" data-src=")
        .replace("__TRANSITION__", "0")
        .replace("__VOLUME__", &volume.clamp(0., 1.).to_string())
        .replace(
            "window.webkit.messageHandlers.studio",
            include_str!("../assets/Browser.js").trim(),
        )
}

fn serve(
    server: Server,
    launch: &str,
    html: &str,
    session: &Handle,
    live: &AtomicBool,
    transition: &AtomicU64,
    event: impl Fn(Value),
) {
    let host = server.server_addr().to_string();
    let origin = format!("http://{host}");
    let key = random();
    let mut claimed = false;
    let mut deadline = Instant::now() + Duration::from_secs(45);
    // Keep heartbeats and close responsive during OAuth renewal.
    let mut pending: Option<(Request, mpsc::Receiver<String>, Instant)> = None;
    while live.load(Ordering::Acquire) && Instant::now() < deadline {
        if let Some((request, rx, until)) = pending.take() {
            match rx.try_recv() {
                Ok(token) if !token.is_empty() && live.load(Ordering::Acquire) => {
                    reply(request, 200, &token)
                }
                Err(mpsc::TryRecvError::Empty) if Instant::now() < until => {
                    pending = Some((request, rx, until))
                }
                _ => reply(request, 503, ""),
            }
        }
        let mut req = match server.recv_timeout(Duration::from_millis(100)) {
            Ok(Some(r)) if live.load(Ordering::Acquire) && Instant::now() < deadline => r,
            Ok(None) => continue,
            _ => break,
        };
        if !has(&req, "Host", &host) || !req.remote_addr().is_some_and(|a| a.ip().is_loopback()) {
            reply(req, 403, "");
            continue;
        }
        if req.method() == &Method::Get && req.url() == "/" {
            reply(req, 200, html);
            continue;
        }
        if req.method() != &Method::Post
            || !has(&req, "Origin", &origin)
            || !has(&req, "X-Monify", if claimed { &key } else { launch })
            || (!claimed && req.url() != "/claim")
        {
            reply(req, 403, "");
            continue;
        }
        // Allow for background browser timer throttling when playback is paused.
        deadline = Instant::now() + Duration::from_secs(125);
        match req.url() {
            "/claim" if !claimed => {
                claimed = true;
                reply(req, 200, &key);
            }
            "/ping" => reply(req, 200, &transition.load(Ordering::Relaxed).to_string()),
            "/close" => {
                reply(req, 200, "");
                break;
            }
            "/token" if pending.is_none() => {
                let (tx, rx) = mpsc::sync_channel(1);
                if session.send(Action::BrowserToken(tx)).is_err() {
                    reply(req, 503, "");
                    break;
                }
                pending = Some((req, rx, Instant::now() + Duration::from_secs(12)));
            }
            "/event" if matches!(req.body_length(), Some(1..=65536)) => {
                match serde_json::from_reader::<_, Value>(req.as_reader()) {
                    Ok(v) if v["type"].is_string() && live.load(Ordering::Acquire) => {
                        event(v);
                        reply(req, 200, "");
                    }
                    _ => reply(req, 400, ""),
                }
            }
            _ => reply(req, 403, ""),
        }
    }
    if live.load(Ordering::Acquire) {
        event(json!({"type":"closed"}));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::blocking::Client;

    #[test]
    fn only_the_claiming_tab_can_request_tokens_and_relay_events() {
        let server = Server::http("127.0.0.1:0").unwrap();
        let url = format!("http://{}", server.server_addr());
        let launch = random();
        let code = launch.clone();
        let (session, actions) = mpsc::channel();
        let (tx, events) = mpsc::channel();
        let live = Arc::new(AtomicBool::new(true));
        let transition = Arc::new(AtomicU64::new(0));
        let tab = Browser {
            id: 1,
            live: live.clone(),
            transition: transition.clone(),
        };
        let worker = thread::spawn(move || {
            serve(
                server,
                &code,
                &page(0.5),
                &session,
                &live,
                &transition,
                |v| tx.send(v).unwrap(),
            )
        });
        let c = Client::builder()
            .no_proxy()
            .timeout(Duration::from_secs(3))
            .build()
            .unwrap();
        let get = c.get(&url).send().unwrap();
        assert_eq!(get.headers()["Cache-Control"], "no-store");
        assert!(
            get.headers()["Content-Security-Policy"]
                .to_str()
                .unwrap()
                .contains("frame-ancestors 'none'")
        );
        let html = get.text().unwrap();
        assert!(
            html.contains("connect-src 'self'") && html.contains("sdk.scdn.co/spotify-player.js")
        );
        for bad in [
            launch.as_str(),
            "window.webkit.messageHandlers.studio",
            "__VOLUME__",
            "localStorage",
            "sessionStorage",
        ] {
            assert!(!html.contains(bad));
        }

        let post = |path: &str, key: &str| {
            c.post(format!("{url}/{path}"))
                .header("Origin", &url)
                .header("X-Monify", key)
        };
        for bad in [
            post("claim", "invalid"),
            post("claim", &launch).header("Host", "other.example"),
            post("claim", &launch).header("Origin", "https://other.example"),
            c.post(format!("{url}/claim")).header("X-Monify", &launch),
            post("token", &launch),
            c.get(format!("{url}/token")),
        ] {
            let r = bad.send().unwrap();
            assert_eq!(r.status(), 403);
            assert!(!r.headers().contains_key("Access-Control-Allow-Origin"));
        }

        let key = post("claim", &launch)
            .send()
            .unwrap()
            .error_for_status()
            .unwrap()
            .text()
            .unwrap();
        assert_eq!(key.len(), 43);
        assert_ne!(key, launch);
        assert_eq!(post("claim", &launch).send().unwrap().status(), 403);
        assert_eq!(post("token", &launch).send().unwrap().status(), 403);
        assert_eq!(
            post("event", &key).body("oops").send().unwrap().status(),
            400
        );
        assert!(actions.try_recv().is_err());
        let token = post("token", &key);
        let request = thread::spawn(move || token.send().unwrap().text().unwrap());
        let Action::BrowserToken(reply) = actions.recv_timeout(Duration::from_secs(2)).unwrap()
        else {
            panic!()
        };
        tab.transition(3000);
        assert_eq!(post("ping", &key).send().unwrap().text().unwrap(), "3000");
        reply.send("test-token".into()).unwrap();
        assert_eq!(request.join().unwrap(), "test-token");
        let state = json!({"type":"ready","device_id":"test"});
        assert_eq!(
            post("event", &key).json(&state).send().unwrap().status(),
            200
        );
        assert_eq!(events.try_recv().unwrap(), state);

        let token = post("token", &key);
        let request = thread::spawn(move || token.send().ok().and_then(|r| r.text().ok()));
        let Action::BrowserToken(reply) = actions.recv_timeout(Duration::from_secs(2)).unwrap()
        else {
            panic!()
        };
        drop(tab);
        let _ = reply.try_send("late".into());
        assert_ne!(request.join().unwrap().as_deref(), Some("late"));
        worker.join().unwrap();
        assert!(events.try_recv().is_err());
    }
}
