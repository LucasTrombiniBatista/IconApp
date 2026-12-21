//! Leitura da tela pela acessibilidade do Windows (UI Automation): a lista de
//! botões, campos e textos de uma janela, com a posição de cada um. É o que a IA
//! vai "ver" para clicar por você. Só lê: nada aqui clica nem digita.

#![allow(non_upper_case_globals, dead_code)]

use serde::Serialize;
use windows::{
    Win32::{
        Foundation::{CloseHandle, HWND, LPARAM, RECT},
        System::{
            Com::{CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx},
            Threading::{OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW},
        },
        UI::{
            Accessibility::*,
            WindowsAndMessaging::{
                EnumWindows, GetWindow, GetWindowTextLengthW, GetWindowTextW, GetWindowThreadProcessId, GW_OWNER,
                IsIconic, IsWindowVisible,
            },
        },
    },
    core::{BOOL, BSTR, PWSTR},
};

/// Até quantos elementos vão para a IA: mais que isso só confunde e pesa.
const LIMIT: usize = 300;

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Window {
    pub hwnd: isize,
    pub title: String,
    /// Nome do programa, como Spotify.exe.
    pub program: String,
    /// Minimizada: precisa voltar antes de ler ou clicar.
    pub minimized: bool,
}

#[derive(Serialize, Clone, Debug, PartialEq)]
pub struct Element {
    /// Número para a IA dizer em qual elemento quer agir.
    pub id: usize,
    pub role: &'static str,
    pub name: String,
    /// O texto de um campo. Nunca o de um campo de senha.
    pub value: Option<String>,
    pub password: bool,
    pub enabled: bool,
    /// Centro do elemento, em pixels da tela.
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
}

fn role(kind: UIA_CONTROLTYPE_ID) -> Option<&'static str> {
    Some(match kind {
        UIA_ButtonControlTypeId | UIA_SplitButtonControlTypeId => "botão",
        UIA_EditControlTypeId => "campo",
        UIA_ComboBoxControlTypeId => "lista de escolha",
        UIA_CheckBoxControlTypeId => "caixa de marcar",
        UIA_RadioButtonControlTypeId => "opção",
        UIA_HyperlinkControlTypeId => "link",
        UIA_ListItemControlTypeId | UIA_DataItemControlTypeId | UIA_TreeItemControlTypeId => "item",
        UIA_MenuItemControlTypeId => "item de menu",
        UIA_TabItemControlTypeId => "aba",
        UIA_TextControlTypeId => "texto",
        UIA_SliderControlTypeId => "controle deslizante",
        UIA_ImageControlTypeId => "imagem",
        UIA_DocumentControlTypeId => "documento",
        UIA_HeaderItemControlTypeId => "cabeçalho",
        UIA_ListControlTypeId | UIA_DataGridControlTypeId | UIA_TreeControlTypeId => "lista",
        UIA_MenuBarControlTypeId | UIA_MenuControlTypeId => "menu",
        UIA_ToolBarControlTypeId => "barra",
        UIA_ProgressBarControlTypeId => "progresso",
        UIA_ScrollBarControlTypeId => "rolagem",
        // Painéis, grupos e janelas são só caixas: ficam de fora.
        _ => return None,
    })
}

/// Só o que dá para usar: tem nome, ou é um campo ou botão.
fn useful(role: &str, name: &str) -> bool {
    !name.trim().is_empty() || matches!(role, "campo" | "botão" | "lista de escolha" | "caixa de marcar")
}

fn short(text: &str, max: usize) -> String {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.chars().count() > max { format!("{}…", text.chars().take(max).collect::<String>()) } else { text }
}

fn text_of(hwnd: HWND) -> String {
    let len = unsafe { GetWindowTextLengthW(hwnd) };
    if len <= 0 {
        return String::new();
    }
    let mut buffer = vec![0u16; len as usize + 1];
    let read = unsafe { GetWindowTextW(hwnd, &mut buffer) };
    String::from_utf16_lossy(&buffer[..read.max(0) as usize])
}

fn program_of(hwnd: HWND) -> String {
    let mut pid = 0u32;
    unsafe { GetWindowThreadProcessId(hwnd, Some(&mut pid)) };
    let Ok(process) = (unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) }) else {
        return String::new();
    };
    let mut buffer = vec![0u16; 1024];
    let mut size = buffer.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut size) };
    let _ = unsafe { CloseHandle(process) };
    if ok.is_err() {
        return String::new();
    }
    let path = String::from_utf16_lossy(&buffer[..size as usize]);
    path.rsplit('\\').next().unwrap_or_default().to_string()
}

