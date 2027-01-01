use super::*;
use rust_glass::{
    headless::Headless,
    input::{Event as Input, Key},
};

fn step(h: &mut Headless, app: &mut Studio, keys: &[Input]) {
    h.step(app, 1. / 60., keys)
}
fn click(h: &mut Headless, app: &mut Studio, x: f32, y: f32) {
    step(h, app, &[Input::PointerMoved(vec2(x, y))]);
    step(h, app, &[Input::PointerDown]);
    step(h, app, &[Input::PointerUp]);
    step(h, app, &[])
}

#[test]
fn navigation_and_keyboard_search() {
    let mut h = Headless::new(1280, 800, 1.).unwrap();
    let mut app = Studio::new(Prefs::default());
    app.setup(&mut h.ctx);
    step(&mut h, &mut app, &[]);
    click(&mut h, &mut app, 640., 487.);
    assert!(app.prefs.guest && app.page == Page::Local);
    click(&mut h, &mut app, 952.5, 748.);

    assert_eq!(app.page, Page::Fx);
    click(&mut h, &mut app, 104., 209.);
    assert_eq!(app.page, Page::Themes);
    click(&mut h, &mut app, 327., 58.);
    assert_eq!(app.page, Page::Fx);
    click(&mut h, &mut app, 110., 65.);
    step(&mut h, &mut app, &[Input::Text("Kayıt örneği".into())]);
    assert_eq!(app.query, "Kayıt örneği");
    step(&mut h, &mut app, &[Input::Key(Key::Enter)]);
    assert_eq!(
        app.page,
        Page::Spotify(Feed::Search("Kayıt örneği".into(), Kind::All))
    );
    assert!(app.session.is_none());
}

#[test]
fn narrow_view_and_scroll() {
    let mut h = Headless::new(890, 615, 1.).unwrap();
    let mut app = Studio::new(Prefs::default());
    app.setup(&mut h.ctx);
    step(&mut h, &mut app, &[]);
    click(&mut h, &mut app, 445., 394.);
    click(&mut h, &mut app, 710., 563.);
    assert_eq!(app.page, Page::Fx);
    step(&mut h, &mut app, &[Input::PointerMoved(vec2(431., 348.))]);
    step(&mut h, &mut app, &[Input::Scroll(vec2(0., -160.))]);
    assert!(app.scroll.offset() > 0.);
    click(&mut h, &mut app, 96., 485.);
    assert_eq!(app.page, Page::Settings);
    assert_eq!(app.scroll.offset(), 0.);
}

