<div align="center">

<img src="docs/media/icone.png" width="88" alt="Logo do IconApp">

# IconApp

**Área de trabalho sem ícones: seus apps numa pílula no topo da tela.**

<img src="docs/media/demo.gif" alt="A pílula no topo da tela abrindo as colunas de apps" width="720">

[Vídeo de 1 minuto](docs/media/iconapp-demo.mp4) · [Todas as funções](docs/funcionalidades.md) · [English](docs/features.en.md)

</div>

## Por que o IconApp existe

A área de trabalho do Windows vira bagunça: atalhos de programas, jogos e pastas se acumulam até ninguém achar nada.

O IconApp troca esses ícones por uma pílula com um personagem, a **Pílula viva**, e uma bolinha por categoria. Um clique abre a coluna com os 5 apps mais usados dela. Os objetivos são três:

- **Limpar:** a área de trabalho fica vazia, sem apagar nenhum arquivo.
- **Achar rápido:** qualquer app, jogo, pasta ou site a no máximo dois cliques.
- **Ajudar sem atrapalhar:** o personagem sugere apps e, se você quiser, conversa com IA. Nada acontece sem o seu clique.

Seus dados ficam no seu computador.

## Funções

### Pílula e painel

Categorias coloridas (Estudos, Trabalho, Jogos, Criação e Utilitários), arrastar atalhos para cadastrar, busca, pastas, favoritos e cores por RGB sobre fundo preto. Clicar no personagem abre o painel.

![Categorias abrindo a coluna de apps](docs/media/categorias.gif)

### Conversa com IA (opcional)

Entre com a conta que você já usa no **Claude Code** ou no **Codex**, sem chave nenhuma, ou use uma chave de API do Claude, da OpenAI ou do OpenCode Go (guardada no cofre do Windows). A IA conhece seus apps e responde com botões: abrir vários apps, abrir sites e pastas ou reorganizar categorias.

![A IA respondendo com botões](docs/media/conversa.gif)

### Fazer por você

Peça "toca Under Pressure no Spotify" ou "abre os downloads da Steam". A Pílula pede permissão uma vez e depois usa o app por você: lê a tela pela acessibilidade do Windows, clica, escreve e usa atalhos do app (como a busca do Spotify). A pílula mostra cada passo e o botão **Parar**; Esc também para.

- Só age na janela do app combinado e para se outra ficar na frente.
- Nunca mexe em senhas, compras, pagamentos ou mensagens para outras pessoas.
- No máximo 25 passos por tarefa. Antes de cada clique, confere se o botão ainda é o mesmo que a IA viu.
- Funciona melhor em navegadores, apps do Windows e apps feitos como site (Spotify, Steam, Discord). Jogos ainda não.

### E também

- **Área de trabalho limpa:** importa os atalhos e esconde os ícones só quando você pede. Um botão traz de volta.
- **Jogos:** encontra os jogos instalados da Steam e da Epic. Jogo desinstalado sai da pílula e volta se você reinstalar.
- **Sugestões e modos:** balãozinho discreto pelo horário e hábito, e os modos Estudar, Trabalhar e Jogar.
- **Ferramentas MCP:** conecte servidores MCP. Cada uso pede **Permitir** ou **Recusar**.
- **Tocando agora:** a capa do que está tocando (Spotify, YouTube, qualquer player do Windows) aparece ao lado da pílula, com voltar, pausar e pular.
- **Olhar a tela:** foto do monitor com prévia, enviada só se você confirmar.
- **Traduzir a tela:** Ctrl+Shift+T traduz o texto do monitor no mesmo lugar, por cima do original. Offline por padrão (tradutor do Firefox) ou com a IA da Conversa.
- **Bandeja, iniciar com o Windows, backup e uma cópia só aberta.**

### Traduzir a tela

Ctrl+Shift+T e o texto da tela vira português no mesmo lugar. Passe o mouse para ver o original.

![Tradução por cima do texto original](docs/media/traduzir.gif)

### Jogos

![Jogos da Steam e da Epic na pílula](docs/media/jogos.gif)

Detalhes de cada função, atalhos e privacidade: [funcionalidades](docs/funcionalidades.md) ([English](docs/features.en.md)).

## Instalação

Requer Windows 10 ou 11, 64 bits.

1. Gere o instalador (abaixo): `IconApp_x.y.z_x64-setup.exe`.
2. Rode o instalador. Ele instala em `%LOCALAPPDATA%\IconApp`, sem administrador.
3. O app abre na bandeja e inicia com o Windows. Isso pode ser desligado em Ajustes.

### Rodar e gerar o instalador

Requer [Rust](https://rustup.rs) (stable, MSVC), Node.js 22+ e WebView2.

```bash
npm install
npm run tauri dev       # app em modo de desenvolvimento
npm run tauri build     # instalador em src-tauri/target/release/bundle/nsis
cd src-tauri && cargo test
```

## Como o projeto foi feito

Começou com quatro documentos de especificação em [`docs/`](docs/00-visao-geral.md). Cada tela foi desenhada no FigCraft antes do código. O desenvolvimento seguiu fases curtas, e cada uma terminou com o app instalado e os testes passando:

| Fase | O que entrou |
|---|---|
| 1. Pílula | Pílula no topo, categorias, coluna de 5 apps, cadastro arrastando |
| 2. Instalador e bandeja | Instalador NSIS, bandeja, iniciar com o Windows |
| 3. Organização | Busca, categorias, pastas e favoritos |
| 4. Área de trabalho | Importar atalhos, esconder ícones, backup |
| 5. Jogos | Steam e Epic, jogos desinstalados |
| 6. Personagem | Sugestões por hora e histórico, modos |
| 7. IA | Claude, OpenAI e OpenCode Go, chave no cofre do Windows |
| 8. Ações | Botões de ação, cliente MCP com permissão, olhar a tela |
| 9. Traduzir a tela | OCR do Windows, camada por cima do texto, tradução offline ou com IA |
| 10. Conta e fazer por você | Login do Claude Code e do Codex, a Pílula usando apps, atalhos, capa do que está tocando |

Algumas decisões:

- **A IA nunca age sozinha:** toda ação vira um botão, as ferramentas MCP pedem permissão a cada uso e usar um app pede permissão a cada tarefa.
- **Chaves fora do app:** ficam no Gerenciador de Credenciais do Windows, nunca no arquivo de dados nem no backup.
- **Só leitura nas lojas:** o app lê a lista de jogos instalados e nunca dados de conta.
- **Sem administrador:** o Windows bloqueia arrastar do Explorer para programas elevados.

## Stack

Tauri 2 com núcleo em Rust (crate `windows`) e interface em React, TypeScript e Vite. Claude pelo SDK `anthropic`, e OpenAI e OpenCode Go por `reqwest`.

## Licença

Projeto pessoal, todos os direitos reservados.
