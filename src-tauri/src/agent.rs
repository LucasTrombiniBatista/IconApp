//! O ciclo de "fazer por você": olha a janela, pergunta à IA o próximo passo,
//! a mão faz, e repete até terminar, errar, chegar ao limite ou a pessoa parar.
//! Só começa depois que a pessoa aprova a tarefa (um botão na conversa).

use serde::Serialize;
use serde_json::Value;

use crate::{
    hand::{Step, Task},
    uia::{self, Window},
};

/// O que vai aparecendo na conversa enquanto a tarefa anda.
#[derive(Serialize, Clone, Debug, PartialEq)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Update {
    /// Começou: o texto é o nome do app.
    Start { text: String },
    Step { text: String },
    Done { text: String },
    Failed { text: String },
}

pub fn prompt(goal: &str, window: &Window, screen: &str, done: &[String]) -> String {
    let mut out = format!(
        "Você é a Pílula viva, do IconApp, e está usando a janela \"{}\" no Windows para a pessoa.\n\
Objetivo: {goal}\n\n\
Regras:\n\
- Responda só com UM JSON, o próximo passo. Um passo por vez: depois você vê a tela de novo.\n\
- Passos possíveis:\n\
  {{\"action\":\"click\",\"id\":N}}\n\
  {{\"action\":\"type\",\"id\":N,\"text\":\"...\"}} (id do campo; sem id escreve onde está o cursor)\n\
  {{\"action\":\"key\",\"keys\":\"enter\"}} (teclas como enter, tab, esc, ctrl+l, seta baixo)\n\
  {{\"action\":\"scroll\",\"amount\":3}} (positivo desce, negativo sobe)\n\
  {{\"action\":\"wait\",\"ms\":1000}}\n\
  {{\"action\":\"open\",\"target\":\"...\"}} (um atalho da lista abaixo, se houver)\n\
  {{\"action\":\"done\",\"text\":\"o que aconteceu, em uma frase\"}}\n\
- Use os números [N] da lista da tela de agora: eles mudam a cada olhada, então confira o nome antes de repetir um número.\n\
- Nunca mexa em senhas, pagamentos, compras, contas ou em mensagens para outras pessoas. \
Se a tarefa precisar disso, ou se aparecer um login, termine com done e explique.\n\
- Antes de cada passo, confira na tela se o objetivo já foi cumprido: se sim, termine com done. \
Não repita um passo que já funcionou (um botão de tocar vira \"Pausar\" quando já está tocando).\n\
- Prefira clicar no resultado que corresponde exatamente ao pedido, não em playlists ou sugestões parecidas.\n\
- Se não tem como, termine com done e explique.\n\n",
        window.title
    );
    let shortcuts = crate::shortcuts::describe(&window.program);
    if !shortcuts.is_empty() {
        out.push_str("Atalhos deste app (mais rápidos e certeiros que clicar: use quando servirem, e depois confira a tela):\n");
        out.push_str(&shortcuts);
        out.push('\n');
    }
    if !done.is_empty() {
        out.push_str("Passos até agora:\n");
        for (at, line) in done.iter().enumerate() {
            out.push_str(&format!("{}. {line}\n", at + 1));
        }
        out.push('\n');
    }
    out.push_str("Tela agora:\n");
    out.push_str(screen);
    out
}

/// O primeiro JSON da resposta vira um passo.
pub fn read_step(answer: &str) -> Result<Step, String> {
    let start = answer.find('{').ok_or("A IA não mandou um passo")?;
    let mut stream = serde_json::Deserializer::from_str(&answer[start..]).into_iter::<Value>();
    let value = stream.next().ok_or("A IA não mandou um passo")?.map_err(|_| "A IA mandou um passo que não entendi")?;
    serde_json::from_value(value).map_err(|_| "A IA mandou um passo que não entendi".into())
}

