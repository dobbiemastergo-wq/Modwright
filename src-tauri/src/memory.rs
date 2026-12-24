//! Gives memory back while nobody looks at Packyard, because Minecraft can use it.

use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

use tauri::{AppHandle, Manager, WebviewWindow, Window, WindowEvent};

/// What decides how much memory the window may use.
#[derive(Default)]
pub struct Memory {
    playing: AtomicBool,
    /// Whether another window is in use.
    away: AtomicBool,
    minimised: AtomicBool,
    /// Whether the window was told to use little memory.
    low: AtomicBool,
}

impl Memory {
    fn wanted(&self) -> bool {
        self.minimised.load(SeqCst) || (self.away.load(SeqCst) && self.playing.load(SeqCst))
    }
}

/// Goes with every event of the window. Asking the window itself for something here
/// can keep it from closing, so this only uses what the event says.
pub fn follow(window: &Window, event: &WindowEvent) {
    let memory = window.state::<Memory>();
    match event {
        WindowEvent::Focused(focused) => memory.away.store(!focused, SeqCst),
        // Windows makes a minimised window this small.
        WindowEvent::Resized(size) => memory
            .minimised
            .store(size.width == 0 || size.height == 0, SeqCst),
        _ => return,
    }
    update(window.app_handle());
}

/// Goes with every look at which games are running.
pub fn games(app: &AppHandle, playing: bool) {
    app.state::<Memory>().playing.store(playing, SeqCst);
    update(app);
}

fn update(app: &AppHandle) {
    let memory = app.state::<Memory>();
    if memory.wanted() == memory.low.load(SeqCst) {
        return;
    }
    let app = app.clone();
    // After the event, for the same reason.
    tauri::async_runtime::spawn(async move {
        let memory = app.state::<Memory>();
        let low = memory.wanted();
        if memory.low.swap(low, SeqCst) != low
            && let Some(window) = app.get_webview_window("main")
        {
            set(&window, low);
        }
    });
}

/// Older versions of WebView2 can't do this. Then everything stays as it is.
#[cfg(windows)]
fn set(window: &WebviewWindow, low: bool) {
    use webview2_com::Microsoft::Web::WebView2::Win32::{
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW, COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL,
        ICoreWebView2_19,
    };
    use windows_core::Interface;

    let level = if low {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW
    } else {
        COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL
    };
    let _ = window.with_webview(move |webview| {
        // SAFETY: this runs on the thread of the window, as WebView2 needs.
        let _ = unsafe {
            webview
                .controller()
                .CoreWebView2()
                .and_then(|view| view.cast::<ICoreWebView2_19>())
                .and_then(|view| view.SetMemoryUsageTargetLevel(level))
        };
    });
}

#[cfg(not(windows))]
fn set(_: &WebviewWindow, _: bool) {}
