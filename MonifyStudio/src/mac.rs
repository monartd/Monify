// The process owns one main window and one WebKit player. No access token travels via HTTP.
use crate::model::{Bus, Event};
use rust_glass::winit::{
    raw_window_handle::{HasWindowHandle, RawWindowHandle},
    window::Window,
};
use std::{
    cell::RefCell,
    ffi::{CStr, CString, c_char, c_void},
};

thread_local! {static BRIDGE: RefCell<Option<Bus>> = const {RefCell::new(None)};}
unsafe extern "C" {
    fn monify_activate();
    fn monify_title(view: *mut c_void);
    fn monify_start(html: *const c_char, sink: extern "C" fn(u64, *const c_char));
    fn monify_stop();
    fn monify_transition(ms: u64);
    fn monify_volume(level: f32);
    fn monify_dismiss_prompt();
    fn monify_reply(request: u64, access: *const c_char);
}
extern "C" fn message(request: u64, text: *const c_char) {
    if text.is_null() {
        return;
    }
    // WebKit calls synchronously with a valid NUL-terminated string.
    let bytes = unsafe { CStr::from_ptr(text) }.to_bytes();
    BRIDGE.with(|slot| {
        if let Some(bus) = slot.borrow().as_ref() {
            if request != 0 {
                bus.send(Event::RequestToken(request))
            } else if let Ok(data) = serde_json::from_slice(bytes) {
                bus.send(Event::Sdk(data))
            }
        }
    })
}
pub fn title(window: &Window) {
    if let Ok(handle) = window.window_handle()
        && let RawWindowHandle::AppKit(view) = handle.as_raw()
    {
        // window_created runs on the event loop and owns a live NSView.
        unsafe { monify_title(view.ns_view.as_ptr()) }
    }
}
pub fn transition(ms: u64) {
    if BRIDGE.with(|b| b.borrow().is_some()) {
        unsafe { monify_transition(ms) }
    }
}
pub fn start(bus: Bus, level: f32, ms: u64) {
    let html = CString::new(
        include_str!("../assets/Player.html")
            .replace("__TRANSITION__", &ms.to_string())
            .replace("__VOLUME__", &level.clamp(0., 1.).to_string()),
    )
    .unwrap();
    BRIDGE.with(|b| *b.borrow_mut() = Some(bus));
    unsafe { monify_start(html.as_ptr(), message) }
}
pub fn respond(request: u64, access: String) {
    let text = CString::new(access).unwrap_or_default();
    unsafe { monify_reply(request, text.as_ptr()) }
}
pub fn stop() {
    BRIDGE.with(|b| *b.borrow_mut() = None);
    unsafe { monify_stop() }
}
pub fn volume(level: f32) {
    if level.is_finite() && BRIDGE.with(|b| b.borrow().is_some()) {
        unsafe { monify_volume(level.clamp(0., 1.)) }
    }
}
pub fn dismiss_prompt() {
    if BRIDGE.with(|b| b.borrow().is_some()) {
        unsafe { monify_dismiss_prompt() }
    }
}

pub fn activate() {
    unsafe { monify_activate() }
}
pub fn window(action: i32) {
    unsafe extern "C" {
        fn monify_window(action: i32);
    }
    unsafe { monify_window(action) }
}
static MEDIA: std::sync::OnceLock<Bus> = std::sync::OnceLock::new();
pub fn media(bus: Bus) {
    extern "C" fn event(i: i32) {
        if let Some(b) = MEDIA.get() {
            b.send(Event::Media(i))
        }
    }
    unsafe extern "C" {
        fn monify_media(f: extern "C" fn(i32));
    }
    if MEDIA.set(bus).is_ok() {
        unsafe { monify_media(event) }
    }
}
pub fn reading(text: &str, japanese: bool, kana: bool) -> Option<String> {
    unsafe extern "C" {
        fn monify_reading(text: *const c_char, jp: i32, kana: i32) -> *mut c_char;
        fn free(mem: *mut c_void);
    }
    let input = CString::new(text).ok()?;
    unsafe {
        let p = monify_reading(input.as_ptr(), japanese as i32, kana as i32);
        if p.is_null() {
            return None;
        }
        let out = CStr::from_ptr(p).to_string_lossy().into_owned();
        free(p.cast());
        Some(out)
    }
}

pub fn profiles(url: &str, bus: Bus) {
    thread_local! {static PROFILES: RefCell<Option<Bus>> = const {RefCell::new(None)};}
    extern "C" fn select(url: *const c_char) -> bool {
        // Called directly by the toolbar on the AppKit thread, never by page scripts.
        if url.is_null() {
            return false;
        }
        let Ok(url) = (unsafe { CStr::from_ptr(url) }).to_str() else {
            return false;
        };
        let Some(user @ crate::model::Source::User(_)) = crate::spotify::link(url) else {
            return false;
        };
        PROFILES.with(|slot| {
            if let Some(b) = slot.borrow().as_ref() {
                b.send(Event::OpenProfile(user));
                true
            } else {
                false
            }
        })
    }
    unsafe extern "C" {
        fn monify_profiles(url: *const c_char, select: extern "C" fn(*const c_char) -> bool);
    }
    if let Ok(url) = CString::new(url) {
        PROFILES.with(|slot| *slot.borrow_mut() = Some(bus));
        unsafe { monify_profiles(url.as_ptr(), select) }
    }
}
