use super::*;

#[derive(Default)]
pub struct Desktop {
    pub preferred: bool,
    pub names: Vec<String>,
    pub finding: Option<Instant>,
    pub retry: Option<Instant>,
    pub awaiting: Option<(Source, Instant)>,
}

fn normalized(name: &str) -> String {
    name.trim()
        .trim_end_matches(".local")
        .replace('’', "'")
        .to_lowercase()
}
impl Desktop {
    pub fn installed() -> bool {
        Path::new("/Applications/Spotify.app/Contents/MacOS/Spotify").is_file()
    }
    pub fn local(&self, list: &[Device]) -> Option<Device> {
        let mut matches = list.iter().filter(|d| {
            d.computer
                && self
                    .names
                    .iter()
                    .any(|name| !name.is_empty() && normalized(name) == normalized(&d.name))
        });
        let first = matches.next()?;
        matches.next().is_none().then(|| first.clone())
    }
}
impl Studio {
    pub fn find_desktop(&mut self) {
        if self.desktop.finding.is_some() {
            return;
        }
        self.desktop.preferred = true;
        self.remote = None;
        self.next_sync = None;
        self.desktop.awaiting = None;
        self.ready = false;
        self.player_error = None;
        self.desktop.finding = Some(Instant::now());
        if let Some(w) = &self.bus.1 {
            w.wake()
        }
        self.notice = Some("Bu Mac’te Spotify’a bağlanılıyor…".into());
        let bus = self.bus.clone();
        thread::spawn(move || {
            let names = ["ComputerName", "LocalHostName"]
                .into_iter()
                .filter_map(|key| {
                    let r = std::process::Command::new("/usr/sbin/scutil")
                        .args(["--get", key])
                        .output()
                        .ok()?;
                    r.status
                        .success()
                        .then(|| String::from_utf8_lossy(&r.stdout).trim().to_owned())
                })
                .collect();
            let ok = std::process::Command::new("/usr/bin/open")
                .args(["-g", "/Applications/Spotify.app"])
                .status()
                .is_ok_and(|v| v.success());
            bus.send(Event::Desktop(names, ok))
        });
    }
    pub fn desktop_failed(&mut self, msg: &str) {
        self.desktop.finding = None;
        self.desktop.retry = None;
        self.desktop.awaiting = None;
        self.player_error = Some(msg.into());
        self.notice = Some(msg.into());
        if self.page != Page::Devices {
            self.go(Page::Devices)
        }
    }
    pub fn device_list(&mut self, list: Vec<Device>) {
        self.devices = list;
        if self.desktop.finding.is_none() {
            return;
        }
        if let Some(d) = self.desktop.local(&self.devices) {
            self.player_error = None;
            self.choose_device(Some(d));
        } else {
            self.desktop.retry = Some(Instant::now() + Duration::from_secs(2))
        }
    }
    pub fn watch_desktop(&mut self, ctx: &mut Context) {
        if let Some(start) = self.desktop.finding {
            if self.pending_play.is_none() && self.page != Page::Devices {
                self.desktop.finding = None;
                self.desktop.retry = None;
            } else if start.elapsed() > Duration::from_secs(16) {
                self.desktop_failed("Spotify masaüstünde aynı hesapla giriş yapıp cihazını seç.");
            } else {
                if self.desktop.retry.is_some_and(|at| at <= Instant::now()) {
                    self.desktop.retry = None;
                    self.action(Action::Devices);
                }
                ctx.request_repaint_after(Duration::from_millis(400))
            }
        }
        if let Some((_, start)) = &self.desktop.awaiting {
            if start.elapsed() > Duration::from_secs(13) {
                self.deck.paused = true;
                self.desktop_failed(
                    "Spotify çalmayı doğrulamadı. Cihazı kontrol edip parçayı yeniden seç.",
                );
            } else {
                ctx.request_repaint_after(Duration::from_millis(500))
            }
        }
    }
}
