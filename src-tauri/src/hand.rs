//! A "mão": faz na janela combinada o passo que a IA escolheu. Primeiro tenta pela
//! acessibilidade do Windows (apertar um botão, preencher um campo), que não mexe
//! no mouse. Só quando não dá usa mouse e teclado simulados, e então confere antes
//! que a janela da frente ainda é a combinada.
//!
//! Regras que valem sempre:
//! - nunca digita em campo de senha;
//! - só age dentro da janela da tarefa;
//! - Esc ou o botão Parar interrompem na hora;
//! - no máximo `MAX_STEPS` passos por tarefa.

#![allow(dead_code)]

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};

use serde::Deserialize;
use windows::{
    Win32::{
        Foundation::{HWND, RECT},
        UI::{
            Accessibility::*,
            Input::KeyboardAndMouse::*,
            WindowsAndMessaging::{
                GetForegroundWindow, GetSystemMetrics, GetWindowRect, IsIconic, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
                SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SW_RESTORE, SetForegroundWindow, ShowWindow,
            },
        },
    },
    core::BSTR,
};

use crate::uia::{self, Element, Window};

pub const MAX_STEPS: usize = 25;

/// Nos testes, as janelas falsas vão uma de cada vez, como no app.
#[cfg(test)]
pub static TEST_WINDOWS: Mutex<()> = Mutex::new(());

/// A tarefa que está rodando agora, para o botão Parar achar.
static CURRENT: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

/// O botão Parar.
pub fn stop() {
    if let Some(flag) = CURRENT.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        flag.store(true, Ordering::SeqCst);
    }
}

fn esc_pressed() -> bool {
    unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) as u16 & 0x8000 != 0 }
}

/// Um passo que a IA pede.
#[derive(Deserialize, Debug, Clone, PartialEq)]
#[serde(tag = "action", rename_all = "camelCase")]
pub enum Step {
    /// Clicar num elemento da lista.
    Click { id: usize },
    /// Escrever num campo (ou onde estiver o cursor, sem id).
    Type { id: Option<usize>, text: String },
    /// Teclas, como "enter", "ctrl+l" ou "alt+seta esquerda".
    Key { keys: String },
    /// Rolar: positivo desce, negativo sobe.
    Scroll { id: Option<usize>, amount: i32 },
    /// Abrir um atalho do app, como spotify:search:nome.
    Open { target: String },
    /// Esperar a tela mudar, em milissegundos (até 3 s).
    Wait { ms: u64 },
    /// Terminou: o texto diz o que aconteceu.
    Done { text: String },
}

/// Uma tarefa aprovada: a janela, o limite e quantos passos já foram.
pub struct Task {
    pub window: Window,
    pub steps: usize,
    /// A tela como a IA viu: o número que ela escolhe vale para esta lista.
    pub seen: Vec<Element>,
    halt: Arc<AtomicBool>,
}

impl Task {
    pub fn new(window: Window) -> Self {
        let halt = Arc::new(AtomicBool::new(false));
        *CURRENT.lock().unwrap_or_else(|e| e.into_inner()) = Some(halt.clone());
        Self { window, steps: 0, seen: Vec::new(), halt }
    }

    /// Parou pelo botão ou pela tecla Esc?
    pub fn stopped(&self) -> bool {
        if esc_pressed() {
            self.halt.store(true, Ordering::SeqCst);
        }
        self.halt.load(Ordering::SeqCst)
    }

