//! Ícone da bandeja, perto do relógio.

use std::sync::atomic::Ordering::Relaxed;

use tauri::{
    AppHandle, Emitter, Manager, Wry, include_image,
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
};

use crate::{autostart::Autostart, dock};

struct AutostartItem(CheckMenuItem<Wry>);

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    let item = |id: &str, text: &str| MenuItem::with_id(app, id, text, true, None::<&str>);
    let enabled = app.state::<Autostart>().enabled();
    let autostart = CheckMenuItem::with_id(
        app,
        "autostart",
        "Iniciar com o Windows",
        true,
        enabled,
        None::<&str>,
    )?;
    let menu = Menu::with_items(
        app,
        &[
            &item("show", "Mostrar a pílula")?,
            &item("cadastrar", "Cadastrar app")?,
            &item("ajustes", "Ajustes")?,
            &PredefinedMenuItem::separator(app)?,
            &item("icons", "Mostrar ou ocultar ícones da área de trabalho")?,
            &autostart,
            &PredefinedMenuItem::separator(app)?,
            &item("quit", "Sair")?,
        ],
    )?;
    app.manage(AutostartItem(autostart));
    TrayIconBuilder::with_id("main")
        .icon(include_image!("icons/tray.png"))
        .tooltip("IconApp")
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "show" => dock::SHOW.store(true, Relaxed),
            tab @ ("cadastrar" | "ajustes") => {
                dock::SHOW.store(true, Relaxed);
                let _ = app.emit("open-tab", tab);
            }
            "autostart" => {
                let enabled = !app.state::<Autostart>().enabled();
                let _ = set_autostart(app, enabled);
            }
            "icons" => {
                let app = app.clone();
                // Fora da thread da janela: o Explorer pode demorar.
                std::thread::spawn(move || {
                    if let Ok(visible) = crate::icons_visible() {
                        let _ = crate::show_icons(&app, !visible);
                    }
                });
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|_, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                dock::SHOW.store(true, Relaxed);
            }
        })
        .build(app)?;
    Ok(())
}

/// Muda a opção e mantém iguais o menu da bandeja e a tela de Ajustes.
pub fn set_autostart(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let autostart = app.state::<Autostart>();
    let result = autostart.set(enabled);
    let now = autostart.enabled();
    let _ = app.state::<AutostartItem>().0.set_checked(now);
    let _ = app.emit("autostart", now);
    result
}
