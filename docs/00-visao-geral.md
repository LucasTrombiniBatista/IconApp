# IconApp: visão geral (os três projetos juntos)

> Este documento explica o produto completo e como as partes se encaixam. Os detalhes ficam em:
> [01 Launcher](01-launcher.md) · [02 Personagem](02-personagem.md) · [03 Agente de IA](03-agente-ia.md)

## 1. O que é

Um personagem que mora na tela do Windows e guarda seus aplicativos. Ele substitui os ícones da área de trabalho, organiza tudo em categorias, sugere apps conforme o que você está fazendo e, se você quiser, usa IA para conversar e executar ações.

**Objetivo principal:** área de trabalho sem ícones, com qualquer app ou jogo a no máximo dois gestos de distância.

## 2. Os três projetos

| Projeto | Pergunta que responde | Funciona sozinho? | Usa IA? |
|---|---|---|---|
| **1. Launcher** | Onde estão meus apps? | Sim | Não |
| **2. Personagem** | O que seria útil agora? | Precisa do 1 | Não |
| **3. Agente** | Pode fazer isso para mim? | Precisa do 1 e do 2 | Sim, opcional |

Regra de ouro: **desligar um projeto nunca quebra o anterior.** Sem IA, o personagem continua sugerindo. Com o personagem desativado, o launcher continua abrindo apps.

## 3. Um dia de uso com tudo pronto

1. Você liga o PC. A área de trabalho está limpa e a pílula está no topo da tela.
2. Você instala um programa e arrasta o atalho até ela. Ela engole o ícone e sugere a categoria "Trabalho". *(Launcher + Personagem)*
3. Você abre uma videoaula. Ela põe os óculos e mostra um balão: "Abrir o Obsidian?". *(Personagem)*
4. Você pede: "crie uma nota com os tópicos desta aula". Ela mostra o que vai fazer, você confirma e a nota aparece. *(Agente)*
5. À noite, você abre um jogo em tela cheia e ela some sozinha. *(Personagem)*

## 4. Arquitetura

```text
┌────────────────── Interface (React + TypeScript) ─────────────────┐
│  Janela do personagem    Janela do painel     Configurações/Chat  │
└───────────────────────────────┬───────────────────────────────────┘
                     comandos e eventos do Tauri
┌───────────────────────────────┴─────── Núcleo (Rust) ─────────────┐
│  Launcher           Contexto e regras        Agente (opcional)    │
│  atalhos, ícones    janela ativa, mídia      provedores, MCP      │
│  abrir apps         sugestões                permissões           │
└───────────────┬───────────────────┬───────────────────┬───────────┘
             SQLite           APIs do Windows    Credenciais do Windows
```

Decisões importantes:

- **Janelas separadas para personagem e painel.** Uma janela transparente cobrindo a tela inteira atrapalharia os cliques nos outros programas. A do personagem tem só o tamanho dele e do balão.
- **O núcleo é dono dos dados.** A interface só pede ações e recebe eventos.
- **Uma única função para abrir apps.** Painel, sugestões e agente usam a mesma, então o histórico e as permissões valem para todos.
- **O app roda sem privilégio de administrador.** O Windows bloqueia arrastar arquivos do Explorer para programas elevados.

## 5. Tecnologias

| Parte | Escolha | Motivo |
|---|---|---|
| Aplicativo | Tauri 2 | Costuma ser mais leve que Electron para algo aberto o dia todo |
| Interface | React + TypeScript + Vite | Liberdade visual e iteração rápida |
| Integração com Windows | Rust, crate `windows` | Acesso direto às APIs do sistema |
| Dados | SQLite | Local, um único arquivo, fácil de copiar |
| Chaves de API | Gerenciador de Credenciais do Windows | Não deixa a chave em texto puro |

Alternativa considerada: **C# com WPF**, que integra melhor com o Windows. Perde em liberdade visual e animação, que são o coração do projeto.

## 6. Dados compartilhados

| Tabela | Criada no projeto | Conteúdo |
|---|---|---|
| `items` | 1 | Apps, jogos, pastas, arquivos e links |
| `categories` | 1 | Categorias e suas pastas |
| `launches` | 1 | Histórico de aberturas |
| `settings` | 1 | Preferências |
| `rules`, `suggestions` | 2 | Regras e resposta às sugestões |
| `ai_profiles`, `action_log` | 3 | Perfis de IA (sem a chave) e registro de ações |

## 7. Privacidade

- Nada sai do computador enquanto a IA estiver desativada.
- Título de janela pode conter informação pessoal. Ele é lido para decidir a sugestão e **não é gravado**; só o app e a categoria do contexto são.
- Há uma lista de apps ignorados (bancos, gerenciadores de senha).
- Um botão apaga todo o histórico.
- Tela só é enviada à IA quando você pede, com aviso visível.

## 8. Ordem de construção

| Fase | O que faz | Situação |
|---|---|---|
| 1. Base | Pílula, coluna, cadastro, cores, animações, desinstalados, stand-by | Feita, em teste |
| 2. Uso diário | Iniciar com o Windows, ícone na bandeja, instalador, escolher posição e monitor | Feita, em teste |
| 3. Organização | Busca, criar e reordenar categorias, pastas, favoritos | Feita, em teste |
| 4. Área de trabalho limpa | Importar todos os atalhos, ocultar e restaurar ícones, backup | Feita, em teste |
| 5. Jogos | Encontrar jogos da Steam e Epic sozinho, usar o tempo de jogo da Steam | Feita, em teste |
| 6. Personagem | Perceber o contexto, sugerir apps, modos Estudar, Trabalhar e Jogar, sem IA | Feita, em teste |
| 7. IA opcional | Perfil com chave de API e conversa no painel | Feita, em teste |
| 8. Ações | MCP, executar tarefas com permissão, analisar a tela quando pedido | Feita, em teste |
| 9. Traduzir a tela | Atalho que traduz o texto do monitor no mesmo lugar, offline ou com IA | Feita, em teste |

As fases 1 a 5 são o Launcher, a 6 é o Personagem, a 7 e a 8 são o Agente, e a 9 é um extra que usa as duas partes. Uma fase só começa quando a anterior estiver boa no uso diário.

## 9. Riscos principais

| Risco | Como reduzir |
|---|---|
| Escopo crescer demais | Só iniciar um projeto quando o anterior estiver em uso diário |
| Personagem irritar | Limite de sugestões, modo silencioso, "não sugerir mais" |
| Perder atalhos | Copiar antes de ocultar; nunca apagar; botão de restaurar |
| Agente fazer algo indevido | Permissões, confirmação, registro e botão de parar |
| Consumo em segundo plano | Reagir a eventos do Windows em vez de consultar em loop; pausar animações |

## 10. Decisões provisórias

Assumidas para o plano poder avançar. Todas podem mudar.

| Decisão | Assumido | Se mudar, afeta |
|---|---|---|
| Personagem | Pílula viva, em preto e carmim | Documento 02 |
| Formato do painel | Grade | Documento 01 |
| Público | Uso pessoal | Instalador, assinatura e atualização automática |
| Nome | IconApp | Só a marca |
| Atalho global | `Ctrl+Alt+Espaço`; se ocupado, `Ctrl+Shift+Espaço` | Só a configuração padrão |

O atalho mudou em relação à primeira conversa: `Ctrl+Espaço` é usado para autocompletar em editores de código.
