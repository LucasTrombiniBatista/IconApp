# Projeto 1: Launcher

> A base de tudo: guardar, organizar e abrir aplicativos. [Voltar à visão geral](00-visao-geral.md)

## 1. Objetivo

Permitir que você esvazie a área de trabalho sem perder acesso a nada. Nesta etapa, o personagem é a Pílula viva, com poucas expressões, e a personalidade vem no [Projeto 2](02-personagem.md).

## 2. Escopo

**Entra:** pílula no topo, arrastar e soltar, categorias, pastas, busca, favoritos, importação da área de trabalho, jogos, bandeja, início com o Windows e backup.

**Não entra:** sugestões, animações elaboradas, IA, sincronização entre computadores e substituição da barra de tarefas.

## 3. Telas

### Pílula
- Fica no topo da tela, no centro por padrão. Em Ajustes dá para escolher esquerda, centro ou direita, e o monitor. O fundo é sempre preto. Some durante jogos e vídeos em tela cheia.
- Stand-by: após 3 segundos sem uso, sai da tela. Volta com o mouse no topo, pelo atalho global ou abrindo o app de novo. Pode ser desligado em Ajustes.
- Mostra o personagem, até 5 categorias escolhidas por você (cada uma na sua cor) e o botão de cadastrar. Com menos categorias, a pílula encolhe.
- Clicar em uma categoria desce uma coluna com 5 apps: favoritos primeiro, depois os mais usados ou os últimos abertos.
- Só contam as aberturas feitas pelo IconApp.
- Clicar no app abre. Clicar fora ou apertar `Esc` fecha a coluna.
- Soltar um atalho sobre uma categoria guarda direto nela. Em outro ponto, abre a revisão.
- Clique no personagem abre o painel. Clique direito mostra Ocultar ícones, Ajustes e Sair.

### Painel
- **Meus apps:** busca, favoritos, pastas, abrir, renomear, mudar de lugar e remover.
- **Categorias:** criar, renomear, reordenar, trocar ícone e cor, apagar e escolher quais vão na pílula.
- **Cadastrar:** soltar atalhos ou procurar no computador, e revisar nome e categoria.
- **Cores:** do personagem e das categorias, por cores prontas, RGB ou código.
- **Ajustes:** posição, monitor, esconder sem uso, iniciar com o Windows, animações, ordem da coluna, ícones da área de trabalho e cópia de segurança.
- Fecha com `Esc` ou no X. Não fecha ao clicar fora, para permitir arrastar do Explorador.

### Bandeja e instalador
- Clique no ícone mostra a pílula. Botão direito: Mostrar, Cadastrar app, Ajustes, Iniciar com o Windows e Sair.
- Instala só para o usuário atual, sem administrador: `npm run tauri build` gera o instalador.
- Desinstalar também remove o início com o Windows.

### Adicionar
Lista pesquisável de apps instalados. Necessária porque apps da Microsoft Store nem sempre têm um atalho que dê para arrastar.

## 4. Funcionalidades

### 4.1 Arrastar e soltar

| Tipo | O que o app faz |
|---|---|
| `.lnk` | Copia o atalho para a pasta do IconApp e abre essa cópia |
| `.url` | Copia e abre no programa associado (comum em jogos da Steam) |
| `.exe` | Guarda o caminho |
| Pasta ou arquivo | Guarda a referência, sem mover nem copiar o conteúdo |

Copiar o `.lnk` inteiro preserva argumentos, pasta inicial e ícone, e evita que o item quebre se o original for apagado. Itens repetidos são avisados em vez de duplicados.

### 4.2 Categorias e pastas
- Categorias iniciais: Estudos, Trabalho, Jogos, Criação e Utilitários. Todas editáveis.
- Limite de 12 categorias, mais Favoritos. Apagar uma com apps pede confirmação e move os apps para outra categoria.
- Um nível de pastas por categoria, para não virar labirinto. A pasta existe enquanto tiver apps dentro.
- Um app fica em uma categoria e pode também ser favorito. Favoritos também pode ir na pílula.
- A busca ignora acentos e procura em todas as categorias. `Enter` abre o primeiro resultado e fecha o painel.
- A categoria sugerida vem de regras simples: link da Steam vai para Jogos; nomes conhecidos usam uma tabela local.

### 4.3 Limpar a área de trabalho
1. **Cadastrar > Trazer da área de trabalho** lista os atalhos ainda não cadastrados, do usuário e da área pública.
2. Você desmarca o que não quer e confere as categorias. Programas conhecidos, como Blender e OBS, têm prioridade sobre a regra das lojas de jogos.
3. O app copia os atalhos. Os de programas desinstalados ficam de fora, com aviso.
4. Só então oferece **esconder** os ícones. Nada é apagado.
5. Para trazer de volta: aba Ajustes, botão direito na pílula ou menu da bandeja. Desinstalar o IconApp também devolve os ícones, se foi ele que escondeu.

A ocultação vale para tudo, inclusive documentos soltos e a Lixeira. A tela avisa o que mais vai sumir. O painel tem um botão que abre a pasta Área de Trabalho, e o botão direito na pílula abre a Lixeira.

