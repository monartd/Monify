use super::*;

impl Studio {
    // Only a click in the device picker may replace the built-in player.
    fn reset_player(&mut self) {
        #[cfg(target_os = "macos")]
        if self.bus.1.is_some() && self.browser.is_none() {
            mac::stop();
        }
        self.browser = None;
        self.ready = false;
        self.device_id = None;
        self.remote = None;
        self.next_sync = None;
        self.awaiting = None;
        self.player_error = None;
        self.starting = None;
        if self.deck.online() {
            self.deck.stop()
        }
    }

    #[cfg(windows)]
    pub(super) fn start_player(&mut self) {
        self.reset_player();
        // Restoring the session must not open another application on startup.
        if self.pending_play.is_some() && self.bus.1.is_some() {
            self.start_browser()
        }
    }
    #[cfg(target_os = "macos")]
    pub(super) fn start_player(&mut self) {
        self.reset_player();
        self.starting = Some(Instant::now());
        if self.bus.1.is_some() {
            mac::start(
                self.bus.clone(),
                self.prefs.level,
                self.prefs.transition_ms(),
            )
        }
    }

    pub(super) fn start_browser(&mut self) {
        let Some(session) = self.session.clone() else {
            return;
        };
        match browser::Browser::start(
            self.bus.clone(),
            session,
            self.prefs.level,
            self.prefs.transition_ms(),
        ) {
            Ok(tab) => {
                self.reset_player();
                self.browser = Some(tab);
                self.starting = Some(Instant::now());
            }
            Err(msg) => self.notice = Some(msg),
        }
    }

    pub(super) fn choose_remote(&mut self, device: Device) {
        self.reset_player();
        let id = device.id.clone();
        self.remote = Some(device);
        self.next_sync = Some(Instant::now());
        self.set_target(id);
    }

    fn set_target(&mut self, id: String) {
        self.ready = true;
        self.starting = None;
        self.player_error = None;
        self.action(Action::Target(id));
        if let Some(i) = self.pending_play.take() {
            self.play(i)
        }
    }

    pub(super) fn failed_start(&mut self, message: &str) {
        if let Some((source, _)) = self.awaiting.take() {
            self.pending_play = self.deck.queue.iter().position(|t| t.source == source);
        }
        if self.deck.online() {
            self.deck.paused = true;
        }
        self.player_error = Some(message.into());
        self.notice = Some(message.into());
        if self.page != Page::Devices {
            self.go(Page::Devices);
        }
    }

    // A pause acknowledgment can be followed by an older "playing" snapshot.
    // An explicit cloud play stops the local player before requesting playback.
    pub(super) fn ignore_stream_state(&self, paused: bool) -> bool {
        self.deck.player.is_some()
            && !self.deck.online()
            && (paused || self.deck.stamp.elapsed() < Duration::from_secs(2))
    }