/// As janelas abertas que a pessoa vê, com título.
pub fn windows() -> Vec<Window> {
    unsafe extern "system" fn each(hwnd: HWND, list: LPARAM) -> BOOL {
        let list = unsafe { &mut *(list.0 as *mut Vec<HWND>) };
        let shown = unsafe { IsWindowVisible(hwnd).as_bool() };
        let owned = unsafe { GetWindow(hwnd, GW_OWNER) }.is_ok_and(|owner| !owner.is_invalid());
        if shown && !owned {
            list.push(hwnd);
        }
        true.into()
    }
    let mut found: Vec<HWND> = Vec::new();
    let _ = unsafe { EnumWindows(Some(each), LPARAM(&mut found as *mut _ as isize)) };
    found
        .into_iter()
        .map(|hwnd| Window {
            hwnd: hwnd.0 as isize,
            title: text_of(hwnd),
            program: program_of(hwnd),
            minimized: unsafe { IsIconic(hwnd).as_bool() },
        })
        .filter(|w| !w.title.trim().is_empty())
        .collect()
}

/// A janela de um programa, pelo nome do executável ou por parte do título.
pub fn find(target: &str) -> Option<Window> {
    let target = target.to_lowercase();
    let list = windows();
    let program = list.iter().find(|w| {
        let name = w.program.to_lowercase();
        name == target || name.trim_end_matches(".exe") == target.trim_end_matches(".exe")
    });
    program.or_else(|| list.iter().find(|w| w.title.to_lowercase().contains(&target))).cloned()
}

/// Lê os elementos de uma janela. `hidden` inclui os que estão fora da tela (só para testes).
pub fn read(hwnd: isize, hidden: bool) -> Result<Vec<Element>, String> {
    Ok(scan(hwnd, hidden)?.into_iter().map(|(element, _)| element).collect())
}

/// Como `read`, mas junto com o elemento do Windows, para poder agir nele.
pub(crate) fn scan(hwnd: isize, hidden: bool) -> Result<Vec<(Element, IUIAutomationElement)>, String> {
    let fail = |e: windows::core::Error| format!("Não consegui ler a janela: {}", e.message());
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let automation: IUIAutomation = CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).map_err(fail)?;
        let root = automation.ElementFromHandle(HWND(hwnd as *mut _)).map_err(fail)?;
        let cache = automation.CreateCacheRequest().map_err(fail)?;
        for property in [
            UIA_NamePropertyId,
            UIA_ControlTypePropertyId,
            UIA_BoundingRectanglePropertyId,
            UIA_IsEnabledPropertyId,
            UIA_IsOffscreenPropertyId,
            UIA_IsPasswordPropertyId,
            UIA_ValueValuePropertyId,
            UIA_ToggleToggleStatePropertyId,
        ] {
            cache.AddProperty(property).map_err(fail)?;
        }
        // Só a árvore que aparece para quem usa (sem os nós internos).
        let condition = automation.ControlViewCondition().map_err(fail)?;
        let found = root.FindAllBuildCache(TreeScope_Descendants, &condition, &cache).map_err(fail)?;
        let mut out = Vec::new();
        for at in 0..found.Length().map_err(fail)? {
            let Ok(element) = found.GetElement(at) else { continue };
            let Some(role) = element.CachedControlType().ok().and_then(role) else { continue };
            let name = element.CachedName().map(|n| n.to_string()).unwrap_or_default();
            if !useful(role, &name) {
                continue;
            }
            if !hidden && element.CachedIsOffscreen().is_ok_and(|o| o.as_bool()) {
                continue;
            }
            let rect: RECT = element.CachedBoundingRectangle().unwrap_or_default();
            let (width, height) = (rect.right - rect.left, rect.bottom - rect.top);
            if width <= 0 || height <= 0 || !hidden && !on_screen(&rect) {
                continue;
            }
            let password = element.CachedIsPassword().is_ok_and(|p| p.as_bool());
            let toggle = element
                .GetCachedPropertyValue(UIA_ToggleToggleStatePropertyId)
                .ok()
                .and_then(|v| (v.Anonymous.Anonymous.vt == windows::Win32::System::Variant::VT_I4).then(|| v.Anonymous.Anonymous.Anonymous.lVal));
            let value = if let Some(state) = toggle.filter(|_| role == "caixa de marcar" || role == "botão") {
                Some(if state == 1 { "marcado" } else { "desmarcado" }.to_string())
            } else if password || role != "campo" && role != "lista de escolha" {
                None
            } else {
                element
                    .GetCachedPropertyValue(UIA_ValueValuePropertyId)
                    .ok()
                    .and_then(|v| text_in(&v))
                    .map(|v| short(&v, 200))
            };
            out.push((Element {
                id: out.len() + 1,
                role,
                name: short(&name, 120),
                value,
                password,
                enabled: element.CachedIsEnabled().is_ok_and(|e| e.as_bool()),
                x: rect.left + width / 2,
                y: rect.top + height / 2,
                width,
                height,
            }, element));
            if out.len() >= LIMIT {
                break;
            }
        }
        Ok(out)
    }
}

/// Está em algum monitor? Alguns apps não marcam o que saiu da tela.
fn on_screen(rect: &RECT) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{
        GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
    };
    let (left, top, width, height) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    rect.right > left && rect.bottom > top && rect.left < left + width && rect.top < top + height
}