### 4.4 Jogos
- **Encontrar jogos**, em Cadastrar: lista os jogos instalados que ainda não estão no app, para marcar e conferir a categoria, como na importação da área de trabalho.
- Steam: lê os `appmanifest` de todas as bibliotecas, só jogos totalmente instalados, sem componentes como Steamworks. Abre por `steam://rungameid/<id>`, com o ícone do jogo.
- Epic: lê os manifestos locais, sem conteúdo extra nem instalações pela metade.
- Programas vendidos na Steam (Blender, OBS) vão para Criação.
- O mesmo jogo não entra duas vezes, mesmo vindo de atalhos diferentes.
- **Horas da Steam**, em Ajustes, desligado por padrão: com permissão, lê o perfil usado por último neste PC e põe os mais jogados primeiro. Uma hora de jogo vale uma abertura. A lista mostra as horas. Não lê o arquivo de contas da Steam, que antivírus tratam como sinal de roubo de conta.
- Outras lojas: arrastando o atalho.
- Capas ficam para depois; primeiro, o ícone normal.

### 4.4.1 Personagem
- Observa só o dia, a hora e o que foi aberto pelo IconApp. Não olha outros programas nem janelas.
- Cada app guarda as últimas 40 aberturas. Uma abertura conta para o horário se foi até 1h30 do horário de agora; fins de semana e dias úteis pesam diferente, e o peso cai pela metade a cada 30 dias.
- **Sugestão:** um balão curto abaixo da pílula, com "Abrir" (ou "Mudar", para modo) e "Agora não". O personagem fica com cara de ideia. Some sozinho em 15 segundos e só volta depois de 1 hora; "Agora não" dispensa por 4 horas. Não aparece em tela cheia, com a coluna ou o painel abertos, nem em stand-by.
- **Modos** Estudar, Trabalhar e Jogar, trocados pelo botão direito no personagem. No modo, a categoria dele vem primeiro na pílula, as outras ficam apagadas e só ela recebe sugestões. O personagem sugere trocar de modo quando o horário combina.
- Em Ajustes: "Sugestões do personagem", ligado por padrão.

### 4.4.2 Conversa (IA opcional)
- Aba **Conversa** no painel. Serviços: Claude (Anthropic, pelo SDK oficial, modelo padrão `claude-opus-5-5`, esforço baixo e troca automática de modelo se ele recusar), OpenAI e OpenCode Go (formato Chat Completions da OpenAI, em `https://opencode.ai/inference/go/v1`, ainda não confirmado com chave real).
- A chave é testada (listando os modelos) antes de ser guardada no **Gerenciador de Credenciais do Windows**, como `IconApp/<serviço>`. Não vai para o library.json nem para as cópias de segurança. "Apagar a chave" tira do cofre.
- A IA recebe só nomes e categorias dos apps, o modo e a hora. Nunca caminhos de arquivo.
- A IA pode propor `open_app` e `set_mode`; isso vira botão, e nada acontece sem o clique. Ids inventados ou modos que não existem são ignorados.
- A conversa fica na memória enquanto o app está aberto e manda no máximo as últimas 20 mensagens.

### 4.4.3 Ações (fase 8)
- **Tarefas, sempre com um botão:** abrir vários apps juntos (`open_apps`), abrir um site `https://` ou uma pasta que existe (`open_link`; arquivos e programas não), e organizar apps (`organize`: categoria, pasta, favorito e nome). O resumo das mudanças é montado pelo app, não pela IA, e só muda algo depois de "Aplicar".
- **Ferramentas MCP:** o IconApp é cliente de servidores MCP locais (stdio) que a pessoa cadastra em Conversa › Trocar › Ferramentas (nome e comando, como `npx -y pacote`). O comando roda pelo `cmd`, sem janela, num grupo do Windows que fecha o servidor e os filhos quando ele é removido ou o app fecha. A IA vê as ferramentas como `mcp__servidor__ferramenta`; cada chamada mostra um cartão com os dados e só roda depois de "Permitir". "Recusar" avisa a IA. O resultado volta para a IA (até 8000 caracteres). Um servidor que não abre fica de fora sem travar a conversa.
- **Olhar a tela:** botão na conversa. A janela do IconApp se esconde, o monitor dela é fotografado (reduzido a 1568 px), e a prévia aparece com "Usar esta imagem" e "Descartar". Só vai para a IA na próxima mensagem, e só a imagem da última mensagem é reenviada.