/// Roda a tarefa até o fim. `decide` pergunta à IA; `tell` mostra o andamento.
pub fn run(
    window: Window,
    goal: &str,
    mut decide: impl FnMut(&str) -> Result<String, String>,
    mut tell: impl FnMut(Update),
) -> Update {
    let mut task = Task::new(window.clone());
    // Janela minimizada não mostra nada: traz de volta antes de olhar.
    if window.minimized {
        if let Err(text) = task.show() {
            tell(Update::Failed { text: text.clone() });
            return Update::Failed { text };
        }
        // Apps feitos como site demoram para montar a tela de novo.
        for _ in 0..30 {
            std::thread::sleep(std::time::Duration::from_millis(100));
            if uia::read(window.hwnd, cfg!(test)).is_ok_and(|e| !e.is_empty()) {
                break;
            }
        }
    }
    let mut done: Vec<String> = Vec::new();
    let mut confused = 0;
    let end = loop {
        if task.stopped() {
            break Update::Failed { text: "Parei porque você pediu".into() };
        }
        let screen = match uia::read(window.hwnd, cfg!(test)) {
            Ok(elements) => {
                let text = uia::describe(&window, &elements);
                task.seen = elements;
                text
            }
            Err(error) => break Update::Failed { text: error },
        };
        let step = match decide(&prompt(goal, &window, &screen, &done)).and_then(|a| read_step(&a)) {
            Ok(step) => step,
            Err(error) if confused == 0 && error.contains("passo") => {
                confused += 1;
                done.push("(sua última resposta não era um passo válido: mande só o JSON)".into());
                continue;
            }
            Err(error) => break Update::Failed { text: error },
        };
        if task.stopped() {
            break Update::Failed { text: "Parei porque você pediu".into() };
        }
        match task.run(&step) {
            Ok(text) if matches!(step, Step::Done { .. }) => break Update::Done { text },
            Ok(text) => {
                tell(Update::Step { text: text.clone() });
                done.push(text);
                // Dá tempo da tela mudar antes de olhar de novo.
                std::thread::sleep(std::time::Duration::from_millis(if cfg!(test) { 0 } else { 400 }));
            }
            // A tela mudou: a IA olha de novo e escolhe outro passo.
            Err(error) if error.contains("olhar de novo") => done.push(error),
            Err(error) => break Update::Failed { text: error },
        }
    };
    tell(end.clone());
    end
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;
    use windows::{
        Win32::{
            Foundation::{HWND, LPARAM},
            System::{LibraryLoader::GetModuleHandleW, Threading::GetCurrentThreadId},
            UI::WindowsAndMessaging::*,
        },
        core::w,
    };

    /// Janela longe da tela, com um campo de busca e um botão.
    fn fake() -> (isize, isize, u32) {
        let (send, receive) = mpsc::channel();
        std::thread::spawn(move || unsafe {
            let instance = GetModuleHandleW(None).unwrap();
            let main = CreateWindowExW(
                windows::Win32::UI::WindowsAndMessaging::WS_EX_NOACTIVATE, w!("STATIC"), w!("Músicas de teste"), WS_OVERLAPPEDWINDOW,
                -8000, -8000, 400, 300, None, None, Some(instance.into()), None,
            )
            .unwrap();
            let _ = windows::Win32::UI::WindowsAndMessaging::ShowWindow(main, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNOACTIVATE);
            let field = CreateWindowExW(
                WINDOW_EX_STYLE(0), w!("EDIT"), w!(""), WS_CHILD | WS_VISIBLE, 10, 10, 200, 30, Some(main), None,
                Some(instance.into()), None,
            )
            .unwrap();
            CreateWindowExW(
                WINDOW_EX_STYLE(0), w!("BUTTON"), w!("Tocar"), WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
                10, 50, 200, 30, Some(main), None, Some(instance.into()), None,
            )
            .unwrap();
            send.send((main.0 as isize, field.0 as isize, GetCurrentThreadId())).unwrap();
            let mut message = MSG::default();
            while GetMessageW(&mut message, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&message);
                DispatchMessageW(&message);
            }
        });
        receive.recv().unwrap()
    }

    fn window(hwnd: isize) -> Window {
        Window { hwnd, title: "Músicas de teste".into(), program: "teste.exe".into(), minimized: false }
    }

    fn text_of(hwnd: isize) -> String {
        let mut buffer = [0u16; 64];
        let len = unsafe { GetWindowTextW(HWND(hwnd as *mut _), &mut buffer) };
        String::from_utf16_lossy(&buffer[..len as usize])
    }

    fn id_in(screen: &str, label: &str) -> usize {
        let line = screen.lines().find(|l| l.contains(label)).unwrap();
        line[1..line.find(']').unwrap()].parse().unwrap()
    }

    #[test]
    fn a_fake_ai_searches_and_plays() {
        let _one = crate::hand::TEST_WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
        let (main, field, thread) = fake();
        let mut turn = 0;
        let mut updates = Vec::new();
        let end = run(
            window(main),
            "tocar Bohemian Rhapsody",
            |prompt| {
                turn += 1;
                let screen = &prompt[prompt.find("Tela agora:").unwrap()..];
                Ok(match turn {
                    1 => format!(r#"Vou buscar. {{"action":"type","id":{},"text":"Bohemian Rhapsody"}}"#, id_in(screen, "campo")),
                    2 => {
                        assert!(prompt.contains("Passos até agora"));
                        format!(r#"{{"action":"click","id":{}}}"#, id_in(screen, "Tocar"))
                    }
                    _ => r#"{"action":"done","text":"Está tocando"}"#.into(),
                })
            },
            |update| updates.push(update),
        );
        assert_eq!(end, Update::Done { text: "Está tocando".into() });
        assert_eq!(text_of(field), "Bohemian Rhapsody");
        assert_eq!(updates.len(), 3, "dois passos e o fim");
        let _ = unsafe { PostThreadMessageW(thread, WM_QUIT, Default::default(), LPARAM(0)) };
    }

    #[test]
    fn nonsense_gets_one_more_chance_then_stops() {
        let _one = crate::hand::TEST_WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
        let (main, _, thread) = fake();
        let mut asked = 0;
        let end = run(window(main), "qualquer", |_| {
            asked += 1;
            Ok("não sei".into())
        }, |_| {});
        assert!(matches!(end, Update::Failed { .. }));
        assert_eq!(asked, 2);
        let _ = unsafe { PostThreadMessageW(thread, WM_QUIT, Default::default(), LPARAM(0)) };
    }

    #[test]
    fn steps_are_read_from_chatty_answers() {
        assert_eq!(read_step(r#"Ok! {"action":"key","keys":"enter"} pronto"#).unwrap(), Step::Key { keys: "enter".into() });
        assert!(read_step(r#"{"action":"voar"}"#).is_err());
    }

    /// A IA de verdade (Claude Code) usa a janela falsa: cargo test --lib real_agent -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_agent_uses_the_fake_window() {
        let _one = crate::hand::TEST_WINDOWS.lock().unwrap_or_else(|e| e.into_inner());
        let (main, field, thread) = fake();
        let path = crate::cli::find(crate::ai::Provider::ClaudeCode).unwrap();
        let path = path.to_string_lossy().to_string();
        let start = std::time::Instant::now();
        let end = run(
            window(main),
            "buscar Bohemian Rhapsody no campo e marcar Tocar",
            |prompt| {
                let answer = tauri::async_runtime::block_on(crate::ai::complete(
                    crate::ai::Provider::ClaudeCode, "haiku", &path,
                    "Você controla um app no Windows para a pessoa. Responda só com o JSON do próximo passo.", prompt,
                ));
                println!("IA: {answer:?}");
                answer
            },
            |update| println!("{update:?}"),
        );
        println!("{:?} em {:?}", end, start.elapsed());
        assert!(matches!(end, Update::Done { .. }));
        assert_eq!(text_of(field), "Bohemian Rhapsody");
        let _ = unsafe { PostThreadMessageW(thread, WM_QUIT, Default::default(), LPARAM(0)) };
    }

    /// Um app de verdade, na tela da pessoa (só com ela olhando):
    /// ICONAPP_ALVO=spotify.exe ICONAPP_OBJETIVO="..." cargo test --lib real_app -- --ignored --nocapture
    #[test]
    #[ignore]
    fn real_app_with_the_person_watching() {
        let target = std::env::var("ICONAPP_ALVO").unwrap();
        let goal = std::env::var("ICONAPP_OBJETIVO").unwrap();
        let model = std::env::var("ICONAPP_MODELO").unwrap_or("haiku".into());
        let window = uia::find(&target).expect("janela aberta");
        let path = crate::cli::find(crate::ai::Provider::ClaudeCode).unwrap().to_string_lossy().to_string();
        let start = std::time::Instant::now();
        let end = run(
            window,
            &goal,
            |prompt| {
                if prompt.contains("Passos até agora") == false {
                    println!("TELA:\n{}", &prompt[prompt.find("Tela agora:").unwrap()..].lines().take(60).collect::<Vec<_>>().join("\n"));
                }
                let answer = tauri::async_runtime::block_on(crate::ai::complete(
                    crate::ai::Provider::ClaudeCode, &model, &path,
                    "Você controla um app no Windows para a pessoa. Responda só com o JSON do próximo passo.", prompt,
                ));
                println!("IA: {answer:?}");
                answer
            },
            |update| println!("{update:?}"),
        );
        println!("FIM {:?} em {:?}", end, start.elapsed());
    }
}
