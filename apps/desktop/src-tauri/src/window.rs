//! First-open window size from the monitor's work area and scale factor.
//!
//! The work area (screen minus taskbar) comes in physical pixels; the webview
//! lays out in logical pixels (physical ÷ scale factor). A fixed 1280×860
//! window overflows a 1366×768 laptop, or a 1920×1080 screen at 150 % scale
//! (≈1280×690 logical), so the size is computed: a comfortable share of the
//! work area, never larger than it, never maximised or full screen.
//!
//! Later opens restore the size, position and maximised state saved on close
//! (`tauri-plugin-window-state`, `%APPDATA%\<identifier>\.window-state.json`).
//! A saved position on no monitor keeps the centred one; a saved size larger
//! than the current work area falls back to the computed size.

use tauri::{LogicalPosition, LogicalSize, Runtime, WebviewWindow};
use tauri_plugin_window_state::{StateFlags, WindowExt};

/// What is saved on close and restored on the next open.
pub const SAVED_STATE: StateFlags = StateFlags::SIZE
    .union(StateFlags::POSITION)
    .union(StateFlags::MAXIMIZED);

/// Preferred share of the work area.
const WIDTH_SHARE: f64 = 0.86;
const HEIGHT_SHARE: f64 = 0.88;
/// Above this the layout (max 1240 px wide) gains nothing.
const MAX_WIDTH: f64 = 1440.0;
const MAX_HEIGHT: f64 = 960.0;
/// Preferred minimum when the screen allows it.
const COMFORT_WIDTH: f64 = 1024.0;
const COMFORT_HEIGHT: f64 = 680.0;
/// The user may shrink the window down to this (CSS has breakpoints below).
const MIN_WIDTH: f64 = 800.0;
const MIN_HEIGHT: f64 = 560.0;

/// A monitor's work area in physical pixels, with its scale factor.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkArea {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub scale_factor: f64,
}

/// Where and how large to open the window, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowBounds {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub min_width: f64,
    pub min_height: f64,
}

fn side(available: f64, share: f64, comfort: f64, max: f64) -> f64 {
    (available * share)
        .max(comfort.min(available))
        .min(max)
        .min(available)
        .round()
}

/// Window bounds for a work area, centred in it.
#[must_use]
pub fn initial_bounds(area: WorkArea) -> WindowBounds {
    let scale = if area.scale_factor.is_finite() && area.scale_factor > 0.0 {
        area.scale_factor
    } else {
        1.0
    };
    let available_width = f64::from(area.width) / scale;
    let available_height = f64::from(area.height) / scale;
    let width = side(available_width, WIDTH_SHARE, COMFORT_WIDTH, MAX_WIDTH);
    let height = side(available_height, HEIGHT_SHARE, COMFORT_HEIGHT, MAX_HEIGHT);

    WindowBounds {
        x: (f64::from(area.x) / scale + (available_width - width) / 2.0).round(),
        y: (f64::from(area.y) / scale + (available_height - height) / 2.0).round(),
        width,
        height,
        min_width: MIN_WIDTH.min(available_width).floor(),
        min_height: MIN_HEIGHT.min(available_height).floor(),
    }
}

/// Whether a physical window size fits inside a physical work area.
#[must_use]
pub fn fits_work_area(width: u32, height: u32, area: WorkArea) -> bool {
    width <= area.width && height <= area.height
}

/// Sizes the hidden main window for the monitor it opens on, restores the
/// state saved on the last close, then shows it. The window is always shown,
/// even when no monitor can be read.
pub fn fit_and_show<R: Runtime>(window: &WebviewWindow<R>) {
    // First open and the fallback: computed size, centred.
    fit(window);
    if let Err(error) = window.restore_state(SAVED_STATE) {
        log::warn!("window state not restored: {error}");
    }
    if !window.is_maximized().unwrap_or(false) && !fits_current_monitor(window) {
        log::info!("saved window size exceeds the screen; using the computed size");
        fit(window);
    }
    if let Err(error) = window.show() {
        log::error!("cannot show the main window: {error}");
    }
    let _ = window.set_focus();
}

fn work_area<R: Runtime>(window: &WebviewWindow<R>) -> Option<WorkArea> {
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten())?;
    let work = monitor.work_area();
    Some(WorkArea {
        x: work.position.x,
        y: work.position.y,
        width: work.size.width,
        height: work.size.height,
        scale_factor: monitor.scale_factor(),
    })
}

fn fits_current_monitor<R: Runtime>(window: &WebviewWindow<R>) -> bool {
    match (window.outer_size(), work_area(window)) {
        (Ok(size), Some(area)) => fits_work_area(size.width, size.height, area),
        _ => true,
    }
}

