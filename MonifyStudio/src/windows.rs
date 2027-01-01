// One winit window owned by the event loop. No Win32 handles survive its lifetime.
use rust_glass::winit::{
    dpi::{LogicalSize, PhysicalSize},
    window::{Fullscreen, Window, WindowLevel},
};
use std::{cell::RefCell, sync::Weak};
use windows_sys::Win32::{
    Foundation::{ERROR_NOT_FOUND, GetLastError},
    Security::Credentials::*,
    UI::Shell::ShellExecuteW,
};
thread_local! {
    static HOST: RefCell<Weak<Window>> = RefCell::new(Weak::new());
    static PRIOR: RefCell<Option<PhysicalSize<u32>>> = const { RefCell::new(None) };
}
pub fn attach(w: std::sync::Arc<Window>) {
    HOST.with(|s| *s.borrow_mut() = std::sync::Arc::downgrade(&w));
}
pub fn activate() {
    if let Some(w) = HOST.with(|s| s.borrow().upgrade()) {
        w.focus_window()
    }
}
pub fn window(action: i32) {
    let Some(w) = HOST.with(|s| s.borrow().upgrade()) else {
        return;
    };
    match action {
        1 => w.set_minimized(true),
        2 => w.set_fullscreen(
            w.fullscreen()
                .is_none()
                .then_some(Fullscreen::Borderless(None)),
        ),
        3 if w.fullscreen().is_none() => PRIOR.with(|p| {
            let mut old = p.borrow_mut();
            if let Some(size) = old.take() {
                w.set_window_level(WindowLevel::Normal);
                w.set_min_inner_size(Some(LogicalSize::new(800., 520.)));
                let _ = w.request_inner_size(size);
            } else {
                *old = Some(w.inner_size());
                w.set_min_inner_size(Some(LogicalSize::new(640., 115.)));
                let _ = w.request_inner_size(LogicalSize::new(720., 130.));
                w.set_window_level(WindowLevel::AlwaysOnTop);
            }
        }),
        _ => (),
    }
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn open(url: &str) -> bool {
    let Ok(u) = reqwest::Url::parse(url) else {
        return false;
    };
    if !(u.scheme() == "https" || (u.scheme() == "http" && u.host_str() == Some("127.0.0.1"))) {
        return false;
    }
    let file = wide(u.as_str());
    let null = std::ptr::null();
    unsafe { ShellExecuteW(std::ptr::null_mut(), null, file.as_ptr(), null, null, 1) as isize > 32 }
}
fn key(service: &str, client: &str) -> Vec<u16> {
    wide(&format!("{service}/{client}"))
}
pub fn load(service: &str, client: &str) -> Result<Option<String>, String> {
    let mut ptr = std::ptr::null_mut();
    let target = key(service, client);
    unsafe {
        if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) == 0 {
            return if GetLastError() == ERROR_NOT_FOUND {
                Ok(None)
            } else {
                Err("Windows Kimlik Bilgileri Yöneticisi açılamadı.".into())
            };
        }
        // CredReadW owns both the structure and blob until CredFree.
        let c = &*ptr;
        let data = if c.CredentialBlob.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec()
        };
        CredFree(ptr.cast());
        String::from_utf8(data)
            .ok()
            .filter(|v| !v.is_empty())
            .map(Some)
            .ok_or("Oturum bilgisi geçersiz.".into())
    }
}
pub fn set_generic_password(service: &str, client: &str, data: &[u8]) -> Result<(), ()> {
    let mut name = key(service, client);
    let mut user = wide("Monify");
    let mut blob = data.to_vec();
    let c = CREDENTIALW {
        Type: CRED_TYPE_GENERIC,
        TargetName: name.as_mut_ptr(),
        UserName: user.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        ..Default::default()
    };
    unsafe { (CredWriteW(&c, 0) != 0).then_some(()).ok_or(()) }
}
pub fn forget(service: &str, client: &str) -> Result<(), String> {
    let target = key(service, client);
    unsafe {
        if CredDeleteW(target.as_ptr(), CRED_TYPE_GENERIC, 0) != 0
            || GetLastError() == ERROR_NOT_FOUND
        {
            Ok(())
        } else {
            Err("Windows oturumu silinemedi.".into())
        }
    }
}
// Optional generic credential created by the user in Windows Credential Manager.
// Credentials entered in the GUI are UTF-16LE, unlike our own UTF-8 OAuth item.
#[cfg(not(monify_integration))]
pub fn github_token() -> Option<String> {
    let target = wide("Monify/GitHub");
    let mut ptr = std::ptr::null_mut();
    unsafe {
        if CredReadW(target.as_ptr(), CRED_TYPE_GENERIC, 0, &mut ptr) == 0 {
            return None;
        }
        let c = &*ptr;
        let data = if c.CredentialBlob.is_null() {
            Vec::new()
        } else {
            std::slice::from_raw_parts(c.CredentialBlob, c.CredentialBlobSize as usize).to_vec()
        };
        CredFree(ptr.cast());
        let value = if data.contains(&0) {
            String::from_utf16(
                &data
                    .chunks_exact(2)
                    .map(|b| u16::from_le_bytes([b[0], b[1]]))
                    .collect::<Vec<_>>(),
            )
            .ok()?
        } else {
            String::from_utf8(data).ok()?
        };
        Some(value.trim_end_matches('\0').to_string()).filter(|s| !s.is_empty())
    }
}
