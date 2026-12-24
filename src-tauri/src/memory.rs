//! Gives memory back while nobody looks at Packyard, because Minecraft can use it.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{Manager, WebviewWindow, Window, WindowEvent};

/// What decides whether the window may be slow for a moment when it's looked at again.
#[derive(Default)]
pub struct Memory {
    playing: AtomicBool,
    /// Whether the window was told to use little memory.
    low: AtomicBool,
}

/// Goes with every event of the window.
pub fn follow(window: &Window, event: &WindowEvent) {
    if let WindowEvent::Focused(_) | WindowEvent::Resized(_) = event
        && let Some(window) = window.get_webview_window(window.label())
    {
        update(&window);
    }
}

/// Goes with every look at which games are running.
pub fn games(window: &WebviewWindow, playing: bool) {
    let memory = window.state::<Memory>();
    if memory.playing.swap(playing, Ordering::Relaxed) != playing {
        update(window);
    }
}

fn update(window: &WebviewWindow) {
    let memory = window.state::<Memory>();
    let away = !window.is_focused().unwrap_or(true);
    let low =
        window.is_minimized().unwrap_or(false) || (away && memory.playing.load(Ordering::Relaxed));
    if memory.low.swap(low, Ordering::Relaxed) != low {
        set(window, low);
    }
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