### 4.4.4 Traduzir a tela (fase 9)
- **Atalho:** Ctrl+Shift+T por padrão, trocável em Ajustes › Atalho. Apertar de novo, Esc, "Fechar" ou clicar fora fecha.
- **Como funciona:** o IconApp se esconde por um instante e fotografa o monitor onde está o mouse. O **OCR do próprio Windows** (offline, no idioma do perfil) lê as linhas e as posições das palavras. Linhas próximas viram blocos (parágrafos), e leituras ruins (letras empilhadas) são descartadas. Uma janela transparente, sempre no topo, cobre o monitor com uma caixa por bloco, no mesmo lugar, com a cor de fundo e a cor da letra tiradas da própria tela. Passar o mouse mostra o original. "Copiar tudo" copia a tradução.
- **Idioma por bloco:** o idioma de cada bloco é reconhecido pelo alfabeto e pelas palavras comuns. O que já está no idioma de destino não é coberto. Texto curto sem pista só é traduzido se o idioma de destino quase não aparece na tela.
- **Offline (padrão):** tradutor do Firefox (Bergamot, WebAssembly, licença MPL-2.0) rodando dentro da janela, com os modelos 1.x da Mozilla baixados sob demanda (cerca de 20 MB por par, conferidos por SHA-256) em `traducao\`. Sem par direto, passa pelo inglês. Se falta um par, a barra diz qual baixar.
- **Com IA:** usa o serviço e a chave da Conversa. Vai só a lista de textos, nunca a imagem, num pedido só, e a resposta precisa ter o mesmo tamanho.
- **Limites:** o OCR só lê idiomas com pacote instalado no Windows. Texto muito pequeno ou estilizado, jogos em tela cheia exclusiva e vídeo protegido (aparece preto) não são lidos. A camada é uma foto do momento: se a tela mudar, aperte de novo.

### 4.5 Apps desinstalados
- Confere ao abrir o IconApp, a coluna ou o painel, e a cada 5 minutos.
- Steam, Epic e Riot: pelo registro de instalação da loja. Demais atalhos: pelo arquivo do programa.
- O que sumiu sai da pílula com um aviso e fica em **Meus apps > Desinstalados**. Se for reinstalado, volta com a contagem.
- Na dúvida (disco desconectado, pasta de rede, loja desconhecida), não tira nada.

### 4.6 Backup
Em **Ajustes > Cópia de segurança**. Um arquivo `.json` guarda categorias, apps, atalhos, cores e ajustes, e funciona em outro PC. Programas `.exe` são guardados só pelo caminho. Antes de restaurar, o estado atual é salvo na pasta de dados como `antes-de-restaurar-….json`.

## 5. Dados

| Tabela | Campos principais |
|---|---|
| `categories` | id, nome, ícone, cor, ordem |
| `folders` | id, category_id, nome, ordem |
| `items` | id, nome, tipo, destino, atalho_local, icone, category_id, folder_id, favorito, ordem |
| `launches` | id, item_id, data_hora, origem |
| `settings` | chave, valor |

Os dados ficam em `%LOCALAPPDATA%\com.iconapp.desktop\`.

## 6. Pontos técnicos

| Necessidade | Caminho |
|---|---|
| Receber arquivos do Explorer | Evento nativo de arrastar do Tauri, que entrega os caminhos |
| Reordenar dentro do painel | Biblioteca baseada em ponteiro, como `dnd-kit`. No Windows, o arrastar HTML5 conflita com o nativo do Tauri |
| Ícones em alta resolução | `IShellItemImageFactory`, salvos em PNG |
| Listar e abrir apps da Store | Pasta virtual `shell:AppsFolder` |
| Abrir itens | `ShellExecuteEx`, que respeita atalhos e pedidos de administrador |
| Ocultar ícones | `IFolderView2`, com a opção de não exibir ícones; validar na prova técnica |

## 7. Tarefas, em ordem

Já existem: pílula, coluna, cadastro, contagem de uso e cores. Os dados ficam em `library.json`; o banco SQLite entra quando houver histórico detalhado.

- [ ] **0. Prova técnica:** janela transparente, receber `.lnk`, extrair ícone, abrir app, ocultar e reexibir ícones
- [ ] **1. Base:** projeto, banco, migrações e registro de erros
- [ ] **2. Pílula:** escolher posição e monitor
- [ ] **3. Itens:** arrastar, extrair ícone, abrir, tratar repetidos
- [ ] **4. Painel:** grade, categorias, pastas, reordenar
- [ ] **5. Busca e teclado:** busca sem acento e atalho global
- [ ] **6. Adicionar:** lista de apps instalados
- [ ] **7. Importador:** área de trabalho, ocultar e restaurar
- [ ] **8. Jogos:** Steam e Epic
- [ ] **9. Acabamento:** bandeja, início com Windows, backup e instalador

## 8. Pronto quando

- [ ] Arrastar um atalho o deixa disponível no painel em menos de 1 segundo
- [ ] O painel abre em menos de 200 ms com 200 itens
- [ ] Apagar o atalho original não quebra o item
- [ ] Argumentos e pasta inicial do atalho são respeitados
- [ ] Um destino inexistente mostra aviso com opção de corrigir
- [ ] Funciona com dois monitores de escalas diferentes
- [ ] Restaurar a área de trabalho devolve exatamente o estado anterior
- [ ] Tudo continua igual após reiniciar o PC

## 9. Riscos

| Risco | Plano B |
|---|---|
| Arrastar de um programa administrador não funciona | Usar a tela Adicionar |
| Ocultar ícones falhar em alguma versão do Windows | Orientar: botão direito > Exibir > Mostrar ícones |
| Janela transparente com defeito visual | Botão com fundo sólido e cantos arredondados |
