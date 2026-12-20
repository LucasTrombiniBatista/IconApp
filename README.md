<p align="center">
  <img src="docs/media/icone.png" width="96" alt="Logo do IconApp: a Pílula viva">
</p>

<h1 align="center">IconApp</h1>

<p align="center"><strong>Sua área de trabalho sem ícones. Seus apps a um clique.</strong></p>

<p align="center">
  <a href="#instalar">Instalar</a> ·
  <a href="#como-funciona">Como funciona</a> ·
  <a href="docs/00-visao-geral.md">Documentação</a>
</p>

<p align="center">
  <img src="docs/media/4-pilula.png" width="760" alt="A pílula no topo da tela, com o personagem e as categorias">
</p>

O IconApp é um lançador para Windows que **substitui os ícones da área de trabalho**. No topo da tela fica uma pílula com um personagem, a **Pílula viva**, e uma bolinha para cada categoria (Estudos, Trabalho, Jogos, Criação, Utilitários). Ao clicar numa categoria, desce uma coluna com os 5 apps que você mais usa nela.

**Para que serve:** deixar a área de trabalho limpa e ter qualquer app, jogo, pasta ou site a no máximo dois cliques. O personagem sugere apps conforme a hora e o seu hábito e, se você quiser, conversa com você usando IA.

