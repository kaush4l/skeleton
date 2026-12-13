//! Motion: how things move. Every movement is a spring, so it can be
//! interrupted and turned around mid-way and keeps its speed: GPUI keeps a
//! spring's position and velocity by element id, from frame to frame. A
//! spring is named the way Apple names them, by two numbers a person can
//! judge: how quickly it gets there (`response`, in seconds) and how much
//! it overshoots (`damping_ratio`: 1 not at all, less than 1 bounces).
//!
//! A person who finds motion hard can ask the system to reduce it. GPUI
//! does not read that setting itself, so `follow_system` reads it and tells
//! GPUI, at start; GPUI then skips every spring and draws the element where
//! the spring ends. On macOS it is read at start only, so a change shows at
//! the next start; in a browser it is read at start and each change is
//! followed. Other desktops have no reader yet, so motion stays on there.

use gpui::{App, SpringConfig};

/// Arriving: a card appearing on the page. No overshoot, as nothing
/// threw it.
pub const ARRIVE: SpringConfig = spring(0.4, 1.0);

/// Answering the pointer: a highlight under it. Quick, so it feels
/// direct, and no overshoot.
pub const ANSWER: SpringConfig = spring(0.2, 1.0);

/// The browser's question: true while the person asks for reduced motion.
#[cfg(target_family = "wasm")]
const REDUCED_QUERY: &str = "(prefers-reduced-motion: reduce)";

/// Tell GPUI whether macOS asks for reduced motion, read once: the
/// setting as `defaults read com.apple.universalaccess reduceMotion`
/// prints it (a few ms, at start).
#[cfg(target_os = "macos")]
pub fn follow_system(cx: &mut App) {
    // A missing key is a person who never turned it on: off, nothing to
    // report. A command that did not run at all is reported.
    match std::process::Command::new("defaults").args(["read", "com.apple.universalaccess", "reduceMotion"]).output() {
        Ok(printed) => cx.set_reduce_motion(asks_for_reduced_motion(&String::from_utf8_lossy(&printed.stdout))),
        Err(problem) => crate::report(&format!("reduced motion not read, so motion stays on: {problem}")),
    }
}

/// What `defaults read` printed means reduced motion only when it is "1";
/// anything else (nothing, "0", an error) means motion stays on.
#[cfg(target_os = "macos")]
fn asks_for_reduced_motion(printed: &str) -> bool {
    printed.trim() == "1"
}

/// Tell GPUI whether the browser asks for reduced motion, at start and at
/// each change while the page is open.
#[cfg(target_family = "wasm")]
pub fn follow_system(cx: &mut App) {
    use wasm_bindgen::JsCast;
    use wasm_bindgen::closure::Closure;
    use web_sys::MediaQueryListEvent;

    let Some(window) = web_sys::window() else {
        crate::report("reduced motion not read (this page has no window), so motion stays on");
        return;
    };
    let query = match window.match_media(REDUCED_QUERY) {
        Ok(Some(query)) => query,
        Ok(None) => {
            crate::report("reduced motion not read (the browser has no answer for it), so motion stays on");
            return;
        }
        Err(problem) => {
            crate::report(&format!("reduced motion not read, so motion stays on: {problem:?}"));
            return;
        }
    };
    cx.set_reduce_motion(query.matches());
    // A change reaches the app through its handle, as `skeleton.call` does. The
    // event carries the new answer, so the listener keeps nothing else.
    let app = cx.to_async();
    let on_change = Closure::<dyn FnMut(MediaQueryListEvent)>::new(move |event: MediaQueryListEvent| {
        app.update(|cx| cx.set_reduce_motion(event.matches()));
    });
    if let Err(problem) = query.add_event_listener_with_callback("change", on_change.as_ref().unchecked_ref()) {
        crate::report(&format!("reduced motion is read at start only (its changes cannot be followed): {problem:?}"));
    }
    // The listener must outlive this function, for as long as the page is
    // open: `forget` hands it to the browser. Dropped here, it would fail
    // when the browser next calls it.
    on_change.forget();
}

/// Other desktops (Linux, Windows): GPUI does not read the setting there
/// and the app has no reader yet, so motion stays on. A known limit.
#[cfg(not(any(target_os = "macos", target_family = "wasm")))]
pub fn follow_system(_cx: &mut App) {}

/// A spring from Apple's two numbers, for a mass of 1: the stiffness
/// swings it once per `response` seconds, (2π / response)², and the
/// damping is the ratio's share of what stops all overshoot, 4π · ratio /
/// response.
pub const fn spring(response: f32, damping_ratio: f32) -> SpringConfig {
    let frequency = std::f32::consts::TAU / response;
    SpringConfig::new(frequency * frequency, 2.0 * damping_ratio * frequency, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::f32::consts::TAU;

    #[test]
    fn a_spring_is_set_by_how_quick_and_how_bouncy() {
        // The natural frequency is one full swing per `response` seconds;
        // the damping ratio is what was asked for.
        let (frequency, ratio) = spring(0.4, 1.0).canonical();
        assert!((frequency - TAU / 0.4).abs() < 1e-3, "{frequency}");
        assert!((ratio - 1.0).abs() < 1e-5, "{ratio}");
        let (_, bouncy) = spring(0.3, 0.8).canonical();
        assert!((bouncy - 0.8).abs() < 1e-5, "{bouncy}");
    }

    /// What `defaults read` printed: only "1" asks for reduced motion. A
    /// missing key prints nothing to stdout (the error goes to stderr).
    #[cfg(target_os = "macos")]
    #[test]
    fn macos_asks_for_reduced_motion_only_when_it_prints_1() {
        assert!(asks_for_reduced_motion("1\n"));
        assert!(asks_for_reduced_motion(" 1 "));
        assert!(!asks_for_reduced_motion("0\n"));
        assert!(!asks_for_reduced_motion(""));
        assert!(!asks_for_reduced_motion("Could not find key 'reduceMotion'"));
        assert!(!asks_for_reduced_motion("11"));
    }

    #[test]
    fn an_answer_is_quicker_than_an_arrival() {
        let start = gpui::SpringState { position: 0.0, velocity: 0.0 };
        assert!(ANSWER.settle_time(start, 1.0, 0.001) < ARRIVE.settle_time(start, 1.0, 0.001));
    }
}
