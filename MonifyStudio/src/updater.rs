// Only GitHub metadata chooses a version and asset id. Never execute a URL from JSON.
use reqwest::blocking::Client;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::{
    io::{Read, Write},
    path::{Path, PathBuf},
    time::Duration,
};
const FILE: &str = "Monify-Setup-x64.exe";
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    id: u64,
    name: String,
    size: u64,
    digest: Option<String>,
}
struct Offer {
    version: String,
    asset: Asset,
}
fn version(s: &str) -> Option<[u32; 3]> {
    let mut fields = s.strip_prefix('v').unwrap_or(s).split('.');
    let mut result = [0; 3];
    for part in &mut result {
        let f = fields.next()?;
        if f.is_empty()
            || !f.bytes().all(|b| b.is_ascii_digit())
            || (f.len() > 1 && f.starts_with('0'))
        {
            return None;
        }
        *part = f.parse().ok()?;
    }
    fields.next().is_none().then_some(result)
}
struct Source {
    base: String,
    token: Option<String>,
}
impl Source {
    fn request(&self, path: &str, accept: &str, secs: u64) -> Result<reqwest::blocking::Response> {
        let builder = Client::builder();
        #[cfg(any(test, monify_integration))]
        let builder = builder.no_proxy();
        let client = builder
            .user_agent("Monify-updater")
            .connect_timeout(Duration::from_secs(5))
            .timeout(Duration::from_secs(secs))
            .redirect(reqwest::redirect::Policy::none())
            .build()?;
        let mut q = client
            .get(format!("{}{path}", self.base))
            .header("Accept", accept);
        if let Some(token) = &self.token {
            q = q.bearer_auth(token)
        }
        let mut r = q.send()?;
        if r.status().is_redirection() {
            let u = reqwest::Url::parse(
                r.headers()
                    .get("location")
                    .ok_or("missing redirect")?
                    .to_str()?,
            )?;
            if u.scheme() != "https"
                || !u
                    .host_str()
                    .is_some_and(|h| h.ends_with(".githubusercontent.com"))
            {
                return Err("unexpected CDN".into());
            }
            // Deliberately start a new request without Authorization.
            r = client.get(u).send()?;
        }
        if r.status() != reqwest::StatusCode::OK {
            return Err("release unavailable".into());
        }
        Ok(r)
    }
    fn latest(&self, current: &str) -> Result<Option<Offer>> {
        let r = self.request("/latest", "application/vnd.github+json", 12)?;
        let release: Release = serde_json::from_reader(r.take(2_000_000))?;
        if release.draft
            || release.prerelease
            || version(&release.tag_name).ok_or("bad tag")?
                <= version(current).ok_or("bad version")?
        {
            return Ok(None);
        }
        Ok(release
            .assets
            .into_iter()
            .find(|a| {
                a.name == FILE
                    && (1..=300_000_000).contains(&a.size)
                    && a.digest
                        .as_deref()
                        .and_then(|s| s.strip_prefix("sha256:"))
                        .is_some_and(|s| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit()))
            })
            .map(|asset| Offer {
                version: release.tag_name,
                asset,
            }))
    }
    fn download(
        &self,
        asset: &Asset,
        root: &Path,
        mut progress: impl FnMut(u8),
    ) -> Result<PathBuf> {
        let mut r = self.request(
            &format!("/assets/{}", asset.id),
            "application/octet-stream",
            300,
        )?;
        std::fs::create_dir_all(root)?;
        let path = root.join(format!("monify-{:032x}.exe", rand::random::<u128>()));
        let mut f = std::fs::File::create_new(&path)?;
        let result = (|| -> Result<()> {
            let mut hash = Sha256::new();
            let mut buf = [0; 65536];
            let mut total = 0u64;
            let mut last = 0;
            loop {
                let n = r.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                total += n as u64;
                if total > asset.size {
                    return Err("oversize".into());
                }
                hash.update(&buf[..n]);
                f.write_all(&buf[..n])?;
                let percent = (total * 100 / asset.size).min(99) as u8;
                if percent != last {
                    progress(percent);
                    last = percent;
                }
            }
            if total != asset.size
                || asset.digest.as_ref() != Some(&format!("sha256:{:x}", hash.finalize()))
            {
                return Err("integrity".into());
            }
            f.sync_all()?;
            Ok(())
        })();
        drop(f);
        if let Err(e) = result {
            let _ = std::fs::remove_file(path);
            return Err(e);
        }
        progress(100);
        Ok(path)
    }
}

