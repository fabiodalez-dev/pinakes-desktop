//! The three systems. Only the standard library and `notify-rust` are used here, so that the branch of a system can be
//! compiled by itself where the whole window cannot. Each branch has the same two things:
//! `show` hands one notice to the system, says whether the system took it and, where the system tells, calls `clicked`
//! when the person clicks it (Windows and Linux; on macOS see there);
//! `state` says whether there is somebody to hand it to, and whether it will carry the name of this program.
use notify_rust::Notification;
#[cfg(not(target_os = "macos"))]
use notify_rust::{NotificationHandle, NotificationResponse};
#[cfg(not(target_os = "macos"))]
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct State {
    /// There is somebody to hand a notice to.
    pub ready: bool,
    /// It carries the name and the icon of this program, and not those of another one that lends its own.
    pub own: bool,
    pub why: String,
}

/// A click is waited for by a thread of its own, which on Linux also keeps the notice where it is (GNOME takes away the
/// notices of a connection that closed). Past this many still unanswered, a new one is shown and nobody waits for it.
#[cfg(not(target_os = "macos"))]
const WAITERS: usize = 16;
#[cfg(not(target_os = "macos"))]
static WAITING: AtomicUsize = AtomicUsize::new(0);
#[cfg(not(target_os = "macos"))]
struct Seat;
#[cfg(not(target_os = "macos"))]
impl Seat {
    /// Counted first, and given back when there was no room: two that come together for the last seat may both go without, never both sit.
    fn take() -> Option<Seat> {
        if WAITING.fetch_add(1, Ordering::SeqCst) < WAITERS { return Some(Seat); }
        WAITING.fetch_sub(1, Ordering::SeqCst);
        None
    }
}
#[cfg(not(target_os = "macos"))]
impl Drop for Seat {
    fn drop(&mut self) { WAITING.fetch_sub(1, Ordering::SeqCst); }
}

#[cfg(not(target_os = "macos"))]
fn wait(seat: Seat, handle: NotificationHandle, clicked: impl FnOnce() + Send + 'static) {
    let job = move || {
        let _seat = seat;
        // the notice itself, or its button
        let _ = handle.wait_for_response(move |r: &NotificationResponse| if matches!(r, NotificationResponse::Default | NotificationResponse::Action(_)) { clicked() });
    };
    // a thread that does not start lets the handle go: the notice was shown all the same
    let _ = std::thread::Builder::new().name("avviso".into()).spawn(job);
}

#[cfg(target_os = "macos")]
mod os {
    use super::*;
    use std::sync::OnceLock;

    static WHO: OnceLock<Result<(), String>> = OnceLock::new();
    /// Inside `Pinakes Desktop.app` a notice has the name and the icon of the program. A binary run by itself, as in
    /// development, has no bundle the system knows: it borrows the Terminal's, or the notice would come from the Finder.
    fn bundled() -> bool { std::env::current_exe().is_ok_and(|p| p.to_string_lossy().contains(".app/Contents/MacOS/")) }
    /// Who is speaking is said once, before the first notice: the notification centre asks the bundle only then.
    fn who(id: &str) -> Result<(), String> {
        WHO.get_or_init(|| notify_rust::set_application(if bundled() { id } else { "com.apple.Terminal" }).map_err(|e| e.to_string())).clone()
    }
    /// Nothing is asked to the system here: whether it may show them is asked by macOS itself, at the first notice,
    /// and what the person answered cannot be read back.
    pub fn state(_id: &str) -> State {
        let why = WHO.get().and_then(|r| r.clone().err()).unwrap_or_default();
        State { ready: why.is_empty(), own: bundled(), why }
    }
    /// Nobody waits for the click. Through this crate a wait asks the notification centre twice a second whether the
    /// notice is still there, for as long as it is: measured, about one hundredth of a processor for a notice that may
    /// stay for days. What a click does is then the system's own: nothing here hears of it, so no page is opened.
    pub fn show(id: &str, title: &str, text: &str, _open: &str, _clicked: impl FnOnce() + Send + 'static) -> Result<(), String> {
        who(id)?;
        let mut n = Notification::new();
        n.summary(title).body(text).sound_name("NSUserNotificationDefaultSoundName");
        // The notification centre of before macOS 11, the only one this crate reaches with this Rust, answers nothing
        // when it takes a notice: the handle sends it as it is let go, and comes back when the centre has it.
        drop(n.show().map_err(|e| e.to_string())?);
        Ok(())
    }
}

#[cfg(windows)]
mod os {
    use super::*;

    /// The installers of Tauri, NSIS and MSI alike, write the id of the program on the shortcut they put in the Start
    /// menu. A toast has the name and the icon of the program only with that same id, and only while such a shortcut is
    /// there: a copy that was never installed, or a development build, speaks with the id of PowerShell, which every Windows has.
    fn installed() -> bool {
        const LINK: &str = "Pinakes Desktop.lnk";
        ["APPDATA", "ProgramData"].into_iter().filter_map(std::env::var_os).map(|d| std::path::PathBuf::from(d).join("Microsoft").join("Windows").join("Start Menu").join("Programs")).any(|d| {
            // NSIS puts it there or in a folder the person chose, MSI in a folder by the name of the program
            d.join(LINK).exists() || std::fs::read_dir(&d).is_ok_and(|l| l.flatten().any(|e| e.path().join(LINK).exists()))
        })
    }
    pub fn state(_id: &str) -> State { State { ready: true, own: installed(), why: String::new() } }
    pub fn show(id: &str, title: &str, text: &str, _open: &str, clicked: impl FnOnce() + Send + 'static) -> Result<(), String> {
        let mut n = Notification::new();
        // a toast with no sound named is silent
        n.summary(title).body(text).sound_name("Default");
        if installed() { n.app_id(id); }
        let handle = n.show().map_err(|e| e.to_string())?;
        // a click on the toast itself is told: it needs no button
        match Seat::take() { Some(seat) => wait(seat, handle, clicked), None => drop(handle) }
        Ok(())
    }
}

#[cfg(all(unix, not(target_os = "macos")))]
mod os {
    use super::*;

    /// As the packages of Tauri install it (deb, rpm, AppImage): `Pinakes Desktop.desktop`, with an icon by the name of the binary.
    const ENTRY: &str = "Pinakes Desktop";
    const ICON: &str = "pinakes-desktop";
    /// A session where nobody shows notices (a bare window manager, a container) is not a fault: the list of the program remains.
    pub fn state(_id: &str) -> State {
        let why = notify_rust::get_server_information().err().map(|e| e.to_string()).unwrap_or_default();
        State { ready: why.is_empty(), own: true, why }
    }
    pub fn show(_id: &str, title: &str, text: &str, open: &str, clicked: impl FnOnce() + Send + 'static) -> Result<(), String> {
        // where the text is read as markup, a title with «&» or «<» would be cut short or not shown at all
        let markup = notify_rust::get_capabilities().is_ok_and(|c| c.iter().any(|x| x == "body-markup"));
        let text = if markup { text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;") } else { text.to_string() };
        let mut n = Notification::new();
        n.appname(ENTRY).summary(title).body(&text).icon(ICON).hint(notify_rust::Hint::DesktopEntry(ENTRY.into()));
        let seat = Seat::take();
        // «default» is the click on the notice itself: most desktops show no button for it
        if seat.is_some() { n.action("default", open); }
        let handle = n.show().map_err(|e| e.to_string())?;
        match seat { Some(seat) => wait(seat, handle, clicked), None => drop(handle) }
        Ok(())
    }
}

pub use os::{show, state};