fn item(n: u64) -> Item {
    Item {
        source: Source::Track(n.to_string()),
        title: format!("Kaynak {n}"),
        detail: "Deneme".into(),
        duration: 156000,
        art: String::new(),
        album: "Albüm".into(),
        motion_hint: Default::default(),
        explicit: false,
        available: true,
    }
}
#[test]
fn cloud_queue_does_not_activate_local_audio() {
    let mut app = Studio::new(Prefs::default());
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    app.logged = true;
    app.ready = true;
    let list = [item(1), item(2), item(3)];
    app.select(list[1].clone(), &list);
    assert!(
        matches!(rx.try_recv(),Ok(Action::Play(ids)) if ids==["spotify:track:2","spotify:track:3"])
    );
    assert!(app.deck.player.is_none());
    app.playing(item(2), false, 1500);
    let mut ctx = Context::new();
    app.events(&mut ctx);
    assert!(app.deck.online());
    assert!(matches!(rx.try_recv(), Ok(Action::Saved(_, None))));
    app.toggle();
    assert!(matches!(rx.try_recv(), Ok(Action::Pause)));
    app.bus.send(Event::SignedOut);
    app.events(&mut ctx);
    assert!(app.deck.current.is_none() && app.deck.queue.is_empty() && app.session.is_none());
}
#[test]
fn pages_append_without_replacing() {
    let mut app = Studio::new(Prefs::default());
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    app.logged = true;
    let mut ctx = Context::new();
    app.go(Page::Spotify(Feed::Likes));
    assert!(matches!(rx.try_recv(), Ok(Action::Read(Feed::Likes, 0))));
    app.bus
        .send(Event::Data(Feed::Likes, 50, vec![item(1)], true));
    app.events(&mut ctx);
    app.feed(Feed::Likes, true);
    assert!(matches!(rx.try_recv(), Ok(Action::Read(Feed::Likes, 50))));
    app.bus
        .send(Event::Data(Feed::Likes, 51, vec![item(2)], false));
    app.events(&mut ctx);
    assert_eq!(app.feeds[&Feed::Likes].items.len(), 2);
}
#[test]
fn end_of_queue_and_repeat_modes() {
    let mut d = Deck::new(&Prefs::default());
    d.queue = vec![item(1), item(2)];
    d.pos = 1;
    assert_eq!(d.adjacent(true, true), None);
    d.repeat = 1;
    assert_eq!(d.adjacent(true, true), Some(0));
    d.repeat = 2;
    assert_eq!(d.adjacent(true, true), Some(1));
}
#[test]
#[ignore = "requires the default audio output, plays silence"]
fn device_silence() {
    let path = std::env::temp_dir().join(format!("monify-silence-{}.wav", std::process::id()));
    let mut wav = b"RIFF".to_vec();
    let n = 48000u32 * 2 * 2 * 2;
    wav.extend((n + 36).to_le_bytes());
    wav.extend(b"WAVEfmt ");
    wav.extend(16u32.to_le_bytes());
    wav.extend([1, 0, 2, 0]);
    wav.extend(48000u32.to_le_bytes());
    wav.extend(192000u32.to_le_bytes());
    wav.extend([4, 0, 16, 0]);
    wav.extend(b"data");
    wav.extend(n.to_le_bytes());
    wav.resize(44 + n as usize, 0);
    std::fs::write(&path, wav).unwrap();
    let t = Item::local(path.clone()).unwrap();
    let p = Prefs::default();
    let mut d = Deck::new(&p);
    d.local(t, 0.).unwrap();
    thread::sleep(Duration::from_millis(350));
    let player = d.player.as_ref().unwrap();
    assert!(!player.is_lost());
    assert!(player.position_ms() > 0);
    assert!(player.stream_error().is_none());
    println!(
        "{} {} Hz, {} ms",
        player.backend(),
        d.eq.sample_rate(),
        player.position_ms()
    );
    player.pause();
    player.seek_ms(800).unwrap();
    player.resume();
    thread::sleep(Duration::from_millis(280));
    assert!(player.position_ms() >= 800);
    d.stop();
    let mut app = Studio::new(Prefs {
        level: 0.,
        ..Default::default()
    });
    let t = Item::local(path.clone()).unwrap();
    app.deck.queue = vec![t.clone(), t];
    app.play(0);
    let mut ctx = Context::new();
    let start = Instant::now();
    while app.deck.pos == 0 && start.elapsed() < Duration::from_secs(4) {
        app.events(&mut ctx);
        thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(app.deck.pos, 1);
    assert!(app.deck.player.as_ref().unwrap().is_mixing());
    app.deck.stop();
    app.page = Page::Fx;
    app.preview_eq();
    thread::sleep(Duration::from_millis(220));
    let test = app.eq_preview.as_ref().unwrap();
    assert_eq!(test.volume(), 0.);
    assert!(test.position_ms() > 0 && !test.is_lost());
    app.enter(Page::Settings);
    assert!(app.eq_preview.is_none());
    // Simulated streaming state and a generated, silent WAV. No Spotify audio.
    let mut original = item(1);
    original.duration = 2000;
    let copy = Item::local(path.clone()).unwrap();
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    app.logged = true;
    app.prefs.eq = false;
    app.prefs.fx = 1;
    app.deck.current = Some(original.clone());
    app.deck.queue = vec![original.clone(), item(2)];
    app.deck.pos = 0;
    app.deck.paused = false;
    app.deck.progress = 710;
    app.continue_locally(copy.clone());
    assert!(matches!(rx.try_recv(), Ok(Action::Pause)));
    assert!(app.deck.player.is_none());
    app.playing(original, true, 830);
    app.ready = true;
    app.sdk(
        serde_json::json!({"type":"state","paused":false,"position":720,
        "shuffle":true,"repeat":2,"item":{"type":"track","id":"1","name":"Örnek"}}),
    );
    assert!(!app.deck.shuffle && app.deck.repeat == 0);
    assert!(app.monitor.is_none());
    let player = app.deck.player.as_ref().unwrap();
    assert!(app.prefs.eq && !app.deck.paused);
    assert_eq!(app.deck.current, Some(copy));
    assert_eq!(app.deck.queue[1], item(2));
    thread::sleep(Duration::from_millis(230));
    assert!(player.position_ms() >= 830 && !player.is_lost());
    println!("Local copy playback {} ms", player.position_ms());
    app.deck.stop();
    let _ = std::fs::remove_file(path);
}
#[test]
fn connection_actions_reuse_the_same_request() {
    let mut h = Headless::new(1434, 860, 1.).unwrap();
    let mut app = Studio::new(Prefs::default());
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    app.login_started = Some(Instant::now());
    step(&mut h, &mut app, &[]);
    click(&mut h, &mut app, 720., 575.);
    assert!(matches!(rx.try_recv(), Ok(Action::Reopen)));
    click(&mut h, &mut app, 546., 575.);
    assert!(matches!(rx.try_recv(), Ok(Action::Close)));
}
#[test]
fn player_loss_does_not_sign_out_or_clear_search() {
    let mut app = Studio::new(Prefs::default());
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    app.logged = true;
    let mut ctx = Context::new();
    app.sdk(serde_json::json!({"type":"ready","device_id":"in-app"}));
    assert!(matches!(rx.try_recv(),Ok(Action::Target(id)) if id=="in-app"));
    app.query = "voyage".into();
    app.sdk(serde_json::json!({"type":"closed"}));
    assert!(app.logged && !app.ready);
    assert_eq!(app.query, "voyage");
    app.go(Page::Spotify(Feed::Search(app.query.clone(), Kind::Song)));
    app.events(&mut ctx);
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Read(Feed::Search(_, Kind::Song), 0))
    ));
    assert!(app.session.is_some());
}
#[test]
fn pending_track_starts_on_own_sdk_device_only_after_ready() {
    let mut app = Studio::new(Prefs::default());
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    app.logged = true;
    app.starting = Some(Instant::now());
    app.select(item(2), &[item(1), item(2)]);
    assert!(rx.try_recv().is_err());
    app.sdk(serde_json::json!({"type":"ready","device_id":"local-1"}));
    assert!(matches!(rx.try_recv(),Ok(Action::Target(id)) if id=="local-1"));
    assert!(matches!(rx.try_recv(),Ok(Action::Play(uris)) if uris==["spotify:track:2"]));
    assert!(app.deck.current.is_none());
    app.sdk(serde_json::json!({"type":"state","paused":false,"position":607,"item":{"type":"track","id":"2","name":"Örnek"}}));
    let mut ctx = Context::new();
    app.events(&mut ctx);
    assert!(app.deck.online() && !app.deck.paused);
    assert_eq!(app.deck.progress, 607);
}
#[test]
fn live_search_and_category_switch_without_a_player() {
    let mut h = Headless::new(1434, 860, 1.).unwrap();
    let mut app = Studio::new(Prefs::default());
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    app.logged = true;
    step(&mut h, &mut app, &[]);
    click(&mut h, &mut app, 91., 62.);
    step(&mut h, &mut app, &[Input::Text("voyage".into())]);
    assert!(app.query_at.is_some());
    assert!(rx.try_recv().is_err());
    app.query_at = Some(Instant::now());
    step(&mut h, &mut app, &[]);
    assert!(matches!(rx.try_recv(),Ok(Action::Read(Feed::Search(q,Kind::All),0)) if q=="voyage"));
    click(&mut h, &mut app, 405., 110.);
    assert!(matches!(rx.try_recv(),Ok(Action::Read(Feed::Search(q,Kind::Song),0)) if q=="voyage"));
    app.bus.send(Event::Data(
        Feed::Search("voyage".into(), Kind::Song),
        10,
        (0..10).map(item).collect(),
        true,
    ));
    step(&mut h, &mut app, &[]);
    assert!(matches!(
        rx.try_recv(),
        Ok(Action::Read(Feed::Search(_, Kind::Song), 10))
    ));
    assert!(!app.ready);
}
#[test]
fn disconnect_forgets_the_account_but_shutdown_does_not() {
    let (tx, rx) = mpsc::channel();
    let mut app = Studio::new(Prefs::default());
    app.session = Some(tx);
    app.action(Action::Logout);
    drop(app);
    assert!(matches!(rx.try_recv(), Ok(Action::Logout)));
    assert!(matches!(rx.try_recv(), Ok(Action::Close)));
}
#[test]
fn extended_pages() {
    let mut h = Headless::new(890, 615, 1.).unwrap();
    let mut app = Studio::new(Prefs {
        guest: true,
        pro: true,
        ..Default::default()
    });
    app.friends.open = true;
    for i in 0..lang::NAMES.len() {
        app.prefs.lang = i;
        for p in [
            Page::Settings,
            Page::Fx,
            Page::Languages,
            Page::Lyrics,
            Page::Themes,
        ] {
            app.enter(p);
            step(&mut h, &mut app, &[]);
        }
    }
    lang::set(0)
}
#[test]
fn background_tracks_cover() {
    let a = image::RgbaImage::from_pixel(8, 8, image::Rgba([205, 5, 8, 255]));
    let (top, bottom) = style::colors(&a);
    assert!(top >> 16 > top & 255);
    assert!(top > bottom)
}
#[test]
fn legacy_prefs() {
    let p: Prefs = serde_json::from_str(r#"{"palette":2}"#).unwrap();
    assert_eq!(p.tempo, 100);
    assert!(p.ambient);
    assert_eq!(p.keys.len(), 14);
}
#[test]
fn sign_in_targets_only_monify_even_with_an_active_connect_device() {
    let mut app = Studio::new(Prefs::default());
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    let mut ctx = Context::new();
    app.bus.send(Event::SignedIn {
        missing_scope: true,
    });
    app.bus.send(Event::Devices(vec![Device {
        id: "desktop".into(),
        name: "This Mac".into(),
        active: true,
    }]));
    app.events(&mut ctx);
    assert!(app.logged && app.missing_scope);
    // Only the embedded macOS player starts on sign-in. Windows waits for play.
    assert_eq!(app.starting.is_some(), cfg!(target_os = "macos"));
    assert!(app.browser.is_none() && app.remote.is_none());
    assert!(
        rx.try_iter()
            .all(|a| matches!(a, Action::Profile | Action::Read(..)))
    );
    let list = [item(1), item(2), item(3)];
    app.select(list[0].clone(), &list);
    app.select(list[1].clone(), &list);
    app.bus.send(Event::Browser(
        42,
        serde_json::json!({"type":"ready","device_id":"stale"}),
    ));
    app.events(&mut ctx);
    assert!(rx.try_recv().is_err());
    app.sdk(serde_json::json!({"type":"ready","device_id":"monify"}));
    assert!(matches!(rx.try_recv(),Ok(Action::Target(id)) if id=="monify"));
    assert!(
        matches!(rx.try_recv(),Ok(Action::Play(ids)) if ids==["spotify:track:2","spotify:track:3"])
    );
    app.sdk(serde_json::json!({"type":"state","loading":true,"item":{"type":"track","id":"2"},"position":10,"paused":false}));
    app.sdk(serde_json::json!({"type":"state","item":{"type":"track","id":"1"},"position":10,"paused":false}));
    assert!(app.awaiting.is_some() && app.deck.current.is_none());
    app.sdk(serde_json::json!({"type":"state","item":{"type":"track","id":"2","name":"Test"},"position":1700,"paused":false}));
    assert!(app.awaiting.is_none());
    assert!(!app.deck.remote_clock && app.deck.position() == 1700);
    app.sdk(serde_json::json!({"type":"media_inactive","id":"1"}));
    assert!(!app.deck.paused);
    app.sdk(serde_json::json!({"type":"media_inactive","id":"2"}));
    assert!(app.deck.paused && app.logged && app.player_error.is_some());
    assert_eq!(app.pending_play, Some(1));
    app.start_player();
    app.sdk(serde_json::json!({"type":"ready","device_id":"retry"}));
    assert!(
        rx.try_iter()
            .any(|a| matches!(a,Action::Play(ids) if ids[0]=="spotify:track:2"))
    );
}
#[test]
fn a_stale_failure_cannot_cancel_a_later_request_and_timeout_never_retargets() {
    let mut app = Studio::new(Prefs::default());
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    app.logged = true;
    app.sdk(serde_json::json!({"type":"ready","device_id":"here"}));
    let list = [item(1), item(2)];
    app.select(list[0].clone(), &list);
    app.select(list[1].clone(), &list);
    let mut ctx = Context::new();
    for (device, uri) in [("here", "spotify:track:1"), ("old", "spotify:track:2")] {
        app.bus.send(Event::PlaybackFailed {
            device: device.into(),
            uri: Some(uri.into()),
            error: "late".into(),
        });
    }
    app.events(&mut ctx);
    assert!(app.player_error.is_none());
    app.awaiting.as_mut().unwrap().1 = Some(Instant::now() - Duration::from_secs(15));
    app.events(&mut ctx);
    assert!(app.player_error.is_some() && app.awaiting.is_none());
    assert!(app.remote.is_none() && app.browser.is_none() && app.logged);
    assert_eq!(app.pending_play, Some(1));
    assert_eq!(
        rx.try_iter()
            .filter(|a| matches!(a, Action::Target(_)))
            .count(),
        1
    );
}
#[test]
fn remote_control_requires_a_selection_and_ignores_old_sdk_events() {
    let mut app = Studio::new(Prefs::default());
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    app.logged = true;
    app.choose_remote(Device {
        id: "test-device".into(),
        name: "Test".into(),
        active: false,
    });
    app.sdk(serde_json::json!({"type":"ready","device_id":"old"}));
    app.sdk(serde_json::json!({"type":"closed"}));
    assert!(app.ready);
    assert!(matches!(rx.try_recv(),Ok(Action::Target(id)) if id=="test-device"));
    app.bus.send(Event::Remote(serde_json::json!({"item":{"type":"track","id":"2","name":"Test"},"progress_ms":1700,"is_playing":true})));
    app.events(&mut Context::new());
    assert!(app.deck.remote_clock && app.deck.position() >= 1700);
}
#[test]
fn only_temporary_restore_errors_offer_retry() {
    for (err, retry) in [("network", true), (spotify::EXPIRED, false)] {
        let mut app = Studio::new(Prefs::default());
        app.restoring = true;
        app.bus.send(Event::LoginFailed(err.into()));
        app.bus.send(Event::SignedOut);
        app.events(&mut Context::new());
        assert_eq!(app.retry_restore, retry);
        assert!(!app.logged && app.session.is_none());
    }
}
#[test]
fn web_progress_requires_fresh_samples() {
    let mut app = Studio::new(Prefs::default());
    app.logged = true;
    app.playing(item(1), false, 400);
    app.events(&mut Context::new());
    app.deck.stamp = Instant::now() - Duration::from_secs(27);
    assert_eq!(app.deck.position(), 400);
}

#[test]
fn autoplay_waits_for_the_click_and_keeps_the_requested_track() {
    let mut app = Studio::new(Prefs::default());
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    app.logged = true;
    app.sdk(serde_json::json!({"type":"ready","device_id":"monify"}));
    let list = [item(1), item(2)];
    app.select(list[1].clone(), &list);
    app.sdk(serde_json::json!({"type":"autoplay_failed"}));
    app.playing(item(2), false, 100);
    assert!(app.deck.current.is_none());
    assert!(matches!(&app.awaiting, Some((_, None))));
    app.sdk(serde_json::json!({"type":"activated"}));
    assert!(matches!(&app.awaiting, Some((_, Some(_)))));
    app.playing(item(1), false, 100);
    assert!(app.deck.current.is_none());
    app.playing(item(2), false, 125);
    assert_eq!(
        app.deck.current.as_ref().unwrap().source,
        Source::Track("2".into())
    );
    assert_eq!(
        rx.try_iter()
            .filter(|a| matches!(a, Action::Play(_)))
            .count(),
        1
    );
    assert!(app.awaiting.is_none());
}

/// Offline workload using generated metadata only. Excludes warmup and presentation.
#[test]
#[ignore = "Metal performance comparison"]
fn large_library_frame_times() {
    let mut h = Headless::new(2868, 1720, 2.).unwrap();
    let mut app = Studio::new(Prefs {
        guest: true,
        ..Prefs::default()
    });
    app.page = Page::Local;
    app.local = (0..5000)
        .map(|n| {
            let mut t = item(n);
            t.source = Source::File(format!("/offline/track-{n}.wav").into());
            t.title = format!("Sample track with a longer name · {n:04}");
            t
        })
        .collect();
    for sorted in [false, true] {
        app.prefs.sort_library = sorted;
        let mut ui = vec![];
        let mut wall = vec![];
        for n in 0..112 {
            app.scroll.jump(6. * n as f32);
            app.side_scroll.jump(2. * n as f32);
            let start = Instant::now();
            h.step(&mut app, 1. / 200., &[]);
            if n >= 12 {
                wall.push(start.elapsed().as_secs_f32() * 1000.);
                ui.push(h.info.ui_ms);
            }
        }
        ui.sort_by(f32::total_cmp);
        wall.sort_by(f32::total_cmp);
        println!(
            "5000 rows sorted={sorted} median UI {:.3} ms p95 {:.3} ms, median frame with Metal wait {:.3} ms p95 {:.3} ms",
            ui[49], ui[94], wall[49], wall[94]
        );
    }
}

#[test]
fn fps_buttons_apply_immediately_and_roundtrip() {
    let mut h = Headless::new(1434, 860, 1.).unwrap();
    let mut app = Studio::new(Prefs {
        guest: true,
        ..Default::default()
    });
    app.page = Page::Settings;
    step(&mut h, &mut app, &[]);
    for (index, fps) in [30u16, 60, 120, 165, 180, 200].into_iter().enumerate() {
        click(&mut h, &mut app, 984. + 52. * index as f32, 341.);
        assert_eq!(app.prefs.fps, fps);
        assert_eq!(
            app.frame_limit(),
            Some(Duration::from_secs_f64(1. / f64::from(fps)))
        );
        let saved = serde_json::to_string(&app.prefs).unwrap();
        let restored = serde_json::from_str::<Prefs>(&saved).unwrap();
        assert_eq!(restored.fps, fps);
    }
}
#[test]
fn fps_legacy_and_invalid_settings() {
    for json in [
        r#"{"compact":true}"#,
        r#"{"compact":true,"fps":0}"#,
        r#"{"compact":true,"fps":144}"#,
        r#"{"compact":true,"fps":"200"}"#,
    ] {
        let prefs: Prefs = serde_json::from_str(json).unwrap();
        assert!(prefs.compact);
        assert_eq!(prefs.fps, 200);
    }
}

#[test]
fn album_fades_finish_and_respect_reduced_motion() {
    let mut h = Headless::new(890, 615, 1.).unwrap();
    let mut app = Studio::new(Prefs {
        guest: true,
        ambient: true,
        ..Default::default()
    });
    app.page = Page::Local;
    step(&mut h, &mut app, &[]);
    let t = item(0);
    app.deck.current = Some(t.clone());
    app.colors.insert(t.source.clone(), (0xff0000, 0x110000));
    step(&mut h, &mut app, &[]);
    assert!(app.fading.is_some());
    h.step(&mut app, 0.5, &[]);
    assert!(app.fading.is_none());
    app.colors.insert(t.source.clone(), (0x00ff00, 0x001100));
    step(&mut h, &mut app, &[]);
    assert!(app.fading.is_some());
    app.prefs.reduce = true;
    step(&mut h, &mut app, &[]);
    assert!(app.fading.is_none());
    app.colors.insert(t.source, (0x0000ff, 0x000011));
    step(&mut h, &mut app, &[]);
    assert!(app.fading.is_none());
}

#[test]
fn wheel_and_trackpad_scroll_independently_and_stop_on_navigation() {
    let mut h = Headless::new(1280, 800, 1.).unwrap();
    let mut app = Studio::new(Prefs {
        guest: true,
        ..Default::default()
    });
    app.local = (0..120).map(item).collect();
    app.page = Page::Local;
    step(&mut h, &mut app, &[]);
    step(
        &mut h,
        &mut app,
        &[
            Input::PointerMoved(vec2(641., 350.)),
            Input::Scroll(vec2(0., -56.)),
        ],
    );
    let initial = app.scroll.offset();
    assert!(initial > 0. && initial < 56. && h.ctx.wants_repaint());
    assert_eq!(app.side_scroll.offset(), 0.);
    step(
        &mut h,
        &mut app,
        &[
            Input::PointerMoved(vec2(90., 490.)),
            Input::PreciseScroll(vec2(0., -24.)),
        ],
    );
    assert!(app.scroll.offset() > initial);
    assert!(app.side_scroll.offset() > 0. && app.side_scroll.offset() < 24.);
    app.go(Page::Settings);
    for _ in 0..20 {
        step(&mut h, &mut app, &[])
    }
    assert_eq!(app.scroll.offset(), 0.);
    assert_eq!(app.side_scroll.offset(), 24.);
    app.prefs.reduce = true;
    step(
        &mut h,
        &mut app,
        &[
            Input::PointerMoved(vec2(641., 350.)),
            Input::Scroll(vec2(0., -56.)),
        ],
    );
    assert_eq!(app.scroll.offset(), 56.);
    assert!(!app.scroll.moving());
}

#[test]
fn scrollbar_drag_keeps_the_grab_point_and_stops_on_release() {
    let mut h = Headless::new(1280, 800, 1.).unwrap();
    let mut app = Studio::new(Prefs {
        guest: true,
        ..Default::default()
    });
    app.page = Page::Settings;
    step(&mut h, &mut app, &[]);
    step(&mut h, &mut app, &[Input::PointerMoved(vec2(1264., 102.))]);
    step(&mut h, &mut app, &[Input::PointerDown]);
    step(&mut h, &mut app, &[]);
    assert_eq!(app.scroll.offset(), 0.);
    step(&mut h, &mut app, &[Input::PointerMoved(vec2(1264., 200.))]);
    let dragged = app.scroll.offset();
    assert!(dragged > 0.);
    step(&mut h, &mut app, &[Input::PointerUp]);
    step(&mut h, &mut app, &[Input::PointerMoved(vec2(1264., 250.))]);
    assert_eq!(app.scroll.offset(), dragged);
    assert!(!app.scroll.moving());
}

/// Compare the same wheel input with and without smoothing at a fixed 60 Hz.
#[test]
#[ignore = "offline scrolling benchmark"]
fn large_library_scroll_steps() {
    let mut h = Headless::new(2868, 1720, 2.).unwrap();
    let mut app = Studio::new(Prefs {
        guest: true,
        ..Default::default()
    });
    app.page = Page::Local;
    app.local = (0..5000).map(item).collect();
    step(&mut h, &mut app, &[Input::PointerMoved(vec2(500., 350.))]);
    for reduce in [true, false] {
        app.prefs.reduce = reduce;
        app.scroll.jump(0.);
        let mut peak = 0_f32;
        let mut changed = 0;
        let mut times = Vec::new();
        for n in 0..120 {
            let before = app.scroll.offset();
            if n % 4 == 0 {
                step(&mut h, &mut app, &[Input::Scroll(vec2(0., -56.))]);
            } else {
                step(&mut h, &mut app, &[]);
            }
            let delta = app.scroll.offset() - before;
            assert!(delta >= 0.);
            peak = peak.max(delta);
            changed += usize::from(delta > 0.);
            times.push(h.info.ui_ms);
        }
        for _ in 0..24 {
            step(&mut h, &mut app, &[]);
        }
        assert_eq!(app.scroll.offset(), 1680.);
        assert!(!app.scroll.moving());
        times.sort_by(f32::total_cmp);
        println!(
            "smooth={} peak={peak:.2} pt changed={changed}/120 UI p95={:.3} ms",
            !reduce, times[113]
        );
        if !reduce {
            assert!(peak < 28. && changed == 120);
        }
    }
}

#[test]
fn name_search_uses_cached_profiles_and_continues_after_empty_batches() {
    let mut app = Studio::new(Prefs::default());
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    app.logged = true;
    let f = Feed::Search("ali".into(), Kind::People);
    app.enter(Page::Spotify(f.clone()));
    let mut ctx = Context::new();
    for (offset, next) in [(0, 1), (1, 11), (11, 21)] {
        assert!(matches!(rx.try_recv(),Ok(Action::Read(ref feed,pos)) if feed==&f && pos==offset));
        app.bus.send(Event::Data(f.clone(), next, vec![], true));
        app.events(&mut ctx);
        assert!(app.feeds[&f].busy);
    }
    assert!(matches!(rx.try_recv(), Ok(Action::Read(_, 21))));
    let list = |id: &str, name: &str| {
        spotify::parse(&serde_json::json!({
            "type":"playlist", "id":"test", "owner":{"id":id,"display_name":name}
        }))
        .unwrap()
    };
    app.bus.send(Event::Data(
        f.clone(),
        25,
        vec![
            list("id1", "Alix"),
            list("id2", "ALİ"),
            list("id2", "ALİ"),
            list("id3", "Can"),
        ],
        false,
    ));
    app.events(&mut ctx);
    assert_eq!(app.feed_items(&f).len(), 2);
    assert_eq!(app.feed_items(&f)[0].title, "ALİ");
    assert_eq!(app.people.matches("@id1")[0].title, "Alix");
    assert!(app.people.matches("@id").is_empty());
    let cached = list("id1", "Alix");
    app.people
        .remember_search_results(std::slice::from_ref(&cached));
    let profile = Feed::Collection(Source::User("id1".into()));
    app.bus
        .send(Event::Failed(profile.clone(), "Restricted".into()));
    app.events(&mut ctx);
    assert_eq!(app.feed_items(&profile), &[cached]);
    let private = list("private-owner", "Private");
    app.people.remember(&private);
    assert!(app.people.lists("private-owner").is_empty());
    app.bus.send(Event::SignedOut);
    app.events(&mut ctx);
    assert!(app.people.matches("ali").is_empty());
}

#[test]
fn compact_profile_grid_renders_in_all_languages_and_requests_one_visible_avatar() {
    let mut h = Headless::new(890, 615, 1.).unwrap();
    let (tx, rx) = mpsc::channel();
    let mut app = Studio::new(Prefs::default());
    app.session = Some(tx);
    app.logged = true;
    let f = Feed::Search("ali".into(), Kind::People);
    app.enter(Page::Spotify(f.clone()));
    assert!(matches!(rx.try_recv(), Ok(Action::Read(_, 0))));
    let lists = (0..32)
        .map(|i| Item {
            source: Source::Playlist(format!("list{i}")),
            album: format!("owner{i}"),
            detail: "Ali".into(),
            ..item(i)
        })
        .collect();
    app.bus.send(Event::Data(f.clone(), 33, lists, false));
    for i in 0..lang::NAMES.len() {
        app.prefs.lang = i;
        step(&mut h, &mut app, &[]);
    }
    assert_eq!(app.feed_items(&f).len(), 32);
    assert!(matches!(rx.try_recv(), Ok(Action::UserImage(_))));
    assert!(rx.try_recv().is_err());
    app.bus.send(Event::AvatarDone(true));
    step(&mut h, &mut app, &[]);
    assert!(rx.try_recv().is_err());
}

#[test]
fn same_name_profiles_are_distinct_and_open_inside_monify() {
    let mut app = Studio::new(Prefs::default());
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    app.logged = true;
    let mut h = Headless::new(1434, 860, 1.).unwrap();
    let f = Feed::Search("Ali".into(), Kind::People);
    app.enter(Page::Spotify(f.clone()));
    assert!(matches!(rx.try_recv(),Ok(Action::Read(ref feed,0)) if feed==&f));
    let a = spotify::user("ali.one", "Ali").unwrap();
    let b = spotify::user("ali.two", "Ali").unwrap();
    app.bus.send(Event::Data(
        f.clone(),
        3,
        vec![a.clone(), a.clone(), b],
        false,
    ));
    step(&mut h, &mut app, &[]);
    assert_eq!(app.feed_items(&f).len(), 2);
    click(&mut h, &mut app, 375., 295.);
    let collection = Feed::Collection(a.source.clone());
    assert_eq!(app.page, Page::Spotify(collection.clone()));
    assert!(matches!(rx.try_recv(),Ok(Action::Read(ref feed,0)) if feed==&collection));
    let full=spotify::parse(&serde_json::json!({"type":"user","id":"ali.one","display_name":"Ali","followers":{"total":10},"images":[{"url":"https://i.scdn.co/image/test"}]})).unwrap();
    app.bus.send(Event::UserInfo(full.clone()));
    step(&mut h, &mut app, &[]);
    assert_eq!(app.names.get(&a.source), Some(&full));
    assert_eq!(app.feed_items(&f)[0].art, full.art);
    app.back(true);
    assert_eq!(app.page, Page::Spotify(f));
    assert_eq!(app.query, "Ali");
}

#[test]
fn local_copy_never_takes_over_a_different_track() {
    let mut app = Studio::new(Prefs::default());
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    app.logged = true;
    app.deck.current = Some(item(1));
    app.deck.paused = false;
    let copy = Item {
        source: Source::File("test.wav".into()),
        ..item(1)
    };
    app.continue_locally(Item {
        duration: 44000,
        ..copy.clone()
    });
    assert!(rx.try_recv().is_err());
    app.continue_locally(copy);
    assert!(matches!(rx.try_recv(), Ok(Action::Pause)));
    app.playing(item(2), true, 0);
    assert!(app.pending_copy.is_none() && app.deck.player.is_none());
    assert_eq!(app.deck.current, Some(item(2)));
}

#[test]
fn eq_file_waits_for_pause_and_ignores_a_replaced_queue() {
    let mut app = Studio::new(Prefs {
        eq: false,
        ..Default::default()
    });
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    app.logged = true;
    app.page = Page::Fx;
    app.deck.current = Some(item(1));
    app.deck.paused = false;
    let local = Item {
        source: Source::File("sample.wav".into()),
        ..item(2)
    };
    app.bus.send(Event::EqFile(Some(local.clone())));
    app.events(&mut Context::new());
    assert!(matches!(rx.try_recv(), Ok(Action::Pause)));
    assert!(app.prefs.eq && app.deck.player.is_none());
    assert_eq!(app.pending_local.as_ref().unwrap().0, local);
    app.deck.queue = vec![item(3)];
    app.playing(item(1), true, 1000);
    assert!(app.pending_local.is_none() && app.pending_play.is_none());
    assert_eq!(app.deck.current, Some(item(1)));
}

#[test]
fn eq_edits_enable_the_live_processor_and_apply_the_selected_effect() {
    let mut app = Studio::new(Prefs {
        guest: true,
        eq: false,
        auto: true,
        ..Default::default()
    });
    let mut h = Headless::new(1434, 860, 1.).unwrap();
    app.page = Page::Fx;
    step(&mut h, &mut app, &[]);
    step(&mut h, &mut app, &[Input::Key(Key::Up)]);
    assert!(app.prefs.eq);
    assert_eq!(app.prefs.gains[1], 0.1);
    assert!(app.deck.eq.preamp_db() < 0.);
    app.prefs.eq = false;
    click(&mut h, &mut app, 750., 575.);
    assert!(app.prefs.eq);
    assert_eq!(app.prefs.config().effect.index(), 1);
    app.prefs.auto = false;
    app.prefs.preamp = -7.5;
    app.deck.apply(&app.prefs);
    assert_eq!(app.deck.eq.preamp_db(), -7.5);
    #[cfg(windows)]
    {
        click(&mut h, &mut app, 1215., 115.);
        assert!(!app.prefs.eq && app.monitor.is_none());
        click(&mut h, &mut app, 1215., 115.);
        assert!(app.prefs.eq && app.monitor.is_none());
    }
}

#[test]
fn transition_durations_are_persistent_and_old_settings_load() {
    let mut p: Prefs = serde_json::from_str("{}").unwrap();
    assert_eq!(p.transition_ms(), 3000);
    for (i, ms) in [0, 1000, 3000, 6000].into_iter().enumerate() {
        p.transition = i;
        let saved = serde_json::to_string(&p).unwrap();
        assert_eq!(
            serde_json::from_str::<Prefs>(&saved)
                .unwrap()
                .transition_ms(),
            ms
        );
    }
}

#[test]
#[ignore = "requires an existing Monify login and makes live metadata requests"]
fn profile_search_with_saved_session() {
    // Exercise the same session and pagination as the app. No browser,
    // playback SDK, artwork download or printing account details.
    let mut app = Studio::new(Prefs::default());
    let (send, recv) = mpsc::channel();
    app.session = Some(spotify::connect(Bus(send, None), true));
    let feed = Feed::Search("ali".into(), Kind::People);
    let mut ctx = Context::new();
    loop {
        match recv
            .recv_timeout(Duration::from_secs(16))
            .expect("catalog timeout")
        {
            Event::SignedIn { .. } => {
                app.logged = true;
                app.enter(Page::Spotify(feed.clone()));
            }
            Event::SignedOut | Event::LoginFailed(_) => panic!("No active Monify session"),
            Event::Failed(_, e) => panic!("Catalog error: {e}"),
            event => {
                app.bus.send(event);
                app.events(&mut ctx);
                if let Some(page) = app.feeds.get(&feed)
                    && !page.busy
                {
                    println!(
                        "Profile matches {}, offset {}",
                        page.items.len(),
                        page.offset
                    );
                    assert!(!page.items.is_empty());
                    assert!(
                        page.items
                            .iter()
                            .all(|item| matches!(item.source, Source::User(_)))
                    );
                    break;
                }
            }
        }
    }
}

#[test]
fn changing_an_effect_updates_the_current_output_without_a_song_restart() {
    use rustify_audio::eq::StereoProcessor;
    let mut app = Studio::new(Prefs {
        guest: true,
        auto: false,
        ..Default::default()
    });
    app.page = Page::Fx;
    app.deck.current = Some(item(1));
    app.deck.paused = false;
    app.deck.progress = 28000;
    let mut h = Headless::new(1434, 860, 1.).unwrap();
    step(&mut h, &mut app, &[]);
    step(&mut h, &mut app, &[Input::Key(Key::Up)]);
    // Editing a saved preset never starts system monitoring.
    assert!(app.monitor.is_none());
    app.prefs.gains.fill(0.);
    app.toggle_output(output::Monitor::fixture);
    let mut processor = StereoProcessor::new(app.monitor.as_ref().unwrap().eq.clone(), 48000);
    let measure = |processor: &mut StereoProcessor| {
        let mut frames: Vec<_> = (0..48000)
            .map(|i| [(i as f32 * std::f32::consts::FRAC_PI_2).sin() * 0.1, 0.])
            .collect();
        processor.process(&mut frames);
        assert!(frames.iter().all(|f| f[1] == 0.));
        frames[42000..]
            .iter()
            .map(|f| f[0].abs())
            .fold(0., f32::max)
    };
    app.prefs.response = true;
    for reduce in [false, true] {
        app.prefs.reduce = reduce;
        step(&mut h, &mut app, &[]);
        app.levels.fill(0.);
        assert!(measure(&mut processor) > 0.099);
        step(&mut h, &mut app, &[]);
        assert!(app.levels.iter().any(|v| *v > 0.01));
    }
    click(&mut h, &mut app, 750., 575.);
    assert_eq!(app.prefs.fx, 1);
    assert!(measure(&mut processor) < 0.001);

    click(&mut h, &mut app, 1215., 115.);
    #[cfg(windows)]
    {
        // A browser track cannot control a macOS tap. Release the synthetic
        // monitor explicitly after checking the disabled control.
        assert!(app.monitor.as_ref().is_some_and(|m| !m.stopping()));
        assert!(measure(&mut processor) < 0.001);
        app.stop_monitor();
    }
    assert!(app.monitor.as_ref().is_none_or(output::Monitor::stopping));
    assert!(measure(&mut processor) > 0.099);
    assert_eq!(app.deck.current, Some(item(1)));
    assert_eq!(app.deck.progress, 28000);
    assert!(!app.deck.paused);
    app.stop_monitor();
}

#[test]
fn playlist_saves_are_serialized_and_refresh_the_sidebar_on_success_only() {
    let mut app = Studio::new(Prefs::default());
    let (tx, rx) = mpsc::channel();
    app.logged = true;
    app.session = Some(tx);
    let mut list = item(1);
    list.source = Source::Playlist("abc".into());
    let mut ctx = Context::new();
    app.heart(&list);
    app.heart(&list);
    app.bus
        .send(Event::Data(Feed::Lists, 1, vec![list.clone()], false));
    app.events(&mut ctx);
    assert!(matches!(rx.try_recv(), Ok(Action::Saved(_, Some(true)))));
    assert!(rx.try_recv().is_err());
    assert!(!app.favorite(&list));
    app.bus.send(Event::Saved(list.source.clone(), true, true));
    app.events(&mut ctx);
    assert!(app.favorite(&list));
    assert!(matches!(rx.try_recv(), Ok(Action::Read(Feed::Lists, 0))));
    app.heart(&list);
    assert!(matches!(rx.try_recv(), Ok(Action::Saved(_, Some(false)))));
    app.bus.send(Event::SaveFailed(
        list.source.clone(),
        true,
        "permission".into(),
    ));
    app.events(&mut ctx);
    assert!(app.favorite(&list));
    assert!(app.pending_saves.is_empty());
    assert!(app.library_access.needs_renewal(&list.source));
    assert!(!app.library_access.needs_renewal(&item(1).source));
    assert!(rx.try_recv().is_err());
    app.heart(&list);
    assert!(matches!(rx.try_recv(), Ok(Action::Close)));
    assert_eq!(app.return_after_consent, Some(list));
    assert!(app.reauthorize);
}

#[test]
fn granting_consent_reopens_the_playlist_without_writing_to_another_account() {
    let mut app = Studio::new(Prefs::default());
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    let mut list = item(1);
    list.source = Source::Playlist("abc".into());
    app.return_after_consent = Some(list.clone());
    let mut ctx = Context::new();
    app.bus.send(Event::LibraryAccess(Default::default()));
    app.bus.send(Event::SignedIn {
        missing_scope: false,
    });
    app.events(&mut ctx);
    assert_eq!(
        app.page,
        Page::Spotify(Feed::Collection(list.source.clone()))
    );
    assert_eq!(app.names.get(&list.source), Some(&list));
    assert!(app.return_after_consent.is_none());
    let mut checked = false;
    for action in rx.try_iter() {
        match action {
            Action::Read(..) | Action::Profile => (),
            Action::Saved(key, None) if key == list.source => checked = true,
            _ => panic!("Unexpected action after renewal"),
        }
    }
    assert!(checked);
    app.bus
        .send(Event::Saved(list.source.clone(), false, false));
    app.events(&mut ctx);
    app.heart(&list);
    assert!(matches!(rx.try_recv(), Ok(Action::Saved(key, Some(true))) if key == list.source));
}

#[test]
fn device_errors_and_repeated_notices_do_not_stack() {
    let mut app = Studio::new(Prefs::default());
    let mut ctx = Context::new();
    app.bus.send(Event::DevicesFailed("offline".into()));
    app.events(&mut ctx);
    assert_eq!(app.device_list_error.as_deref(), Some("offline"));
    assert!(app.last_notice.is_none());
    app.bus.send(Event::Devices(vec![]));
    app.bus.send(Event::Error("retry".into()));
    app.events(&mut ctx);
    assert!(app.device_list_error.is_none());
    let first = app.last_notice.clone();
    app.bus.send(Event::Error("retry".into()));
    app.events(&mut ctx);
    assert_eq!(app.last_notice, first);
}

#[test]
fn cinema_preserves_page_queue_and_position() {
    for (w, h, x) in [(1434, 860, 1020.), (890, 615, 624.)] {
        let mut headless = Headless::new(w, h, 1.).unwrap();
        let mut app = Studio::new(Prefs {
            guest: true,
            ..Default::default()
        });
        app.setup(&mut headless.ctx);
        app.page = Page::Local;
        app.deck.queue = vec![item(1), item(2)];
        app.deck.current = Some(item(1));
        app.deck.progress = 18000;
        app.deck.paused = true;
        step(&mut headless, &mut app, &[]);
        click(&mut headless, &mut app, x, h as f32 - 52.);
        assert!(app.cinema, "{w}");
        step(&mut headless, &mut app, &[Input::Key(Key::Escape)]);
        assert!(!app.cinema);
        assert_eq!(app.page, Page::Local);
        assert_eq!(app.deck.current.as_ref().unwrap().source, item(1).source);
        assert_eq!(app.deck.queue.len(), 2);
        assert_eq!(app.deck.progress, 18000);
        assert!(app.deck.paused);
    }
}

#[test]
fn chapter_playback_matches_the_queued_id_and_preserves_metadata() {
    let mut app = Studio::new(Prefs::default());
    app.logged = true;
    app.ready = true;
    let chapter = Item {
        source: Source::Chapter("book1".into()),
        ..item(1)
    };
    app.deck.queue = vec![chapter.clone()];
    app.play(0);
    for id in ["other", "book1"] {
        app.sdk(serde_json::json!({"type":"state","item":{"type":"episode","id":id,"name":"Bölüm 1"},"position":800,"paused":false}));
        if id == "other" {
            assert!(app.awaiting.is_some() && app.deck.current.is_none());
        }
    }
    assert!(app.awaiting.is_none());
    let now = app.deck.current.as_ref().unwrap();
    assert_eq!(now.source, chapter.source);
    assert_eq!(now.album, chapter.album);
    assert_eq!(now.detail, chapter.detail);
}

#[test]
fn appearance_controls_change_live_and_reset_without_losing_the_library() {
    use appearance::Backdrop;
    let mut h = Headless::new(1434, 860, 1.).unwrap();
    let mut app = Studio::new(Prefs {
        guest: true,
        files: vec!["deneme.flac".into()],
        ..Default::default()
    });
    app.enter(Page::Themes);
    step(&mut h, &mut app, &[]);
    click(&mut h, &mut app, 540., 510.);
    assert_eq!(app.prefs.backdrop_mode(), Backdrop::Cover);
    click(&mut h, &mut app, 960., 510.);
    assert_eq!(app.prefs.backdrop_mode(), Backdrop::Solid);
    let previous = app.prefs.fixed_hsv;
    click(&mut h, &mut app, 405., 560.);
    assert_ne!(app.prefs.fixed_hsv, previous);
    let swatch = h.ctx.clear_color;
    click(&mut h, &mut app, 490., 728.);
    click(&mut h, &mut app, 677., 650.);
    assert_ne!(h.ctx.clear_color, swatch);
    for (expected, actual) in [0.25, 0.50, 0.51].into_iter().zip(app.prefs.fixed_hsv) {
        assert!((expected - actual).abs() < 0.02);
    }
    app.enter(Page::Settings);
    step(&mut h, &mut app, &[]);
    for (y, target) in [(509., 1.0), (565., 0.0)] {
        step(&mut h, &mut app, &[Input::PointerMoved(vec2(1110., y))]);
        step(&mut h, &mut app, &[Input::PointerDown]);
        step(
            &mut h,
            &mut app,
            &[Input::PointerMoved(vec2(970. + target * 280., y))],
        );
        assert_eq!(app.prefs.glass[4], 100);
        assert_eq!(app.prefs.button_round, if y == 509. { 100 } else { 0 });
        step(&mut h, &mut app, &[Input::PointerUp]);
    }
    let restored: Prefs = serde_json::from_slice(&serde_json::to_vec(&app.prefs).unwrap()).unwrap();
    assert_eq!((restored.glass[4], restored.button_round), (100, 0));
    assert_eq!(restored.fixed_hsv, app.prefs.fixed_hsv);
    click(&mut h, &mut app, 1190., 289.);
    assert_eq!(app.prefs.backdrop_mode(), Backdrop::Animated);
    assert_eq!(app.prefs.glass, Prefs::default().glass);
    assert_eq!(app.prefs.button_round, Prefs::default().button_round);
    assert_eq!(app.prefs.files, vec![PathBuf::from("deneme.flac")]);
}