    /// Faz um passo e conta o que aconteceu, para a IA olhar de novo.
    pub fn run(&mut self, step: &Step) -> Result<String, String> {
        if self.stopped() {
            return Err("Parei porque você pediu".into());
        }
        self.steps += 1;
        if self.steps > MAX_STEPS {
            return Err(format!("Parei: já foram {MAX_STEPS} passos"));
        }
        let hwnd = self.window.hwnd;
        match step {
            Step::Done { text } => Ok(text.clone()),
            Step::Open { target } => {
                let link = crate::shortcuts::check(&self.window.program, target)?;
                crate::shell::open(std::path::Path::new(&link)).map_err(|e| format!("O atalho não abriu: {e}"))?;
                std::thread::sleep(std::time::Duration::from_millis(1200));
                Ok(format!("Abri o atalho {link}"))
            }
            Step::Wait { ms } => {
                let mut left = (*ms).min(3000);
                while left > 0 {
                    if self.stopped() {
                        return Err("Parei porque você pediu".into());
                    }
                    std::thread::sleep(std::time::Duration::from_millis(left.min(100)));
                    left = left.saturating_sub(100);
                }
                Ok("Esperei".into())
            }
            Step::Click { id } => {
                let (element, native) = pick(hwnd, *id, &self.seen)?;
                if element.password {
                    return Err("Esse é um campo de senha: essa parte é com você".into());
                }
                if !element.enabled {
                    return Err(format!("\"{}\" está desativado", element.name));
                }
                if press(&native) {
                    return Ok(format!("Cliquei em \"{}\"", element.name));
                }
                self.front()?;
                click(&self.window, element.x, element.y)?;
                Ok(format!("Cliquei em \"{}\" com o mouse", element.name))
            }
            Step::Type { id, text } => {
                let text: String = text.chars().take(500).collect();
                if let Some(id) = id {
                    let (element, native) = pick(hwnd, *id, &self.seen)?;
                    if element.password {
                        return Err("Esse é um campo de senha: essa parte é com você".into());
                    }
                    if fill(&native, &text) {
                        return Ok(if element.name.is_empty() { format!("Escrevi \"{text}\" no campo") } else { format!("Escrevi \"{text}\" em \"{}\"", element.name) });
                    }
                    self.front()?;
                    let _ = unsafe { native.SetFocus() };
                }
                self.front()?;
                if focused_password() {
                    return Err("O cursor está num campo de senha: essa parte é com você".into());
                }
                write(&text, &self.halt)?;
                Ok(format!("Escrevi \"{text}\""))
            }
            Step::Key { keys } => {
                let codes = parse_keys(keys)?;
                self.front()?;
                if focused_password() {
                    return Err("O cursor está num campo de senha: essa parte é com você".into());
                }
                send_keys(&codes)?;
                Ok(format!("Apertei {keys}"))
            }
            Step::Scroll { id, amount } => {
                let (x, y) = match id {
                    Some(id) => pick(hwnd, *id, &self.seen).map(|(e, _)| (e.x, e.y))?,
                    None => center(hwnd),
                };
                self.front()?;
                scroll(&self.window, x, y, *amount)?;
                Ok(if *amount > 0 { "Rolei para baixo".into() } else { "Rolei para cima".into() })
            }
        }
    }

    /// Traz a janela de volta, para poder ler.
    pub fn show(&self) -> Result<(), String> {
        self.front()
    }

    /// Traz a janela para frente e confere: se outra ficar na frente, para.
    fn front(&self) -> Result<(), String> {
        let hwnd = HWND(self.window.hwnd as *mut _);
        unsafe {
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }
            if GetForegroundWindow() != hwnd {
                let _ = SetForegroundWindow(hwnd);
                std::thread::sleep(std::time::Duration::from_millis(150));
            }
            if GetForegroundWindow() != hwnd {
                return Err(format!("Outra janela ficou na frente de \"{}\": parei para não clicar no lugar errado", self.window.title));
            }
        }
        Ok(())
    }
}

