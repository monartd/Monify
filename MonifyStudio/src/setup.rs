// Per-user install. The installer embeds the separately built player. The player
// has no embedded payload and can only enter maintenance mode for uninstall.
use super::*;
use std::{env, fs, os::windows::ffi::OsStringExt, process::Command};
use windows::{
    Win32::{
        Foundation::*,
        System::{Com::*, Registry::*, Threading::*},
        UI::Shell::*,
    },
    core::{HSTRING, Interface},
};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const KEY: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Monify";
const VERSION: &str = env!("CARGO_PKG_VERSION");
#[cfg(monify_installer)]
static APP: &[u8] = include_bytes!(env!("MONIFY_PAYLOAD"));
#[cfg(not(monify_installer))]
static APP: &[u8] = &[];
fn local() -> Option<PathBuf> {
    env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}
pub fn cache() -> Option<PathBuf> {
    Some(local()?.join("Monify").join("Updates"))
}
fn folder() -> Result<PathBuf> {
    Ok(local()
        .ok_or("LOCALAPPDATA")?
        .join("Programs")
        .join("Monify"))
}
fn shortcut_path(desktop: bool) -> Result<PathBuf> {
    let id = if desktop {
        FOLDERID_Desktop
    } else {
        FOLDERID_Programs
    };
    unsafe {
        let raw = SHGetKnownFolderPath(&id, KF_FLAG_CREATE, None)?;
        let path = std::ffi::OsString::from_wide(raw.as_wide());
        CoTaskMemFree(Some(raw.0.cast()));
        Ok(PathBuf::from(path).join("Monify.lnk"))
    }
}
fn shortcut(path: &Path, exe: &Path) -> Result<()> {
    unsafe {
        let shell: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        shell.SetPath(&HSTRING::from(exe))?;
        shell.SetWorkingDirectory(&HSTRING::from(exe.parent().unwrap()))?;
        shell.SetIconLocation(&HSTRING::from(exe), 0)?;
        let file: IPersistFile = shell.cast()?;
        file.Save(&HSTRING::from(path), true)?;
    }
    Ok(())
}
fn register(exe: &Path, version: &str) -> Result<()> {
    for (name, value) in [
        ("DisplayName", "Monify".into()),
        ("DisplayVersion", version.into()),
        ("DisplayIcon", exe.display().to_string()),
        (
            "InstallLocation",
            exe.parent().unwrap().display().to_string(),
        ),
        (
            "UninstallString",
            format!("\"{}\" --uninstall", exe.display()),
        ),
    ] {
        let bytes: Vec<_> = value.encode_utf16().chain([0]).collect();
        unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                &HSTRING::from(KEY),
                &HSTRING::from(name),
                REG_SZ.0,
                Some(bytes.as_ptr().cast()),
                (bytes.len() * 2) as u32,
            )
            .ok()?
        }
    }
    Ok(())
}
fn wait(pid: u32) -> Result<()> {
    unsafe {
        match OpenProcess(PROCESS_SYNCHRONIZE, false, pid) {
            Ok(h) => {
                let result = WaitForSingleObject(h, 30000);
                CloseHandle(h)?;
                if result != WAIT_OBJECT_0 {
                    return Err("Monify açık".into());
                }
            }
            Err(e) if e.code() == ERROR_INVALID_PARAMETER.to_hresult() => (),
            Err(e) => return Err(e.into()),
        }
    }
    Ok(())
}
fn remove(path: &Path) -> Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}
const FILES: [&str; 5] = [
    "Monify.exe",
    "LICENSE",
    "THIRD_PARTY_LICENSES",
    "Rust-COPYRIGHT.html",
    "monify.version",
];
fn uninstall() -> Result<()> {
    let dir = folder()?;
    if !dir.join("monify.version").is_file() {
        return Err("Kurulum bulunamadı".into());
    }
    remove(&dir.join("Monify.exe"))?;
    remove(&shortcut_path(false)?)?;
    if dir.join("desktop.enabled").exists() {
        remove(&shortcut_path(true)?)?;
        remove(&dir.join("desktop.enabled"))?
    }
    for name in &FILES[1..] {
        remove(&dir.join(name))?
    }
    let _ = fs::remove_dir(&dir); // leave unrelated user files alone
    unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(KEY)).ok()? }
    Ok(())
}
fn install(desktop: bool, update: bool, launch: bool) -> Result<()> {
    if !APP.starts_with(b"MZ") {
        return Err("Payload".into());
    }
    let dir = folder()?;
    fs::create_dir_all(&dir)?;
    let exe = dir.join("Monify.exe");
    let old = fs::read_to_string(dir.join("monify.version")).ok();
    if old.is_none() && (update || dir.read_dir()?.next().is_some()) {
        return Err("Klasör dolu".into());
    }
    let stage = dir.join(format!(".stage-{:032x}", rand::random::<u128>()));
    fs::create_dir(&stage)?;
    let mut replaced = Vec::new();
    let menu = shortcut_path(false)?;
    let desk = if desktop {
        Some(shortcut_path(true)?)
    } else {
        None
    };
    let new_desk = desk.as_ref().is_some_and(|p| !p.exists());
    if (old.is_none() && menu.exists())
        || (desktop && !new_desk && !dir.join("desktop.enabled").exists())
    {
        let _ = fs::remove_dir(&stage);
        return Err("Kısayol zaten var".into());
    }
    let installed = (|| -> Result<()> {
        let parts: [&[u8]; 5] = [
            APP,
            include_bytes!("../LICENSE"),
            include_bytes!("../THIRD_PARTY_LICENSES"),
            include_bytes!("../licenses/Rust-COPYRIGHT.html"),
            VERSION.as_bytes(),
        ];
        for (name, data) in FILES.into_iter().zip(parts) {
            fs::write(stage.join(name), data)?
        }
        for name in FILES {
            let path = dir.join(name);
            let prior = stage.join(format!("{name}.old"));
            if path.exists() {
                fs::rename(&path, &prior)?
            }
            replaced.push((path.clone(), prior));
            fs::rename(stage.join(name), path)?;
        }
        shortcut(&menu, &exe)?;
        if let Some(d) = &desk {
            shortcut(d, &exe)?;
            fs::write(dir.join("desktop.enabled"), b"1")?
        }
        register(&exe, VERSION)?;
        if launch {
            Command::new(&exe).spawn()?;
        }
        Ok(())
    })();
    if installed.is_err() {
        for (file, prior) in replaced.into_iter().rev() {
            remove(&file)?;
            if prior.exists() {
                fs::rename(prior, file)?
            }
        }
        if new_desk {
            let _ = remove(desk.as_ref().unwrap());
            let _ = remove(&dir.join("desktop.enabled"));
        }
        if let Some(old) = old {
            register(&exe, &old)?
        } else {
            let _ = remove(&menu);
            unsafe {
                let _ = RegDeleteTreeW(HKEY_CURRENT_USER, &HSTRING::from(KEY));
            }
        }
    }
    fs::remove_dir_all(stage)?;
    installed
}
fn perform(remove: bool, desktop: bool, pid: Option<u32>, launch: bool) -> Result<()> {
    if let Some(id) = pid {
        wait(id)?
    }
    // This thread owns the apartment only for the duration of file/shortcut work.
    unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()? }
    let result = if remove {
        uninstall()
    } else {
        install(desktop, pid.is_some(), launch)
    };
    unsafe { CoUninitialize() }
    result
}
#[derive(Default)]
struct Wizard {
    logo: Option<ImageId>,
    remove: bool,
    desktop: bool,
    busy: Option<Receiver<bool>>,
    done: Option<bool>,
}
impl App for Wizard {
    fn close_requested(&mut self, _: &mut Context) -> bool {
        self.busy.is_none()
    }
    fn setup(&mut self, c: &mut Context) {
        let pic = image::load_from_memory(include_bytes!("../assets/MonifyMark@2x.png"))
            .unwrap()
            .into_rgba8();
        self.logo = Some(c.add_image(pic.width(), pic.height(), pic.into_raw()));
    }
    fn update(&mut self, c: &mut Context, _: &FrameInfo) {
        if let Some(rx) = &self.busy {
            match rx.try_recv() {
                Ok(v) => {
                    self.done = Some(v);
                    self.busy = None;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.done = Some(false);
                    self.busy = None;
                }
                _ => c.request_repaint_after(Duration::from_millis(60)),
            }
        }
        let skin = Skin::new(false, 0);
        c.theme.dark = true;
        c.theme.accent = skin.accent;
        let clip = c.screen;
        let layer = c.layer(Id::new("wizard"), Order::Content);
        let u = &mut Canvas {
            c,
            skin,
            clip,
            layer,
            mask: 0,
        };
        let x = (clip.width() - 490.) * 0.5;
        let y = (clip.height() - 308.) * 0.5;
        u.gradient(clip, 0., skin.top, skin.bottom);
        u.panel(rect(x, y, 490., 308.), false);
        u.image(rect(x + 26., y + 24., 80., 80.), 18., self.logo.unwrap());
        u.text(
            rect(x + 122., y + 24., 310., 46.),
            "Monify",
            34.,
            Weight::Bold,
            skin.text,
        );
        u.text(
            rect(x + 123., y + 73., 310., 23.),
            &format!("Windows  ·  x64  ·  {VERSION}"),
            14.,
            Weight::Regular,
            skin.muted,
        );
        let msg = match self.done {
            Some(false) => "İşlem başarısız. Monify’yi kapatıp tekrar dene.",
            Some(true) if self.remove => "Monify kaldırıldı. Ayarların korundu.",
            Some(true) => "Monify hazır. Başlat menüsünden de açabilirsin.",
            None if self.busy.is_some() => "Dosyalar güncelleniyor…",
            None if self.remove => "Monify kaldırılsın mı? Dosyaların ve ayarların korunur.",
            None => "Monify yalnızca bu Windows hesabına kurulacak.",
        };
        u.text(
            rect(x + 28., y + 117., 440., 32.),
            msg,
            15.,
            Weight::Bold,
            skin.text,
        );
        if self.busy.is_some() {
            return;
        }
        if self.done.is_none() && !self.remove {
            if u.button(
                rect(x + 28., y + 160., 255., 36.),
                if self.desktop {
                    "✓  Masaüstü kısayolu ekle"
                } else {
                    "Masaüstü kısayolu ekle"
                },
                self.desktop,
            ) {
                self.desktop = !self.desktop
            }
            u.text(
                rect(x + 28., y + 200., 434., 24.),
                "%LOCALAPPDATA%\\Programs\\Monify",
                13.,
                Weight::Regular,
                skin.muted,
            );
        }
        let close = rust_glass::context::HostCommand::Close;
        if u.button(
            rect(x + 28., y + 245., 135., 38.),
            if self.done.is_some() {
                "Kapat"
            } else {
                "İptal"
            },
            false,
        ) {
            u.c.host_commands.push(close);
            return;
        }
        let caption = match self.done {
            Some(true) if self.remove => return,
            Some(true) => "Monify’yi aç",
            Some(false) => "Yeniden dene",
            None if self.remove => "Kaldır",
            None => "Kur",
        };
        if u.button(rect(x + 280., y + 245., 180., 38.), caption, true) {
            if self.done == Some(true) {
                if folder()
                    .and_then(|p| Ok(Command::new(p.join("Monify.exe")).spawn()?))
                    .is_ok()
                {
                    u.c.host_commands.push(close)
                } else {
                    self.done = Some(false)
                }
            } else {
                let (tx, rx) = mpsc::channel();
                let (del, desk) = (self.remove, self.desktop);
                self.done = None;
                self.busy = Some(rx);
                thread::spawn(move || {
                    let _ = tx.send(perform(del, desk, None, false).is_ok());
                });
                u.c.request_repaint()
            }
        }
    }
}
fn wizard(remove: bool) -> std::result::Result<(), String> {
    run(
        Options {
            title: if remove {
                "Monify · Kaldır"
            } else {
                "Monify · Kurulum"
            }
            .into(),
            size: (566., 384.),
            min_size: (520., 352.),
            icon: crate::app_icon(),
            ..Default::default()
        },
        Wizard {
            remove,
            ..Default::default()
        },
    )
}
pub fn entry() -> Option<std::result::Result<(), String>> {
    let mut args = env::args().skip(1);
    let mode = args.next().unwrap_or_default();
    let installer = !APP.is_empty();
    let mut task = || -> Result<()> {
        match mode.as_str() {
            "--uninstall" | "--uninstall-silent" if !installer => {
                let dir = env::temp_dir().join("Monify");
                fs::create_dir_all(&dir)?;
                let copy = dir.join(format!("remove-{:032x}.exe", rand::random::<u128>()));
                fs::copy(env::current_exe()?, &copy)?;
                Command::new(copy)
                    .arg(if mode == "--uninstall" {
                        "--remove"
                    } else {
                        "--remove-silent"
                    })
                    .arg(std::process::id().to_string())
                    .spawn()?;
            }
            "--remove" | "--remove-silent" if !installer => {
                wait(args.next().ok_or("pid")?.parse()?)?;
                if mode == "--remove" {
                    wizard(true).map_err(std::io::Error::other)?
                } else {
                    perform(true, false, None, false)?
                }
            }
            "--update" if installer => {
                perform(false, false, Some(args.next().ok_or("pid")?.parse()?), true)?
            }
            "--silent" if installer => perform(false, args.any(|s| s == "--desktop"), None, false)?,
            _ => wizard(false).map_err(std::io::Error::other)?,
        }
        Ok(())
    };
    if !installer
        && !matches!(
            mode.as_str(),
            "--uninstall" | "--uninstall-silent" | "--remove" | "--remove-silent"
        )
    {
        return None;
    }
    let result = task();
    if matches!(mode.as_str(), "--remove" | "--remove-silent" | "--update") {
        cleanup_helper();
    }
    Some(result.map_err(|e| {
        eprintln!("{e}");
        e.to_string()
    }))
}

// A Windows process cannot delete its running executable. Only schedule the
// disposable helper we created. No user paths are interpolated into the shell.
fn cleanup_helper() {
    use std::os::windows::process::CommandExt;
    let Ok(me) = env::current_exe() else { return };
    let Some(name) = me.file_name().and_then(|n| n.to_str()) else {
        return;
    };
    let Some(dir) = me.parent() else { return };
    let prefix = if Some(dir.to_owned()) == cache() {
        "monify-"
    } else if dir == env::temp_dir().join("Monify") {
        "remove-"
    } else {
        return;
    };
    let Some(id) = name
        .strip_prefix(prefix)
        .and_then(|s| s.strip_suffix(".exe"))
    else {
        return;
    };
    if id.len() != 32 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return;
    }
    if let Some(system) = env::var_os("SystemRoot") {
        let cmd = PathBuf::from(system).join("System32").join("cmd.exe");
        let _=Command::new(cmd).current_dir(dir).creation_flags(0x08000000)
            .raw_arg(format!("/D /Q /C for /L %i in (1,1,6) do @if exist {name} (del /Q {name} 2>nul || \"%SystemRoot%\\System32\\ping.exe\" -n 2 127.0.0.1 >nul)")).spawn();
    }
}