/// O texto de um VARIANT, quando ele guarda texto.
fn text_in(value: &windows::Win32::System::Variant::VARIANT) -> Option<String> {
    unsafe {
        let inner = &value.Anonymous.Anonymous;
        (inner.vt == windows::Win32::System::Variant::VT_BSTR).then(|| BSTR::to_string(&inner.Anonymous.bstrVal))
    }
}

/// O texto que a IA recebe, uma linha por elemento.
pub fn describe(window: &Window, elements: &[Element]) -> String {
    let mut out = format!("Janela \"{}\" ({})\n", short(&window.title, 120), window.program);
    for e in elements {
        out.push_str(&format!("[{}] {}", e.id, e.role));
        if !e.name.is_empty() {
            out.push_str(&format!(" \"{}\"", e.name));
        }
        if e.password {
            out.push_str(" (senha: não mexa)");
        } else if let Some(value) = e.value.as_ref().filter(|v| !v.is_empty()) {
            out.push_str(&format!(" = \"{value}\""));
        }
        if !e.enabled {
            out.push_str(" (desativado)");
        }
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use windows::{
        Win32::{
            System::LibraryLoader::GetModuleHandleW,
            UI::WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, DispatchMessageW, ES_PASSWORD, GetMessageW, MSG, PostQuitMessage,
                PostThreadMessageW, TranslateMessage, WINDOW_EX_STYLE, WINDOW_STYLE, WM_QUIT, WS_CHILD, WS_OVERLAPPEDWINDOW,
                WS_VISIBLE,
            },
        },
        Win32::System::Threading::GetCurrentThreadId,
        core::w,
    };

    /// Uma janela de verdade, longe da tela, com um botão, um campo e um campo de senha.
    fn fake_window() -> (isize, u32) {
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || unsafe {
            let instance = GetModuleHandleW(None).unwrap();
            let main = CreateWindowExW(
                windows::Win32::UI::WindowsAndMessaging::WS_EX_NOACTIVATE, w!("STATIC"), w!("Teste do IconApp"), WS_OVERLAPPEDWINDOW,
                -6000, -6000, 400, 300, None, None, Some(instance.into()), None,
            )
            .unwrap();
            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(main, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE);
            let child = |class, text, style: u32, y| {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0), class, text, WS_CHILD | WS_VISIBLE | WINDOW_STYLE(style),
                    10, y, 200, 30, Some(main), None, Some(instance.into()), None,
                )
                .unwrap();
            };
            child(w!("BUTTON"), w!("Pesquisar"), 0, 10);
            child(w!("EDIT"), w!("Bohemian Rhapsody"), 0, 50);
            child(w!("EDIT"), w!("segredo123"), ES_PASSWORD as u32, 90);
            send.send((main.0 as isize, GetCurrentThreadId())).unwrap();
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
            let _ = DestroyWindow(main);
            PostQuitMessage(0);
        });
        receive.recv().unwrap()
    }

    #[test]
    fn reads_buttons_and_fields_but_never_passwords() {
        let _one = crate::hand::TEST_WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
        let (hwnd, thread) = fake_window();
        let elements = read(hwnd, true).unwrap();
        let button = elements.iter().find(|e| e.role == "botão").expect("botão");
        assert_eq!(button.name, "Pesquisar");
        assert!(button.x < -5000, "a posição vem em pixels da tela");
        let fields: Vec<_> = elements.iter().filter(|e| e.role == "campo").collect();
        assert_eq!(fields.len(), 2);
        assert!(fields.iter().any(|f| f.value.as_deref() == Some("Bohemian Rhapsody")));
        let secret = fields.iter().find(|f| f.password).expect("campo de senha");
        assert_eq!(secret.value, None);
        let window = Window { hwnd, title: "Teste do IconApp".into(), program: "teste.exe".into(), minimized: false };
        let text = describe(&window, &elements);
        assert!(text.contains("botão \"Pesquisar\""));
        assert!(text.contains("(senha: não mexa)"));
        assert!(!text.contains("segredo123"));
        // Fora da tela não aparece no modo normal.
        assert!(read(hwnd, false).unwrap().is_empty());
        unsafe { PostThreadMessageW(thread, WM_QUIT, Default::default(), LPARAM(0)).unwrap() };
    }

    #[test]
    fn lists_windows_with_their_program() {
        let list = windows();
        assert!(list.iter().all(|w| !w.title.trim().is_empty()));
    }
}

/// Lê uma janela de verdade, sem mexer em nada: cargo test --lib real_uia -- --ignored --nocapture
#[cfg(test)]
mod real {
    #[test]
    #[ignore]
    fn real_uia_reads_an_open_app() {
        let target = std::env::var("ICONAPP_UIA_ALVO").unwrap_or("explorer.exe".into());
        let window = super::find(&target).expect("janela aberta");
        println!("minimizada: {}", window.minimized);
        let start = std::time::Instant::now();
        let elements = super::read(window.hwnd, false).unwrap();
        println!("{} elementos em {:?}", elements.len(), start.elapsed());
        println!("{}", super::describe(&window, &elements).lines().take(25).collect::<Vec<_>>().join("\n"));
    }
}
