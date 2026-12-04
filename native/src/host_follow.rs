//! Keeps a host window's glass (and any companion native windows placed with
//! it) locked to the window while it moves, is resized by hand, changes size
//! programmatically (auto-fit, fullscreen) or changes scale.
//!
//! The web UI only reports its new layout after the window has already
//! moved, so the host app supplies a native `layout` that mirrors the DOM's.
//! [`HostFollower`] drives it: during a resize drag the glass jumps to where
//! the window is *about* to be, and after any other change the layout is
//! re-applied from native geometry once the web UI's late pushes have been
//! ignored.

use crate::manager::MenuGlassManager;
use std::{
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::Duration,
};
use tauri::{AppHandle, Manager, WebviewWindow, WindowEvent};
use windows::Win32::{
    Foundation::{HWND, RECT},
    UI::WindowsAndMessaging::GetWindowRect,
};

/// Derives the glass rect `[x, y, width, height]` (physical pixels, relative
/// to the host's top-left) for a host window size and scale factor.
pub type HostLayout = dyn Fn(i32, i32, f64) -> Option<[f32; 4]> + Send + Sync;
/// Moves companion windows (for example an owned overlay hosting the web UI)
/// to match the host window rect, given the scale factor.
pub type PlaceCompanions = dyn Fn(&AppHandle, RECT, f64) + Send + Sync;

#[derive(Clone)]
pub struct HostFollower {
    app: AppHandle,
    host: WebviewWindow,
    layout: Arc<HostLayout>,
    place_companions: Arc<PlaceCompanions>,
    is_sizing: Arc<dyn Fn() -> bool + Send + Sync>,
    settle_generation: Arc<AtomicU64>,
}

impl HostFollower {
    /// How long the web UI's in-flight layout pushes are ignored after a
    /// native size change.
    const SETTLE: Duration = Duration::from_millis(500);

    pub fn new(
        app: AppHandle,
        host: WebviewWindow,
        layout: impl Fn(i32, i32, f64) -> Option<[f32; 4]> + Send + Sync + 'static,
        place_companions: impl Fn(&AppHandle, RECT, f64) + Send + Sync + 'static,
        is_sizing: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Self {
        Self {
            app,
            host,
            layout: Arc::new(layout),
            place_companions: Arc::new(place_companions),
            is_sizing: Arc::new(is_sizing),
            settle_generation: Arc::new(AtomicU64::new(0)),
        }
    }

    fn manager(&self) -> tauri::State<'_, MenuGlassManager> {
        self.app.state::<MenuGlassManager>()
    }

    fn scale(&self) -> f64 {
        self.host.scale_factor().unwrap_or(1.0)
    }

    /// A resize drag is about to apply `pending`: move the companions and the
    /// glass there in the same step instead of waiting for the resize to land.
    pub fn on_sizing(&self, pending: RECT) {
        let scale = self.scale();
        let (width, height) = (pending.right - pending.left, pending.bottom - pending.top);
        if (self.layout)(width, height, scale).is_none() {
            return;
        }
        self.manager().set_layout_locked(true);
        (self.place_companions)(&self.app, pending, scale);
        if let Ok(hwnd) = self.host.hwnd() {
            self.manager()
                .reanchor_host_glass(hwnd.0 as isize, Some(pending), false, |w, h| {
                    (self.layout)(w, h, scale)
                });
        }
    }

    /// Re-places the companions and glass from the host's native geometry.
    pub fn sync(&self) {
        self.sync_inner(true);
    }

    /// UI-thread variant of [`Self::sync`]: never waits on the glass locks.
    /// If a worker holds them, a short settle pass retries off-thread.
    fn sync_nonblocking(&self) {
        if !self.sync_inner(false) {
            self.settle_after(&[30]);
        }
    }

    fn sync_inner(&self, blocking: bool) -> bool {
        let Ok(hwnd) = self.host.hwnd() else {
            return true;
        };
        let scale = self.scale();
        let mut bounds = RECT::default();
        if unsafe { GetWindowRect(HWND(hwnd.0 as *mut _), &mut bounds) }.is_ok() {
            (self.place_companions)(&self.app, bounds, scale);
        }
        let manager = self.manager();
        let anchored = manager.reanchor_host_glass(hwnd.0 as isize, None, blocking, |w, h| {
            (self.layout)(w, h, scale)
        });
        if blocking {
            manager.sync_bounds(HWND(hwnd.0 as *mut _));
            true
        } else {
            anchored && manager.try_sync_bounds(HWND(hwnd.0 as *mut _))
        }
    }

    /// Locks the layout against the web UI's stale pushes, then re-places
    /// everything after each delay (ms) and unlocks. Use after a programmatic
    /// size change (auto-fit, fullscreen) or when a resize drag ends.
    pub fn settle_after(&self, delays_ms: &[u64]) {
        self.manager().set_layout_locked(true);
        let follower = self.clone();
        let delays = delays_ms.to_vec();
        let generation = self.settle_generation.fetch_add(1, Ordering::SeqCst) + 1;
        std::thread::spawn(move || {
            for delay in delays {
                std::thread::sleep(Duration::from_millis(delay));
                if follower.settle_generation.load(Ordering::SeqCst) != generation {
                    return;
                }
                follower.sync();
            }
            if follower.settle_generation.load(Ordering::SeqCst) == generation
                && !(follower.is_sizing)()
            {
                follower.manager().set_layout_locked(false);
            }
        });
    }

    /// A resize drag ended with its final geometry.
    pub fn on_sizing_finished(&self) {
        self.sync_nonblocking();
        self.settle_after(&[Self::SETTLE.as_millis() as u64]);
    }

    /// Window events that move or resize the host.
    pub fn on_window_event(&self, event: &WindowEvent) {
        if !matches!(
            event,
            WindowEvent::Moved(_)
                | WindowEvent::Resized(_)
                | WindowEvent::ScaleFactorChanged { .. }
                | WindowEvent::Focused(true)
        ) {
            return;
        }
        // A resize drag is already driven from the sizing hook; handling the
        // trailing move/resize events too makes the glass jump between the
        // two, so they wait for the final sync.
        if (self.is_sizing)() && matches!(event, WindowEvent::Moved(_) | WindowEvent::Resized(_)) {
            return;
        }
        self.sync_nonblocking();
        // Snapping and maximizing resize the window without a sizing drag; the
        // web UI's late layout pushes for the old size must not win.
        if matches!(
            event,
            WindowEvent::Resized(_) | WindowEvent::ScaleFactorChanged { .. }
        ) {
            self.settle_after(&[80, 250, 600]);
        }
    }
}
