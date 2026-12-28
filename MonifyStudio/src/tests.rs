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
    assert!(app.scroll > 0.);
    click(&mut h, &mut app, 96., 485.);
    assert_eq!(app.page, Page::Settings);
    assert_eq!(app.scroll, 0.);
}

fn item(n: u64) -> Item {
    Item {
        source: Source::Track(n.to_string()),
        title: format!("Kaynak {n}"),
        detail: "Deneme".into(),
        duration: 156000,
        art: String::new(),
        album: "Albüm".into(),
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
    app.bus.send(Event::Playing(item(2), false, 1500));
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
fn local_desktop_only_and_latest_selection() {
    let mut app = Studio::new(Prefs::default());
    let (tx, rx) = mpsc::channel();
    app.session = Some(tx);
    app.logged = true;
    app.desktop.names = vec!["Studio Mac".into()];
    app.desktop.preferred = true;
    app.desktop.finding = Some(Instant::now());
    let list = [item(1), item(2), item(3)];
    app.select(list[0].clone(), &list);
    app.select(list[1].clone(), &list);
    app.sdk(serde_json::json!({"type":"ready","device_id":"web"}));
    assert!(rx.try_recv().is_err());
    let d = Device {
        id: "mac".into(),
        name: "Studio Mac".into(),
        active: false,
        computer: true,
    };
    let mut phone = d.clone();
    phone.computer = false;
    phone.id = "other".into();
    phone.active = true;
    assert!(app.desktop.local(&[phone.clone()]).is_none());
    assert!(app.desktop.local(&[d.clone(), d.clone()]).is_none());
    app.device_list(vec![phone, d]);
    assert!(matches!(rx.try_recv(),Ok(Action::Target(id)) if id=="mac"));
    assert!(
        matches!(rx.try_recv(),Ok(Action::Play(ids)) if ids==["spotify:track:2","spotify:track:3"])
    );
    let mut ctx = Context::new();
    app.bus.send(Event::Remote(serde_json::json!({"item":{"type":"track","id":"2","name":"Test"},"progress_ms":1700,"is_playing":true})));
    app.events(&mut ctx);
    assert!(app.desktop.awaiting.is_none());
    assert!(app.deck.remote_clock && app.deck.position() >= 1700);
}
#[test]
fn web_progress_requires_fresh_samples() {
    let mut app = Studio::new(Prefs::default());
    app.logged = true;
    app.bus.send(Event::Playing(item(1), false, 400));
    app.events(&mut Context::new());
    app.deck.stamp = Instant::now() - Duration::from_secs(27);
    assert_eq!(app.deck.position(), 400);
}
