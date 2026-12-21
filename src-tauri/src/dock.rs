//! Stand-by: esconde a pílula sem uso e a traz de volta pelo topo da tela ou pelo atalho.

use std::{
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering::Relaxed},
    },
    thread,
    time::Duration,
};

use tauri::{Emitter, Manager, WebviewWindow};
use windows::{
    Win32::{
        Foundation::{ERROR_ALREADY_EXISTS, GetLastError, HANDLE, HWND, POINT, RECT, WAIT_OBJECT_0},
        System::Threading::{CreateEventW, SetEvent, WaitForSingleObject},
        UI::{
            Input::KeyboardAndMouse::{
                HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, MOD_SHIFT, RegisterHotKey,
                UnregisterHotKey, VK_SPACE,
            },
            Shell::{
                QUNS_BUSY, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN,
                SHQueryUserNotificationState,
            },
            WindowsAndMessaging::{
                GetCursorPos, GetWindowRect, MSG, PM_REMOVE, PeekMessageW, SW_HIDE,
                SW_SHOWNOACTIVATE, ShowWindowAsync, WM_HOTKEY,
            },
        },
    },
    core::w,
};

const TICK: Duration = Duration::from_millis(100);
/// Em passos de 100 ms.
const IDLE: u32 = 30;
const DWELL: u32 = 3;
const LEAVING: u32 = 4;

/// Coluna, painel, arrasto, menu ou aviso em andamento: não esconder.
pub static BUSY: AtomicBool = AtomicBool::new(false);
/// Pedido para mostrar a pílula, vindo da bandeja.
pub static SHOW: AtomicBool = AtomicBool::new(false);
pub static PINNED: AtomicBool = AtomicBool::new(false);
/// Algo em tela cheia: jogo, vídeo ou apresentação.
pub static FULL: AtomicBool = AtomicBool::new(false);
static SHORTCUT: OnceLock<&str> = OnceLock::new();
/// Atalho de traduzir a tela: (modificadores, tecla), trocado pelos Ajustes.
static TRANSLATE_KEY: Mutex<Option<(u32, u32)>> = Mutex::new(None);
static TRANSLATE_CHANGED: AtomicBool = AtomicBool::new(false);
/// O Windows aceitou o atalho de traduzir.
pub static TRANSLATE_OK: AtomicBool = AtomicBool::new(false);

pub fn set_translate_key(modifiers: u32, key: u32) {
    *TRANSLATE_KEY.lock().unwrap_or_else(|e| e.into_inner()) = Some((modifiers, key));
    TRANSLATE_CHANGED.store(true, Relaxed);
}

/// Só na thread que lê os atalhos.
fn register_translate() {
    let _ = unsafe { UnregisterHotKey(None, 2) };
    let wanted = *TRANSLATE_KEY.lock().unwrap_or_else(|e| e.into_inner());
    let ok = wanted.is_some_and(|(modifiers, key)| {
        key != 0 && unsafe { RegisterHotKey(None, 2, HOT_KEY_MODIFIERS(modifiers) | MOD_NOREPEAT, key) }.is_ok()
    });
    TRANSLATE_OK.store(ok, Relaxed);
}

/// O atalho que o Windows aceitou, se algum.
pub fn shortcut() -> Option<&'static str> {
    SHORTCUT.get().copied()
}

#[derive(Default)]
struct Input {
    near: bool,
    edge: bool,
    keep: bool,
    toggle: bool,
    /// Outra abertura do app: sempre mostra, nunca esconde.
    show: bool,
}

struct Dock {
    awake: bool,
    count: u32,
}

impl Dock {
    /// Devolve o novo estado quando ele muda.
    fn step(&mut self, input: &Input) -> Option<bool> {
        let change = if self.awake {
            let idle = !input.near && !input.keep && !input.show;
            self.count = if idle { self.count + 1 } else { 0 };
            self.count >= IDLE || (input.toggle && !input.keep)
        } else {
            self.count = if input.edge { self.count + 1 } else { 0 };
            self.count >= DWELL || input.toggle || input.show || input.keep
        };
        change.then(|| {
            self.awake = !self.awake;
            self.count = 0;
            self.awake
        })
    }
}

/// Sinal entre duas aberturas do app. `None` quando já há uma rodando, que então se mostra.
pub fn claim() -> Option<isize> {
    unsafe {
        let event = CreateEventW(None, false, false, w!("IconApp.Mostrar")).ok()?;
        if GetLastError() == ERROR_ALREADY_EXISTS {
            let _ = SetEvent(event);
            return None;
        }
        Some(event.0 as isize)
    }
}

fn register_shortcut() {
    // Outro programa pode já usar o primeiro.
    for (modifiers, name) in [
        (MOD_CONTROL | MOD_ALT, "Ctrl+Alt+Espaço"),
        (MOD_CONTROL | MOD_SHIFT, "Ctrl+Shift+Espaço"),
    ] {
        let key = u32::from(VK_SPACE.0);
        if unsafe { RegisterHotKey(None, 1, modifiers | MOD_NOREPEAT, key) }.is_ok() {
            let _ = SHORTCUT.set(name);
            return;
        }
    }
}