    pub(super) fn sdk(&mut self, v: serde_json::Value) {
        if !self.logged || self.remote.is_some() {
            return;
        }
        match v["type"].as_str().unwrap_or_default() {
            "ready" => {
                let Some(key) = v["device_id"].as_str().filter(|k| !k.is_empty()) else {
                    return;
                };
                if self.ready && self.device_id.as_deref() == Some(key) {
                    return;
                }
                self.device_id = Some(key.into());
                self.set_target(key.into());
            }
            "state"
                if self.ready
                    && v["loading"] != true
                    && !self.ignore_stream_state(v["paused"].as_bool().unwrap_or(true)) =>
            {
                if let Some(t) = spotify::parse(&v) {
                    if !self.prefs.shuffle {
                        self.deck.shuffle = v["shuffle"].as_bool().unwrap_or(false);
                    }
                    self.deck.repeat = v["repeat"].as_u64().unwrap_or(0) as usize % 3;
                    self.playing(
                        t,
                        v["paused"].as_bool().unwrap_or(true),
                        v["position"].as_u64().unwrap_or(0),
                    )
                }
            }
            "empty" if self.deck.online() && self.awaiting.is_none() => self.deck.stop(),
            "volume_error" => self.notice = Some("Monify ses düzeyini ayarlayamadı.".into()),
            "autoplay_failed" => {
                if let Some((_, started)) = &mut self.awaiting {
                    *started = None;
                }
                if self.deck.online() {
                    self.deck.paused = true
                }
                self.notice = Some("Çalmayı başlatmak için oynatıcıdaki ses düğmesine bas.".into());
            }
            "activated" => {
                if let Some((_, started @ None)) = &mut self.awaiting {
                    *started = Some(Instant::now());
                }
            }
            "activation_cancelled" => {
                self.awaiting = None;
                self.pending_play = None;
                if self.deck.online() {
                    self.deck.paused = true
                }
            }
            "stalled" | "media_inactive" => {
                let source = self
                    .awaiting
                    .as_ref()
                    .map(|(s, _)| s)
                    .or_else(|| self.deck.current.as_ref().map(|t| &t.source));
                let Some(source) = source else { return };
                let (Source::Track(id) | Source::Episode(id) | Source::Chapter(id)) = source else {
                    return;
                };
                if v["id"].as_str() != Some(id.as_str()) {
                    return;
                }
                if self.awaiting.is_none() {
                    self.pending_play = self.deck.queue.iter().position(|t| &t.source == source);
                }
                self.failed_start("Ses başlamadı. Oynatıcıyı yeniden dene veya tarayıcıda çal.");
            }
            "playback_error" => {
                self.failed_start(if self.missing_scope {
                    "Oynatma için Spotify izinlerini yenile."
                } else {
                    "Parça başlatılamadı. Oynatıcıyı yeniden dene veya tarayıcıda çal."
                });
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
                    "authentication_error" => {
                        "Oynatıcı oturumu doğrulayamadı. Spotify izinlerini yenile."
                    }
                    "closed" => "Oynatıcı bağlantısı kesildi.",
                    _ => "Monify oynatıcıyı başlatamadı. Yeniden dene veya tarayıcıda çal.",
                };
                self.device_id = None;
                self.starting = None;
                self.ready = false;
                if self.pending_play.is_some() || self.awaiting.is_some() || self.deck.online() {
                    self.failed_start(msg);
                } else {
                    self.player_error = Some(msg.into());
                }
                if self.deck.online() {
                    self.deck.stop()
                }
            }
            _ => (),
        }
    }
    pub(super) fn playing(&mut self, mut t: Item, paused: bool, progress: u64) {
        if !self.logged || self.ignore_stream_state(paused) {
            return;
        }
        // Connect and the SDK can describe the same spoken item as an
        // episode or a chapter. Only reconcile a matching ID from our queue.
        if matches!(t.source, Source::Chapter(_) | Source::Episode(_))
            && let Some(queued) = self.deck.queue.iter().find(|q| {
                matches!((&q.source,&t.source),
                    (Source::Chapter(a),Source::Episode(b)) | (Source::Episode(a),Source::Chapter(b)) if a==b)
            })
        {
            t.source.clone_from(&queued.source);
        }
        if let Some((source, started)) = &self.awaiting {
            if started.is_none() || *source != t.source {
                return;
            }
            if !paused && progress > 0 {
                self.awaiting = None;
            }
        }
        if !paused {
            self.eq_preview = None;
        }
        if !paused && progress > 0 {
            self.player_error = None;
            self.pending_play = None;
        }
        if let Some(i) = self.deck.queue.iter().position(|x| x.source == t.source) {
            // Some player events only include an ID. Keep the catalog metadata
            // used for the backdrop when it is missing in the player event.
            let queued = &self.deck.queue[i];
            if t.art.is_empty() {
                t.art.clone_from(&queued.art);
            }
            if t.detail.is_empty() {
                t.detail.clone_from(&queued.detail);
            }
            if t.album.is_empty() {
                t.album.clone_from(&queued.album);
            }
            if t.motion_hint == crate::ambient::MotionHint::Unknown {
                t.motion_hint = queued.motion_hint;
            }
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
        self.deck.remote_clock = self.remote.is_some() && self.awaiting.is_none();
        self.deck.player = None;
        if !paused && progress > 0 {
            self.mix.heard(&t.source);
        }
        self.deck.current = Some(t);
        self.deck.paused = paused;
        self.deck.progress = progress;
        self.deck.stamp = Instant::now();
        if let Some((source, _, _)) = &self.pending_copy {
            if self
                .deck
                .current
                .as_ref()
                .is_none_or(|t| t.source != *source)
            {
                self.pending_copy = None;
            } else if paused && let Some((_, file, _)) = self.pending_copy.take() {
                self.continue_locally(file);
                return;
            }
        }
        if paused
            && let Some((item, idx, _)) = self.pending_local.take()
            && self
                .deck
                .queue
                .get(idx)
                .is_some_and(|t| t.source == item.source)
        {
            self.play(idx)
        }
    }
}
