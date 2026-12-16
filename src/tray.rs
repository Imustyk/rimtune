//! System tray icon (Windows). Other platforms get a stub without a tray.

#[cfg(target_os = "windows")]
pub use windows_tray::{quit_requested, show_running_instance, Tray};

#[cfg(target_os = "windows")]
mod windows_tray {
    use eframe::egui;
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::cell::RefCell;
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

    static QUIT: AtomicBool = AtomicBool::new(false);

    const SW_HIDE: i32 = 0;
    const SW_SHOW: i32 = 5;
    const SW_RESTORE: i32 = 9;
    const ERROR_ALREADY_EXISTS: u32 = 183;

    #[link(name = "user32")]
    unsafe extern "system" {
        fn ShowWindow(hwnd: *mut c_void, command: i32) -> i32;
        fn IsIconic(hwnd: *mut c_void) -> i32;
        fn SetForegroundWindow(hwnd: *mut c_void) -> i32;
        fn FindWindowW(class: *const u16, title: *const u16) -> *mut c_void;
    }

    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn CreateMutexW(security: *const c_void, owner: i32, name: *const u16) -> *mut c_void;
        fn GetLastError() -> u32;
    }

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    /// `hwnd` is an address-sized integer so event handlers can be `Send`.
    fn show_window(hwnd: isize) {
        let hwnd = hwnd as *mut c_void;
        // SAFETY: these calls accept any handle value and fail harmlessly
        // if the window no longer exists.
        unsafe {
            ShowWindow(hwnd, if IsIconic(hwnd) != 0 { SW_RESTORE } else { SW_SHOW });
            SetForegroundWindow(hwnd);
        }
    }

    /// True when another copy is already running; its window is brought up.
    pub fn show_running_instance() -> bool {
        let name = wide("RimTune-single-instance");
        let title = wide("RimTune");
        // SAFETY: both strings are NUL-terminated and outlive the calls. The
        // mutex handle is kept open on purpose until the process exits.
        unsafe {
            CreateMutexW(std::ptr::null(), 0, name.as_ptr());
            if GetLastError() != ERROR_ALREADY_EXISTS {
                return false;
            }
            let hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if !hwnd.is_null() {
                show_window(hwnd as isize);
            }
        }
        true
    }

    /// Set by "Quit" in the tray menu.
    pub fn quit_requested() -> bool {
        QUIT.load(Ordering::Relaxed)
    }

    pub struct Tray {
        icon: TrayIcon,
        hwnd: isize,
        profile: RefCell<String>,
    }

    impl Tray {
        pub fn new(cc: &eframe::CreationContext<'_>) -> Option<Self> {
            let RawWindowHandle::Win32(handle) = cc.window_handle().ok()?.as_raw() else {
                return None;
            };
            let hwnd = handle.hwnd.get();

            let menu = Menu::new();
            let open = MenuItem::new("Open RimTune", true, None);
            let quit = MenuItem::new("Quit", true, None);
            menu.append_items(&[&open, &PredefinedMenuItem::separator(), &quit])
                .ok()?;

            let image = crate::app_icon();
            let icon = TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_menu_on_left_click(false)
                .with_tooltip("RimTune")
                .with_icon(Icon::from_rgba(image.rgba, image.width, image.height).ok()?)
                .build()
                .ok()?;

            let ctx: egui::Context = cc.egui_ctx.clone();
            TrayIconEvent::set_event_handler(Some(move |event| {
                if let TrayIconEvent::Click {
                    button: MouseButton::Left,
                    ..
                } = event
                {
                    show_window(hwnd);
                    ctx.request_repaint();
                }
            }));

            let ctx = cc.egui_ctx.clone();
            let quit_id = quit.id().clone();
            MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
                if event.id == quit_id {
                    QUIT.store(true, Ordering::Relaxed);
                }
                // A hidden window gets no frames, so show it to let the app
                // close normally and release the wheel.
                show_window(hwnd);
                ctx.request_repaint();
            }));

            Some(Self {
                icon,
                hwnd,
                profile: RefCell::new(String::new()),
            })
        }

        pub fn hide_window(&self) {
            // SAFETY: the handle belongs to this process's own window.
            unsafe {
                ShowWindow(self.hwnd as *mut c_void, SW_HIDE);
            }
        }

        /// Show the active profile when the pointer rests on the icon.
        pub fn set_profile(&self, name: &str) {
            if *self.profile.borrow() != name {
                let _ = self.icon.set_tooltip(Some(format!("RimTune \u{2013} {name}")));
                *self.profile.borrow_mut() = name.to_string();
            }
        }
    }
}

#[cfg(not(target_os = "windows"))]
mod stub {
    pub struct Tray;

    impl Tray {
        pub fn new(_cc: &eframe::CreationContext<'_>) -> Option<Self> {
            None
        }
        pub fn hide_window(&self) {}
        pub fn set_profile(&self, _name: &str) {}
    }

    pub fn quit_requested() -> bool {
        false
    }

    pub fn show_running_instance() -> bool {
        false
    }
}

#[cfg(not(target_os = "windows"))]
pub use stub::{quit_requested, show_running_instance, Tray};