fn fullscreen() -> Option<bool> {
    let state = unsafe { SHQueryUserNotificationState() }.ok()?;
    Some(matches!(
        state,
        QUNS_BUSY | QUNS_RUNNING_D3D_FULL_SCREEN | QUNS_PRESENTATION_MODE
    ))
}

pub fn watch(window: WebviewWindow, signal: Option<isize>) -> Result<(), String> {
    let handle = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    thread::spawn(move || {
        let hwnd = HWND(handle as *mut _);
        // O Windows entrega o atalho à fila de mensagens da thread que o registrou.
        register_shortcut();
        let app = window.app_handle().clone();
        let mut dock = Dock { awake: true, count: 0 };
        let (mut full, mut visible, mut leaving, mut tick) = (false, true, 0, 0u32);
        loop {
            thread::sleep(TICK);
            tick = tick.wrapping_add(1);
            if tick % 10 == 0 {
                full = fullscreen().unwrap_or(full);
                FULL.store(full, Relaxed);
                let _ = crate::desktop::settle(&window);
            }
            let mut input = Input {
                keep: BUSY.load(Relaxed) || PINNED.load(Relaxed),
                ..Default::default()
            };
            if TRANSLATE_CHANGED.swap(false, Relaxed) {
                register_translate();
            }
            let mut message = MSG::default();
            while unsafe { PeekMessageW(&mut message, None, WM_HOTKEY, WM_HOTKEY, PM_REMOVE) }
                .as_bool()
            {
                if message.wParam.0 == 2 {
                    crate::translate::toggle(&app);
                } else {
                    input.toggle = true;
                }
            }
            input.show = SHOW.swap(false, Relaxed)
                | signal.is_some_and(|event| unsafe {
                WaitForSingleObject(HANDLE(event as *mut _), 0) == WAIT_OBJECT_0
            });
            let (mut cursor, mut rect) = (POINT::default(), RECT::default());
            if unsafe { GetCursorPos(&mut cursor).and(GetWindowRect(hwnd, &mut rect)) }.is_ok() {
                let across = (rect.left..rect.right).contains(&cursor.x);
                input.near = across && (rect.top..rect.bottom).contains(&cursor.y);
                input.edge = across && (rect.top..=rect.top + 1).contains(&cursor.y);
            }

            if !full && let Some(awake) = dock.step(&input) {
                if awake {
                    show(hwnd, &mut visible);
                } else {
                    leaving = LEAVING;
                }
                let _ = window.emit("dock", awake);
                if awake && (input.toggle || input.show) {
                    let _ = window.set_focus();
                }
            }
            leaving = if dock.awake { 0 } else { leaving.saturating_sub(1) };
            if full || (!dock.awake && leaving == 0) {
                if visible {
                    visible = false;
                    let _ = unsafe { ShowWindowAsync(hwnd, SW_HIDE) };
                }
            } else {
                show(hwnd, &mut visible);
            }
        }
    });
    Ok(())
}

fn show(hwnd: HWND, visible: &mut bool) {
    if !*visible {
        *visible = true;
        let _ = unsafe { ShowWindowAsync(hwnd, SW_SHOWNOACTIVATE) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(dock: &mut Dock, input: Input, ticks: u32) -> Vec<bool> {
        (0..ticks).filter_map(|_| dock.step(&input)).collect()
    }

    #[test]
    fn rests_when_idle_and_returns_from_the_edge() {
        let mut dock = Dock { awake: true, count: 0 };
        assert!(run(&mut dock, Input { near: true, ..Default::default() }, 100).is_empty());
        assert!(run(&mut dock, Input { keep: true, ..Default::default() }, 100).is_empty());
        assert!(run(&mut dock, Input::default(), IDLE - 1).is_empty());
        assert_eq!(run(&mut dock, Input::default(), 50), [false]);

        let edge = || Input { edge: true, near: true, ..Default::default() };
        // Passar rápido pelo topo não chama a pílula.
        assert!(run(&mut dock, edge(), DWELL - 1).is_empty());
        assert!(run(&mut dock, Input::default(), 1).is_empty());
        assert_eq!(run(&mut dock, edge(), 50), [true]);
    }

    #[test]
    fn shortcut_toggles_and_second_launch_only_shows() {
        let mut dock = Dock { awake: true, count: 0 };
        let toggle = || Input { toggle: true, ..Default::default() };
        let show = || Input { show: true, ..Default::default() };
        assert!(run(&mut dock, show(), 1).is_empty());
        assert_eq!(run(&mut dock, toggle(), 1), [false]);
        assert_eq!(run(&mut dock, toggle(), 1), [true]);
        assert_eq!(run(&mut dock, toggle(), 1), [false]);
        assert_eq!(run(&mut dock, show(), 1), [true]);
    }
}
