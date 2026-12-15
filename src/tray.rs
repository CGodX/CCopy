use std::cell::Cell;
use std::rc::Rc;

use crate::platform::ForegroundWindow;
use crate::ui::MainWindow;
use slint::{ComponentHandle, Timer, TimerMode, Weak};
use tray_icon::menu::{Menu, MenuItem, MenuEvent};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub fn create_tray_icon(
    app: Weak<MainWindow>,
    paste_target: Rc<Cell<Option<ForegroundWindow>>>,
    on_settings: Box<dyn Fn()>,
) -> Option<TrayIcon> {
    #[cfg(target_os = "macos")]
    let rgba = include_bytes!("../packager/tray-macos.rgba");
    #[cfg(not(target_os = "macos"))]
    let rgba = include_bytes!("../packager/tray-color.rgba");

    let icon = Icon::from_rgba(rgba.to_vec(), 32, 32).ok()?;
    let menu = Menu::new();
    let settings_item = MenuItem::new("设置", true, None);
    let quit = MenuItem::new("退出", true, None);
    let _ = menu.append(&settings_item);
    let _ = menu.append(&quit);

    let builder = TrayIconBuilder::new()
        .with_icon(icon)
        .with_menu(Box::new(menu))
        .with_menu_on_left_click(false)
        .with_tooltip("CCopy");
    #[cfg(target_os = "macos")]
    let builder = builder.with_icon_as_template(true);
    let tray = match builder.build() {
        Ok(tray) => tray,
        Err(_) => return None,
    };

    let app_weak = app.clone();
    let tray_timer = Timer::default();
    tray_timer.start(TimerMode::Repeated, std::time::Duration::from_millis(50), move || {
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click { button, button_state, .. } = event {
                if button == MouseButton::Left && button_state == MouseButtonState::Up {
                    if let Some(app) = app_weak.upgrade() {
                        crate::platform::open_panel_for_target(&app, &paste_target);
                    }
                }
            }
        }
    });

    let app_weak = app.clone();
    let menu_timer = Timer::default();
    menu_timer.start(TimerMode::Repeated, std::time::Duration::from_millis(50), move || {
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == settings_item.id() {
                on_settings();
            } else if event.id == quit.id() {
                if let Some(app) = app_weak.upgrade() {
                    app.hide().ok();
                    let _ = slint::quit_event_loop();
                }
            }
        }
    });

    let _keep = Box::leak(Box::new((tray_timer, menu_timer)));

    Some(tray)
}