/// O elemento da lista, lido de novo agora: a tela pode ter mudado.
/// O elemento que a IA viu, achado de novo agora: a tela pode ter mudado e os
/// números também. Vale o mesmo tipo e o mesmo nome, o mais perto de onde estava.
fn pick(hwnd: isize, id: usize, seen: &[Element]) -> Result<(Element, IUIAutomationElement), String> {
    let hidden = cfg!(test);
    let lost = || format!("O elemento {id} não está mais na tela: vou olhar de novo");
    let now = uia::scan(hwnd, hidden)?;
    let Some(wanted) = seen.iter().find(|e| e.id == id) else {
        // Sem a tela de antes (só nos testes da mão), vale o número.
        return if seen.is_empty() { now.into_iter().find(|(e, _)| e.id == id).ok_or_else(lost) } else { Err(lost()) };
    };
    now.into_iter()
        .filter(|(e, _)| e.role == wanted.role && e.name == wanted.name)
        .min_by_key(|(e, _)| (e.x - wanted.x).abs() + (e.y - wanted.y).abs())
        .ok_or_else(lost)
}

/// Aperta pela acessibilidade: botão, caixa de marcar ou item de lista.
fn press(element: &IUIAutomationElement) -> bool {
    unsafe {
        if let Ok(invoke) = element.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId) {
            if invoke.Invoke().is_ok() {
                return true;
            }
        }
        if let Ok(toggle) = element.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId) {
            if toggle.Toggle().is_ok() {
                return true;
            }
        }
        if let Ok(item) = element.GetCurrentPatternAs::<IUIAutomationSelectionItemPattern>(UIA_SelectionItemPatternId) {
            if item.Select().is_ok() {
                return true;
            }
        }
    }
    false
}

/// Preenche um campo pela acessibilidade, sem teclado.
fn fill(element: &IUIAutomationElement, text: &str) -> bool {
    unsafe {
        element
            .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
            .and_then(|value| value.SetValue(&BSTR::from(text)))
            .is_ok()
    }
}

fn focused_password() -> bool {
    use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, CoCreateInstance};
    unsafe {
        let Ok(automation) = CoCreateInstance::<_, IUIAutomation>(&CUIAutomation, None, CLSCTX_INPROC_SERVER) else {
            return false;
        };
        automation.GetFocusedElement().and_then(|e| e.CurrentIsPassword()).is_ok_and(|p| p.as_bool())
    }
}

fn window_rect(hwnd: isize) -> RECT {
    let mut rect = RECT::default();
    let _ = unsafe { GetWindowRect(HWND(hwnd as *mut _), &mut rect) };
    rect
}

fn center(hwnd: isize) -> (i32, i32) {
    let r = window_rect(hwnd);
    ((r.left + r.right) / 2, (r.top + r.bottom) / 2)
}

/// O ponto precisa estar dentro da janela da tarefa.
fn inside(rect: &RECT, x: i32, y: i32) -> bool {
    x >= rect.left && x < rect.right && y >= rect.top && y < rect.bottom
}

/// Pixels da tela para a escala 0..65535 do SendInput, em todos os monitores.
fn absolute(x: i32, y: i32, screen: (i32, i32, i32, i32)) -> (i32, i32) {
    let (left, top, width, height) = screen;
    let scale = |v: i32, start: i32, size: i32| ((v - start) as i64 * 65535 / (size.max(2) - 1) as i64) as i32;
    (scale(x, left, width), scale(y, top, height))
}

fn screen() -> (i32, i32, i32, i32) {
    unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    }
}

fn mouse(flags: MOUSE_EVENT_FLAGS, x: i32, y: i32, data: i32) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT { dx: x, dy: y, mouseData: data as u32, dwFlags: flags, time: 0, dwExtraInfo: 0 },
        },
    }
}

fn send(inputs: &[INPUT]) -> Result<(), String> {
    let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() { Ok(()) } else { Err("O Windows não deixou simular o mouse ou o teclado".into()) }
}

fn click(window: &Window, x: i32, y: i32) -> Result<(), String> {
    if !inside(&window_rect(window.hwnd), x, y) {
        return Err("Esse ponto fica fora da janela: não cliquei".into());
    }
    let (ax, ay) = absolute(x, y, screen());
    let at = MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
    send(&[
        mouse(at | MOUSEEVENTF_MOVE, ax, ay, 0),
        mouse(at | MOUSEEVENTF_LEFTDOWN, ax, ay, 0),
        mouse(at | MOUSEEVENTF_LEFTUP, ax, ay, 0),
    ])
}

