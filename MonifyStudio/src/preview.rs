// Layout fixtures for --preview only. No Keychain, network, settings writes or sound.
use super::*;

fn source(n: usize) -> Item {
    let title = [
        "Voyage Voyage – Electro Edit",
        "Voyage, voyage",
        "Neon",
        "Voyage à Paris",
        "Voyage Voyage – Euro Remix",
        "Voyage Voyage – DJ WS",
        "Voyage Voyage – Junior Mix",
        "Voyage, Voyage Funk",
        "Voyage Voyage – DJ WS Mix",
        "Voyage Voyage – Super Slowed",
        "Voyage Voyage",
        "Voyage Voyage – Slowed Down",
    ];
    let artists = [
        "Desireless, DJ Allan Back, DJ WS",
        "Desireless",
        "Luna",
        "Giga Papaskiri",
        "Desireless",
        "Manzala",
        "CYREES",
        "Emilie Charlotte",
        "LonelyEve",
        "Mr. Luzé, strm",
        "Francis Mercier, Mont Rouge, Coco",
        "Desireless, DJ Allan Back, DJ WS",
    ];
    let k = n % title.len();
    Item {
        source: Source::Track(format!("example{n}")),
        title: title[k].into(),
        detail: artists[k].into(),
        duration: [192, 266, 164, 237, 374, 117, 174, 167, 89, 129, 194, 222][k] * 1000,
        art: String::new(),
        album: if k == 1 {
            "François".into()
        } else {
            title[k].into()
        },
        motion_hint: Default::default(),
        explicit: k == 2,
        available: true,
    }
}
fn card(n: usize) -> image::RgbaImage {
    let f = n as f32;
    let a = Color::from_hsv((0.096 + f * 0.142).fract(), 0.64, 0.88);
    let b = Color::from_hsv((0.166 + f * 0.174).fract(), 0.82, 0.45);
    image::RgbaImage::from_fn(220, 220, |x, y| {
        let (x, y) = (x as f32 / 219., y as f32 / 219.);
        let d = ((x - 0.48 - 0.2 * f.sin()).powi(2) + (y - 0.42 - 0.1 * f.cos()).powi(2)).sqrt();
        let mut c = a.lerp(b, (y * 0.6 + x * 0.4).clamp(0., 1.));
        if d < 0.18 {
            c = c.lerp(Color::WHITE, 0.83)
        }
        if y > 0.53 + 0.15 * (x * 6. + f).cos() {
            c = c.lerp(b, 0.8)
        }
        if y > 0.72 + 0.17 * (x * 4. - f).sin() {
            c = c.lerp(Color::BLACK, 0.6)
        }
        image::Rgba(c.to_array().map(|z| (z * 255.) as u8))
    })
}
fn fixtures(app: &mut Studio, ctx: &mut Context) {
    let dir = std::env::var_os("MONIFY_PREVIEW_ART").map(PathBuf::from);
    let read = |file: &str| dir.as_ref().and_then(|d| image::open(d.join(file)).ok());
    let (home, music) = (read("library.png"), read("albums.png"));
    let mini = music.as_ref().is_some_and(|p| p.width() == 1434);
    let mut add = |key: &Source, n: usize, src: Option<&image::DynamicImage>, x, y, w| {
        let (x, y, w) = if mini {
            match key {
                Source::Profile => (1372, 42, 34),
                Source::Playlist(_) => {
                    (28, 328 + (((n - 12) % 8) as f32 * 44.25).round() as u32, 32)
                }
                Source::Track(k) if k == "current" => (26, 782, 52),
                _ => (
                    307 + ((n % 6) as f32 * 187.2).round() as u32,
                    179 + ((n / 6) % 2) as u32 * 233,
                    165,
                ),
            }
        } else {
            (x, y, w)
        };
        let rgba = if let Some(img) = src.filter(|p| p.width() >= x + w && p.height() >= y + w) {
            img.crop_imm(x, y, w, w).to_rgba8()
        } else {
            card(n)
        };
        app.colors.insert(key.clone(), style::colors(&rgba));
        app.patches
            .insert(key.clone(), ambient::Patches::sample(&rgba));
        let id = ctx.add_image(rgba.width(), rgba.height(), rgba.into_raw());
        app.covers.insert(key.clone(), Some(id));
    };
    let tracks = (0..30).map(source).collect::<Vec<_>>();
    let mut albums = vec![];
    for (i, t) in tracks.iter().enumerate() {
        let mut a = t.clone();
        a.source = Source::Album(format!("album{i}"));
        let j = [3, 0, 9, 9, 7, 8, 5, 4, 11, 10, 6, 2][i % 12];
        a.title = tracks[j].album.clone();
        a.detail = tracks[j].detail.clone();
        let k = i % 21;
        let (x, y) = (646 + (k % 7) as u32 * 321, 443 + (k / 7) as u32 * 414);
        add(&a.source, i, music.as_ref(), x, y, 284);
        add(
            &t.source,
            [1, 7, 11, 0, 7, 6, 10, 4, 5, 2, 9, 1][i % 12],
            music.as_ref(),
            x,
            y,
            284,
        );
        albums.push(a);
    }
    let mut lists = vec![];
    for (n, title) in [
        "Yol şarkıları",
        "Alternatif",
        "Derin odak",
        "Kulaklıkta",
        "Uzaklarda",
        "Yeni Müzik Radarı",
        "Karışık kaset",
        "Ayın en çok dinlenenleri",
        "Antrenman",
        "Gece yolculuğu",
    ]
    .iter()
    .enumerate()
    {
        let mut t = source(n);
        t.source = Source::Playlist(format!("list{n}"));
        t.title = title.to_string();
        t.detail = if n == 5 { "Spotify" } else { "Monify" }.into();
        add(
            &t.source,
            n + 12,
            home.as_ref(),
            79,
            759 + ((n % 8) as f32 * 88.5).round() as u32,
            67,
        );
        lists.push(t)
    }
    let mut profile = source(0);
    profile.title = "Monify".into();
    profile.source = Source::Profile;
    add(&Source::Profile, 13, home.as_ref(), 2768, 187, 71);
    app.profile = Some(profile);
    let mut current = source(2);
    current.source = Source::Track("current".into());
    current.title = "Whole Lotta Swag".into();
    current.detail = "Örnek parça".into();
    current.duration = 229000;
    add(&current.source, 6, home.as_ref(), 75, 1667, 106);
    app.deck.current = Some(current);
    app.deck.progress = 53000;
    let people = (0..18)
        .map(|i| {
            let person = spotify::user(
                &format!("demo-{i:02}"),
                ["Deniz", "Deniz A.", "Deniz K."][i % 3],
            )
            .unwrap();
            add(&person.source, i, None, 0, 0, 220);
            person
        })
        .collect::<Vec<_>>();
    let first = people[0].clone();
    app.names.insert(first.source.clone(), first.clone());
    let mut entries = vec![
        (Feed::Search("Deniz".into(), Kind::People), people),
        (Feed::Collection(first.source), lists[0..3].to_vec()),
        (Feed::Lists, lists.clone()),
        (Feed::Collection(lists[2].source.clone()), tracks.clone()),
        (Feed::Recent, tracks[3..].to_vec()),
        (Feed::Top, tracks.clone()),
        (Feed::New, albums.clone()),
        (Feed::Search("voyage".to_owned(), Kind::Album), albums),
        (Feed::Search("voyage".to_owned(), Kind::Song), tracks),
    ];
    app.names.insert(lists[2].source.clone(), lists[2].clone());
    for (f, items) in entries.drain(..) {
        app.feeds.insert(
            f,
            Results {
                items,
                ..Default::default()
            },
        );
    }
}
pub(super) fn render() -> Result<(), String> {
    use rust_glass::headless::Headless;
    let mut dir = PathBuf::from("docs/previews");
    if std::env::var_os("MONIFY_PREVIEW_ART").is_some() {
        dir = PathBuf::from("build/preview")
    }
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    for (name, page) in [
        ("giris", Page::Home),
        ("baglanti", Page::Home),
        ("ana-sayfa", Page::Home),
        ("arkadaslar", Page::Home),
        (
            "sarkilar",
            Page::Spotify(Feed::Search("voyage".into(), Kind::Song)),
        ),
        (
            "albumler",
            Page::Spotify(Feed::Search("voyage".into(), Kind::Album)),
        ),
        (
            "liste",
            Page::Spotify(Feed::Collection(Source::Playlist("list2".into()))),
        ),
        (
            "profiller",
            Page::Spotify(Feed::Search("Deniz".into(), Kind::People)),
        ),
        (
            "profil",
            Page::Spotify(Feed::Collection(Source::User("demo-00".into()))),
        ),
        ("kesfet", Page::Browse),
        ("ayarlar", Page::Settings),
        ("oynatici", Page::Devices),
        ("temalar", Page::Themes),
        ("sinema", Page::Home),
        ("sinema-dar", Page::Home),
        ("renk", Page::Themes),
        ("fx", Page::Fx),
        ("dar", Page::Home),
    ] {
        let (w, h) = if name.ends_with("dar") {
            (890, 615)
        } else {
            (1434, 860)
        };
        let mut host = Headless::new(w, h, 1.)?;
        let mut app = Studio::new(Prefs {
            compact: name == "liste",
            level: 0.74,
            ..Prefs::default()
        });
        app.logged = !matches!(name, "giris" | "baglanti");
        if name == "baglanti" {
            app.session = Some(mpsc::channel().0);
            app.login_started = Some(Instant::now() - Duration::from_secs(5))
        }

        app.ready = app.logged;
        if app.logged {
            fixtures(&mut app, &mut host.ctx)
        }
        if let Page::Spotify(Feed::Search(term, ..)) = &page {
            app.query = term.clone()
        }
        if page == Page::Fx {
            app.prefs.pro = true;
            app.prefs.preset(1);
            app.prefs.sync(&app.deck.eq)
        }
        app.friends.open = name == "arkadaslar";
        if app.friends.open {
            let item = app.deck.current.as_mut().unwrap();
            item.source = Source::Track("example4".into());
            item.title = source(4).title;
            item.detail = source(4).detail;
        }
        app.cinema = name.starts_with("sinema");
        if app.cinema {
            app.prefs.backdrop = Some(appearance::Backdrop::Cover);
            app.prefs.palette = 12;
            app.deck.paused = false;
        } else if name == "renk" {
            app.prefs.backdrop = Some(appearance::Backdrop::Solid);
            app.prefs.palette = 13;
        }
        app.page = page;
        for _ in 0..2 {
            host.step(&mut app, 0.016, &[])
        }
        image::save_buffer(
            dir.join(format!("{name}.png")),
            &host.pixels(),
            w,
            h,
            image::ColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?
    }
    Ok(())
}