Feito com [Tauri 2](https://tauri.app) (núcleo em Rust) e React + TypeScript. Leve, roda sem administrador e fica na bandeja.

> As telas abaixo são os desenhos do app feitos no FigCraft antes de cada fase. O app segue esses desenhos.

## Funções

- **Pílula no topo**: categorias coloridas, coluna com 5 apps e animação ao abrir e fechar.
- **Cadastrar arrastando**: solte um atalho ou `.exe` na pílula ou na aba Cadastrar. O original continua onde está.
- **Organização**: busca, categorias, pastas e favoritos.
- **Área de trabalho limpa**: importa os atalhos da área de trabalho e esconde os ícones só quando você pedir. Dá para voltar quando quiser.
- **Jogos**: encontra os jogos da Steam e da Epic instalados. Jogo desinstalado sai da pílula sozinho e volta se você reinstalar.
- **Sugestões**: o personagem mostra um balãozinho discreto, como "Abrir o Factorio?", com base no horário e no histórico.
- **Modos**: Estudar, Trabalhar e Jogar mudam o que aparece primeiro.
- **Cores por RGB**: personagem e categorias com a cor que você quiser, sempre sobre fundo preto.
- **Conversa com IA (opcional)**: Claude, OpenAI ou OpenCode Go, com a sua chave.
- **Ações com confirmação**: a IA propõe botões como abrir vários apps, sites e pastas ou organizar os apps. Nada acontece sem o seu clique.
- **Ferramentas MCP**: conecte servidores MCP. Cada uso pede **Permitir** ou **Recusar**.
- **Olhar a tela**: tira uma foto do monitor, mostra a prévia e só envia se você confirmar.
- **Bandeja, iniciar com o Windows e backup** da biblioteca.
- **Uma cópia só**: abrir de novo traz a janela que já está aberta.

## Como funciona

### A pílula e o painel

Clique numa categoria para abrir a coluna. Arraste um app para outra categoria para mudá-lo de lugar. Clique no personagem para abrir o painel com Meus apps, Cadastrar, Categorias, Cores, Ajustes e Conversa.

<p align="center">
  <img src="docs/media/9-telas-do-app.png" width="860" alt="Pílula fechada, coluna aberta, guardar arrastando, aviso de jogo desinstalado e o painel">
</p>

### Em espera e ao abrir

Parada, a pílula fica pequena e discreta. Ela some sozinha quando um jogo ou vídeo está em tela cheia.

<p align="center">
  <img src="docs/media/10-standby-e-abertura.png" width="860" alt="Pílula em espera e a animação de abertura">
</p>

### Organizar

Busca, pastas dentro das categorias e favoritos.

<p align="center">
  <img src="docs/media/12-organizacao.png" width="860" alt="Busca, pastas e favoritos">
</p>

### Área de trabalho limpa

O IconApp lê os atalhos da área de trabalho, você escolhe quais trazer e decide se os ícones somem. Os arquivos não são apagados, e um botão faz os ícones voltarem.

<p align="center">
  <img src="docs/media/14-area-de-trabalho-limpa.png" width="860" alt="Importar a área de trabalho e esconder os ícones">
</p>

### Encontrar jogos

Lê só as listas de jogos instalados da Steam e da Epic. Não mexe nas lojas nem lê dados de conta.

<p align="center">
  <img src="docs/media/17-encontrar-jogos.png" width="860" alt="Lista de jogos encontrados na Steam e na Epic">
</p>

### O personagem sugere

<p align="center">
  <img src="docs/media/18-19-personagem.png" width="860" alt="Balãozinho de sugestão e os modos">
</p>

### Conversa com IA

Opcional. Escolha o serviço e cole a chave, que fica no **Gerenciador de Credenciais do Windows**, nunca no arquivo do app. A IA conhece seus apps e responde com botões.

<p align="center">
  <img src="docs/media/20-21-conversa.png" width="860" alt="Configurar a chave e uma conversa com botões de ação">
</p>

### Ações, MCP e olhar a tela

<p align="center">
  <img src="docs/media/22-24-acoes.png" width="860" alt="Permitir uma ferramenta, prévia da tela e lista de servidores MCP">
</p>

### Cores e ajustes

<p align="center">
  <img src="docs/media/8-marca-e-personalizacao.png" width="860" alt="Cores do personagem e das categorias por RGB">
</p>
<p align="center">
  <img src="docs/media/11-ajustes-e-bandeja.png" width="860" alt="Ajustes e menu da bandeja">
</p>

## Privacidade e segurança

- **Sem IA, nada sai do computador.** Com IA, só vai o que você escreve, a lista dos seus apps e a imagem da tela, se você confirmar.
- **Chaves de API** ficam no cofre do Windows. Não vão para o arquivo do app nem para o backup.
- **A IA nunca age sozinha.** Toda ação vira um botão, e ferramentas MCP pedem permissão a cada uso.
- **Sites e pastas** só viram botão se forem `https://` ou uma pasta que existe. Programas e arquivos soltos não viram.
- Ao remover um servidor MCP, o IconApp fecha ele e tudo o que ele abriu.
- Cadastre só servidores MCP em que você confia, porque eles rodam no seu computador.

## Instalar

Requisitos: Windows 10 ou 11, 64 bits.

1. Gere o instalador (veja abaixo) ou use um que você já tenha: `IconApp_<versão>_x64-setup.exe`.
2. Rode o instalador. Ele instala em `%LOCALAPPDATA%\IconApp`, sem pedir administrador.
3. O IconApp abre na bandeja e inicia com o Windows. Isso pode ser desligado em Ajustes.

Seus dados ficam em `%LOCALAPPDATA%\com.iconapp.desktop\library.json`.

## Desenvolvimento

Precisa de [Rust](https://rustup.rs) (stable, MSVC), Node.js 22+ e o WebView2, que já vem no Windows 11.

```bash
npm install
npm run tauri dev       # abre o app em modo de desenvolvimento
npm run tauri build     # gera o instalador em src-tauri/target/release/bundle/nsis
cd src-tauri && cargo test
```

```
IconApp/
├── design/            # desenhos do FigCraft (iconapp.figcraft) e prévias em PNG
├── docs/              # documentação do projeto (docs/media: imagens do README)
├── src/               # interface em React + TypeScript
│   ├── App.tsx        # a pílula e as colunas
│   ├── Panel.tsx      # o painel com as abas
│   ├── Organize.tsx   # busca, pastas e favoritos
│   ├── Chat.tsx       # conversa, ações, MCP e olhar a tela
│   ├── art.tsx        # o personagem
│   └── model.ts       # tipos e chamadas ao núcleo
└── src-tauri/src/     # núcleo em Rust
    ├── library.rs     # biblioteca de apps e categorias
    ├── shell.rs       # abrir apps, pastas e links
    ├── desktop.rs     # importar e esconder ícones da área de trabalho
    ├── games.rs       # jogos da Steam e da Epic
    ├── installed.rs   # detectar apps desinstalados
    ├── suggest.rs     # sugestões e modos
    ├── ai.rs          # Claude, OpenAI e OpenCode Go
    ├── mcp.rs         # cliente de servidores MCP
    ├── screen.rs      # foto da tela
    ├── dock.rs        # posição da janela no topo
    ├── tray.rs        # bandeja
    └── autostart.rs   # iniciar com o Windows
```

## Documentação

| Documento | Conteúdo |
|---|---|
| [docs/00-visao-geral.md](docs/00-visao-geral.md) | O produto, a arquitetura, as fases e a privacidade |
| [docs/01-launcher.md](docs/01-launcher.md) | A pílula, cadastro, organização, jogos, IA e ações |
| [docs/02-personagem.md](docs/02-personagem.md) | O personagem, as expressões e as sugestões |
| [docs/03-agente-ia.md](docs/03-agente-ia.md) | O agente de IA, os provedores e as permissões |

## Versão

**0.8.0**, com as fases 1 a 8 completas.