fn scroll(window: &Window, x: i32, y: i32, amount: i32) -> Result<(), String> {
    if !inside(&window_rect(window.hwnd), x, y) {
        return Err("Esse ponto fica fora da janela: não rolei".into());
    }
    let (ax, ay) = absolute(x, y, screen());
    let at = MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK;
    let notches = amount.clamp(-15, 15);
    send(&[mouse(at | MOUSEEVENTF_MOVE, ax, ay, 0), mouse(MOUSEEVENTF_WHEEL, 0, 0, -notches * 120)])
}

fn key(code: VIRTUAL_KEY, up: bool, unicode: u16) -> INPUT {
    let mut flags = if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) };
    if unicode != 0 {
        flags |= KEYEVENTF_UNICODE;
    }
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: code, wScan: unicode, dwFlags: flags, time: 0, dwExtraInfo: 0 } },
    }
}

/// Escreve letra por letra, parando se a pessoa apertar Esc.
fn write(text: &str, halt: &AtomicBool) -> Result<(), String> {
    for chunk in text.encode_utf16().collect::<Vec<_>>().chunks(20) {
        if esc_pressed() || halt.load(Ordering::SeqCst) {
            return Err("Parei porque você pediu".into());
        }
        let inputs: Vec<INPUT> =
            chunk.iter().flat_map(|&unit| [key(VIRTUAL_KEY(0), false, unit), key(VIRTUAL_KEY(0), true, unit)]).collect();
        send(&inputs)?;
        std::thread::sleep(std::time::Duration::from_millis(15));
    }
    Ok(())
}

/// "ctrl+shift+t" vira a lista de teclas. Só teclas conhecidas.
pub fn parse_keys(keys: &str) -> Result<Vec<VIRTUAL_KEY>, String> {
    let mut out = Vec::new();
    for part in keys.split('+').map(|p| p.trim().to_lowercase()) {
        let code = match part.as_str() {
            "ctrl" | "control" => VK_CONTROL,
            "shift" => VK_SHIFT,
            "alt" => VK_MENU,
            "enter" | "return" => VK_RETURN,
            "tab" => VK_TAB,
            "esc" | "escape" => VK_ESCAPE,
            "espaço" | "space" => VK_SPACE,
            "backspace" | "apagar" => VK_BACK,
            "delete" | "del" => VK_DELETE,
            "seta cima" | "up" => VK_UP,
            "seta baixo" | "down" => VK_DOWN,
            "seta esquerda" | "left" => VK_LEFT,
            "seta direita" | "right" => VK_RIGHT,
            "home" => VK_HOME,
            "end" => VK_END,
            "pageup" => VK_PRIOR,
            "pagedown" => VK_NEXT,
            "play" | "playpause" => VK_MEDIA_PLAY_PAUSE,
            "próxima" | "next" => VK_MEDIA_NEXT_TRACK,
            "anterior" | "previous" => VK_MEDIA_PREV_TRACK,
            // A tecla Windows abriria coisas fora da janela da tarefa.
            "win" | "windows" => return Err("A tecla Windows não é permitida".into()),
            f if f.starts_with('f') && f[1..].parse::<u16>().is_ok_and(|n| (1..=12).contains(&n)) => {
                VIRTUAL_KEY(VK_F1.0 + f[1..].parse::<u16>().unwrap() - 1)
            }
            one if one.chars().count() == 1 && one.chars().all(|c| c.is_ascii_alphanumeric()) => {
                VIRTUAL_KEY(one.to_ascii_uppercase().as_bytes()[0] as u16)
            }
            other => return Err(format!("Não conheço a tecla \"{other}\"")),
        };
        out.push(code);
    }
    // Atalhos que fecham ou trocam de janela ficam de fora.
    let has = |k: VIRTUAL_KEY| out.contains(&k);
    if has(VK_MENU) && (has(VK_F4) || has(VK_TAB)) || has(VK_CONTROL) && has(VK_MENU) && has(VK_DELETE) {
        return Err("Esse atalho fecha ou troca de janela: não é permitido".into());
    }
    if out.is_empty() { Err("Diga qual tecla".into()) } else { Ok(out) }
}