#[cfg(windows)]
mod ui {
    use super::*;
    use crate::{Canvas, Prefs, Skin};
    use rust_glass::prelude::*;
    use std::sync::mpsc;
    enum State {
        Hidden,
        Available(Offer),
        Progress(u8),
        Ready(PathBuf),
        Failed,
    }
    #[derive(Default)]
    pub(crate) struct Updates {
        rx: Option<mpsc::Receiver<State>>,
        state: Option<State>,
        pub exiting: bool,
    }
    fn source() -> Source {
        #[cfg(monify_integration)]
        return Source {
            base: "http://127.0.0.1:39177/releases".into(),
            token: None,
        };
        #[cfg(not(monify_integration))]
        Source {
            base: "https://api.github.com/repos/monartd/Monify/releases".into(),
            token: crate::mac::github_token(),
        }
    }
    impl Updates {
        fn worker(&mut self, ctx: &Context, work: impl FnOnce(&dyn Fn(State)) + Send + 'static) {
            let (tx, rx) = mpsc::channel();
            self.rx = Some(rx);
            let wake = ctx.waker();
            std::thread::spawn(move || {
                work(&|msg| {
                    if tx.send(msg).is_ok()
                        && let Some(w) = &wake
                    {
                        w.wake()
                    }
                })
            });
        }
        pub fn start(&mut self, ctx: &Context) {
            self.worker(ctx, |send| {
                let check = source().latest(env!("CARGO_PKG_VERSION"));
                #[cfg(monify_integration)]
                eprintln!(
                    "Local release check: {:?}",
                    check.as_ref().map(|item| item.is_some())
                );
                if let Ok(Some(offer)) = check {
                    send(State::Available(offer))
                }
            })
        }
        pub fn draw(&mut self, ctx: &mut Context, skin: Skin, prefs: &Prefs) {
            if let Some(rx) = &self.rx {
                for msg in rx.try_iter() {
                    self.state = Some(msg)
                }
            }
            if let Some(State::Ready(path)) = &self.state {
                if prefs.save().is_ok()
                    && std::process::Command::new(path)
                        .arg("--update")
                        .arg(std::process::id().to_string())
                        .spawn()
                        .is_ok()
                {
                    self.exiting = true;
                    ctx.host_commands
                        .push(rust_glass::context::HostCommand::Close);
                    self.state = None;
                    return;
                }
                self.state = Some(State::Failed);
            }
            let Some(state) = self.state.as_ref() else {
                return;
            };
            let msg = match state {
                State::Available(o) => format!("Monify {} hazır", o.version),
                State::Progress(n) => format!("Güncelleme indiriliyor  %{n}"),
                State::Failed => "Güncelleme başarısız. Mevcut sürüm korunuyor.".into(),
                _ => return,
            };
            let clip = ctx.screen;
            let layer = ctx.layer(Id::new("monify-update"), Order::Toast);
            let u = &mut Canvas {
                c: ctx,
                skin,
                clip,
                layer,
                mask: 0,
            };
            let x = (clip.width() - 514.) / 2.;
            let panel = rect(x, 12., 514., 66.);
            u.fill(panel, 18., skin.surface);
            u.stroke(panel, 18., Color::white(0.25));
            u.text(
                rect(
                    x + 16.,
                    23.,
                    if matches!(state, State::Available(_)) {
                        272.
                    } else {
                        390.
                    },
                    40.,
                ),
                &msg,
                15.,
                Weight::Bold,
                skin.text,
            );
            if let State::Progress(n) = state {
                u.fill(
                    rect(x + 16., 65., 4.82 * f32::from(*n), 4.),
                    2.,
                    skin.accent,
                );
                return;
            }
            if matches!(state, State::Available(_))
                && u.button(rect(x + 286., 26., 111., 36.), "Güncelle", true)
            {
                let Some(State::Available(offer)) = self.state.take() else {
                    return;
                };
                self.state = Some(State::Progress(0));
                self.worker(u.c, move |send| {
                    let root = crate::setup::cache();
                    let result = root.and_then(|dir| {
                        source()
                            .download(&offer.asset, &dir, |n| send(State::Progress(n)))
                            .ok()
                    });
                    send(result.map_or(State::Failed, State::Ready))
                })
            } else if u.button(rect(x + 405., 26., 95., 36.), "Kapat", false) {
                self.state = Some(State::Hidden)
            }
        }
    }
}
#[cfg(windows)]
pub(crate) use ui::Updates;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn strict_release_order() {
        assert!(version("v0.10.0") > version("0.9.9"));
        for tag in ["v0.9", "1.0.0-alpha", "01.1.1", "v1.0.1.8", "+1.0.0"] {
            assert!(version(tag).is_none())
        }
    }
    #[test]
    fn local_release_and_corruption() {
        use tiny_http::{Response, Server};
        let payload = std::env::var_os("MONIFY_TEST_EXE")
            .map(|p| std::fs::read(p).unwrap())
            .unwrap_or_else(|| vec![55; 220000]);
        let server = Server::http("127.0.0.1:0").unwrap();
        let source = Source {
            base: format!("http://{}/releases", server.server_addr()),
            token: None,
        };
        let root = std::env::temp_dir().join(format!("monify-test-{}", rand::random::<u64>()));
        let hash = format!("sha256:{:x}", Sha256::digest(&payload));
        let data=serde_json::json!({"tag_name":"v0.5.0","draft":false,"prerelease":false,"assets":[{"id":3,"name":FILE,"size":payload.len(),"digest":hash}]}).to_string();
        let thread = std::thread::spawn(move || {
            for _ in 0..2 {
                let r = server.recv().unwrap();
                assert_eq!(r.url(), "/releases/latest");
                r.respond(Response::from_string(&data)).unwrap()
            }
            for mut bytes in [payload.clone(), payload].into_iter().enumerate() {
                if bytes.0 == 1 {
                    bytes.1[0] ^= 1
                }
                let r = server.recv().unwrap();
                assert_eq!(r.url(), "/releases/assets/3");
                r.respond(Response::from_data(bytes.1)).unwrap()
            }
        });
        assert!(source.latest("0.5.0").unwrap().is_none());
        let offer = source.latest("0.4.0").unwrap().unwrap();
        assert_eq!(offer.version, "v0.5.0");
        let mut values = vec![];
        let path = source
            .download(&offer.asset, &root, |p| values.push(p))
            .unwrap();
        assert_eq!(values.last(), Some(&100));
        assert!(values.windows(2).all(|p| p[0] < p[1]));
        assert!(source.download(&offer.asset, &root, |_| {}).is_err());
        thread.join().unwrap();
        assert!(source.latest("0.4.0").is_err());
        std::fs::remove_file(path).unwrap();
        std::fs::remove_dir(root).unwrap();
    }
}