fn fit<R: Runtime>(window: &WebviewWindow<R>) {
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());
    if let Some(monitor) = monitor {
        let work = monitor.work_area();
        let bounds = initial_bounds(WorkArea {
            x: work.position.x,
            y: work.position.y,
            width: work.size.width,
            height: work.size.height,
            scale_factor: monitor.scale_factor(),
        });
        let applied = window
            .set_min_size(Some(LogicalSize::new(bounds.min_width, bounds.min_height)))
            .and_then(|()| window.set_size(LogicalSize::new(bounds.width, bounds.height)))
            .and_then(|()| window.set_position(LogicalPosition::new(bounds.x, bounds.y)));
        match applied {
            Ok(()) => log::info!(
                "window sized: {}x{} logical, work area {}x{} physical, scale {}",
                bounds.width,
                bounds.height,
                work.size.width,
                work.size.height,
                monitor.scale_factor()
            ),
            Err(error) => log::warn!("window sizing failed: {error}"),
        }
    } else {
        log::warn!("no monitor found; window keeps its configured size");
        let _ = window.center();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn area(width: u32, height: u32, scale_factor: f64) -> WorkArea {
        WorkArea {
            x: 0,
            y: 0,
            width,
            height,
            scale_factor,
        }
    }

    fn fits(bounds: WindowBounds, area: WorkArea) {
        let scale = area.scale_factor;
        assert!(
            bounds.width <= f64::from(area.width) / scale + 0.5,
            "{bounds:?}"
        );
        assert!(
            bounds.height <= f64::from(area.height) / scale + 0.5,
            "{bounds:?}"
        );
        assert!(bounds.x >= f64::from(area.x) / scale - 0.5, "{bounds:?}");
        assert!(bounds.y >= f64::from(area.y) / scale - 0.5, "{bounds:?}");
        assert!(bounds.min_width <= bounds.width && bounds.min_height <= bounds.height);
    }

    #[test]
    fn full_hd_at_100_percent_is_capped_and_centred() {
        let work = area(1920, 1040, 1.0);
        let bounds = initial_bounds(work);
        assert_eq!((bounds.width, bounds.height), (1440.0, 915.0));
        assert_eq!((bounds.x, bounds.y), (240.0, 63.0));
        fits(bounds, work);
    }

    #[test]
    fn full_hd_at_150_percent_stays_inside_the_screen() {
        // 1920×1040 physical work area = 1280×693 logical.
        let work = area(1920, 1040, 1.5);
        let bounds = initial_bounds(work);
        assert_eq!((bounds.width, bounds.height), (1101.0, 680.0));
        fits(bounds, work);
    }

    #[test]
    fn a_1366_by_768_laptop_gets_a_window_that_fits() {
        let work = area(1366, 728, 1.0);
        let bounds = initial_bounds(work);
        assert_eq!((bounds.width, bounds.height), (1175.0, 680.0));
        fits(bounds, work);
    }

    #[test]
    fn a_small_scaled_screen_uses_the_whole_work_area_but_is_not_maximised() {
        // 1280×720 at 125 %: 1024×544 logical.
        let work = area(1280, 680, 1.25);
        let bounds = initial_bounds(work);
        assert_eq!((bounds.width, bounds.height), (1024.0, 544.0));
        assert_eq!((bounds.x, bounds.y), (0.0, 0.0));
        assert_eq!((bounds.min_width, bounds.min_height), (800.0, 544.0));
        fits(bounds, work);
    }

    #[test]
    fn a_4k_screen_at_150_percent_is_capped() {
        let work = area(3840, 2120, 1.5);
        let bounds = initial_bounds(work);
        assert_eq!((bounds.width, bounds.height), (1440.0, 960.0));
        fits(bounds, work);
    }

    #[test]
    fn a_second_monitor_or_a_left_taskbar_offsets_the_position() {
        let work = WorkArea {
            x: 1920,
            y: 0,
            width: 2560,
            height: 1400,
            scale_factor: 2.0,
        };
        let bounds = initial_bounds(work);
        assert_eq!((bounds.width, bounds.height), (1101.0, 680.0));
        // Logical origin 960, then centred: 960 + (1280 − 1101) / 2.
        assert_eq!((bounds.x, bounds.y), (1050.0, 10.0));
        fits(bounds, work);
    }

    #[test]
    fn a_saved_size_larger_than_the_work_area_does_not_fit() {
        let laptop = area(1366, 728, 1.0);
        assert!(fits_work_area(1366, 728, laptop));
        assert!(!fits_work_area(1920, 728, laptop));
        assert!(!fits_work_area(1200, 1000, laptop));
    }

    #[test]
    fn a_missing_scale_factor_is_treated_as_100_percent() {
        assert_eq!(
            initial_bounds(area(1366, 728, 0.0)),
            initial_bounds(area(1366, 728, 1.0))
        );
        assert_eq!(
            initial_bounds(area(1366, 728, f64::NAN)),
            initial_bounds(area(1366, 728, 1.0))
        );
    }
}