fn send_keys(codes: &[VIRTUAL_KEY]) -> Result<(), String> {
    let mut inputs: Vec<INPUT> = codes.iter().map(|&c| key(c, false, 0)).collect();
    inputs.extend(codes.iter().rev().map(|&c| key(c, true, 0)));
    send(&inputs)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use windows::{
        Win32::{
            Foundation::LPARAM,
            System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
            UI::WindowsAndMessaging::{
                BS_AUTOCHECKBOX, CreateWindowExW, DispatchMessageW, ES_PASSWORD, GetMessageW, GetWindowTextW, MSG,
                PostThreadMessageW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_QUIT, WS_CHILD,
                WS_OVERLAPPEDWINDOW, WS_VISIBLE,
            },
        },
        core::{PCWSTR, w},
    };

    struct Fake {
        main: isize,
        field: isize,
        thread: u32,
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = unsafe { PostThreadMessageW(self.thread, WM_QUIT, Default::default(), LPARAM(0)) };
        }
    }

    /// Janela longe da tela: nada aqui aparece nem mexe no mouse da pessoa.
    fn fake() -> Fake {
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || unsafe {
            let instance = GetModuleHandleW(None).unwrap();
            let main = CreateWindowExW(
                windows::Win32::UI::WindowsAndMessaging::WS_EX_NOACTIVATE, w!("STATIC"), w!("Mão do IconApp"), WS_OVERLAPPEDWINDOW,
                -7000, -7000, 400, 300, None, None, Some(instance.into()), None,
            )
            .unwrap();
            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(main, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE);
            let child = |class: PCWSTR, text: PCWSTR, style: u32, y| {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0), class, text, WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
                    10, y, 200, 30, Some(main), None, Some(instance.into()), None,
                )
                .unwrap()
            };
            child(w!("BUTTON"), w!("Tocar"), BS_AUTOCHECKBOX as u32, 10);
            let field = child(w!("EDIT"), w!(""), 0, 50);
            child(w!("EDIT"), w!(""), ES_PASSWORD as u32, 90);
            send.send((main.0 as isize, field.0 as isize, GetCurrentThreadId())).unwrap();
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        });
        let (main, field, thread) = receive.recv().unwrap();
        Fake { main, field, thread }
    }


    fn task(fake: &Fake) -> Task {
        Task::new(Window { hwnd: fake.main, title: "Mão do IconApp".into(), program: "teste.exe".into(), minimized: false })
    }

    fn id_of(fake: &Fake, role: &str, password: bool) -> usize {
        uia::read(fake.main, true).unwrap().into_iter().find(|e| e.role == role && e.password == password).unwrap().id
    }

    #[test]
    fn fills_a_field_and_presses_without_the_mouse() {
        let _one = TEST_WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
        let fake = fake();
        let mut task = task(&fake);
        let field = id_of(&fake, "campo", false);
        let said = task.run(&Step::Type { id: Some(field), text: "Bohemian Rhapsody".into() }).unwrap();
        assert!(said.contains("Bohemian Rhapsody"));
        let mut buffer = [0u16; 64];
        let len = unsafe { GetWindowTextW(HWND(fake.field as *mut _), &mut buffer) };
        assert_eq!(String::from_utf16_lossy(&buffer[..len as usize]), "Bohemian Rhapsody");
        let check = id_of(&fake, "caixa de marcar", false);
        assert!(task.run(&Step::Click { id: check }).unwrap().contains("Tocar"));
    }

    #[test]
    fn never_types_into_passwords() {
        let _one = TEST_WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
        let fake = fake();
        let mut task = task(&fake);
        let secret = id_of(&fake, "campo", true);
        let error = task.run(&Step::Type { id: Some(secret), text: "x".into() }).unwrap_err();
        assert!(error.contains("senha"));
        assert!(task.run(&Step::Click { id: secret }).is_err());
    }

    #[test]
    fn stops_after_the_limit_and_when_asked() {
        let _one = TEST_WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
        let fake = fake();
        let mut task = task(&fake);
        for _ in 0..MAX_STEPS {
            task.run(&Step::Wait { ms: 0 }).unwrap();
        }
        assert!(task.run(&Step::Wait { ms: 0 }).unwrap_err().contains("passos"));
        let mut again = task_with_stop(&fake);
        assert!(again.run(&Step::Wait { ms: 0 }).unwrap_err().contains("pediu"));
    }

    fn task_with_stop(fake: &Fake) -> Task {
        let task = task(fake);
        task.halt.store(true, Ordering::SeqCst);
        task
    }

    #[test]
    fn a_changed_screen_never_clicks_the_wrong_thing() {
        let _one = TEST_WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
        let fake = fake();
        let mut task = task(&fake);
        let real = uia::read(fake.main, true).unwrap();
        let check = real.iter().find(|e| e.role == "caixa de marcar").unwrap().clone();
        // A IA viu outra coisa com o mesmo número: não clica.
        task.seen = vec![Element { name: "Gêneros e momentos".into(), ..check.clone() }];
        assert!(task.run(&Step::Click { id: check.id }).unwrap_err().contains("olhar de novo"));
        // Viu o mesmo botão com outro número: acha pelo nome.
        task.seen = vec![Element { id: 77, ..check.clone() }];
        assert!(task.run(&Step::Click { id: 77 }).unwrap().contains("Tocar"));
    }

    #[test]
    fn missing_elements_ask_to_look_again() {
        let _one = TEST_WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
        let fake = fake();
        let mut task = task(&fake);
        let error = task.run(&Step::Click { id: 999 }).unwrap_err();
        assert!(error.contains("olhar de novo"), "{error}");
    }

    #[test]
    fn keys_are_read_and_dangerous_ones_refused() {
        assert_eq!(parse_keys("ctrl+l").unwrap(), vec![VK_CONTROL, VIRTUAL_KEY(b'L' as u16)]);
        assert_eq!(parse_keys("Enter").unwrap(), vec![VK_RETURN]);
        assert_eq!(parse_keys("f5").unwrap(), vec![VK_F5]);
        assert!(parse_keys("alt+f4").is_err());
        assert!(parse_keys("alt+tab").is_err());
        assert!(parse_keys("win+r").is_err());
        assert!(parse_keys("ctrl+alt+del").is_err());
        assert!(parse_keys("tecla mágica").is_err());
    }

    #[test]
    fn points_outside_the_window_are_refused_and_scale_fits_the_screen() {
        let rect = RECT { left: 100, top: 100, right: 300, bottom: 200 };
        assert!(inside(&rect, 150, 150));
        assert!(!inside(&rect, 50, 150));
        assert_eq!(absolute(0, 0, (0, 0, 1920, 1080)), (0, 0));
        assert_eq!(absolute(1919, 1079, (0, 0, 1920, 1080)), (65535, 65535));
        assert_eq!(absolute(-1920, 0, (-1920, 0, 3840, 1080)), (0, 0));
    }

    #[test]
    fn steps_come_from_json() {
        let step: Step = serde_json::from_str(r#"{"action":"type","id":3,"text":"oi"}"#).unwrap();
        assert_eq!(step, Step::Type { id: Some(3), text: "oi".into() });
        let step: Step = serde_json::from_str(r#"{"action":"key","keys":"enter"}"#).unwrap();
        assert_eq!(step, Step::Key { keys: "enter".into() });
    }
}
