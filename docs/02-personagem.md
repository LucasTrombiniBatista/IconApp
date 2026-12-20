# Projeto 2: Personagem e sugestões

> Dá vida ao launcher e o faz reagir ao que acontece, sem IA. [Voltar à visão geral](00-visao-geral.md)

## 1. Objetivo

Transformar o botão em um companheiro que percebe o contexto e oferece o app certo na hora certa, sem atrapalhar.

**Depende de:** [Launcher](01-launcher.md) em uso, com apps categorizados e histórico de aberturas.

## 2. O personagem

Escolhido: **Pílula viva**, em preto e carmim. A cor pode ser trocada no app.

- Tem a mesma forma da pílula onde mora.
- O corpo estica e a boca abre para receber atalhos.
- Poucas peças, portanto fácil de animar e legível em tamanho pequeno.

**Personalidade:** curiosa, prestativa e discreta. Fala pouco, em frases curtas, e nunca faz você se sentir culpado.

### Estados

| Estado | Quando | O que se vê |
|---|---|---|
| Parada | Padrão | Pisca e respira de vez em quando |
| Curiosa | Cursor por perto | Olhos seguem o cursor |
| Com fome | Arquivo arrastado sobre ela | Corpo estica, boca abre, olhos crescem |
| Comendo | Item solto | Fecha, mastiga e mostra a categoria |
| Confusa | Item inválido ou repetido | Inclina e devolve |
| Sugerindo | Há uma sugestão | Pulinho único e balão |
| Feliz | Sugestão aceita | Sorriso rápido |
| Dormindo | Sem uso por alguns minutos | Olhos fechados, animação parada |
| Escondida | Tela cheia ou modo silencioso | Some ou vira uma aba na borda |

Prioridade quando dois estados competem: escondida > arrastar > sugerindo > demais.

### Acessórios
Óculos em Estudos, headset em Jogos, gravata em Trabalho. São só visuais e podem ser desligados.

### Produção da arte
Primeira versão em **SVG animado por código**: nítido em qualquer escala e fácil de ajustar. Se precisar de mais expressão, avaliar Rive. A animação deve ficar isolada em um componente que recebe apenas `estado` e `acessório`, para permitir trocar o personagem no futuro.

## 3. Como ela entende o contexto

| Sinal | Origem no Windows | Exemplo |
|---|---|---|
| App em foco | `SetWinEventHook` | `chrome.exe` |
| Título da janela | Mesma origem | "Aula 3: Funções - YouTube" |
| Mídia tocando | Controles de mídia do sistema (GSMTC) | Vídeo em reprodução |
| Tela cheia | `SHQueryUserNotificationState` | Jogo ou apresentação |
| Horário | Relógio | Noite de dia útil |
| Apps já abertos | Lista de processos | Obsidian já está aberto |

Ela **não vê o conteúdo da tela** nesta etapa, e por isso erra quando o título não ajuda. Um vídeo chamado "Parte 3" não será reconhecido como aula. Sites dependem do título que o navegador mostra.

## 4. Motor de sugestões

### Regras
Formato: **quando** (condições) → **sugerir** (app, categoria ou modo).

```json
{
  "nome": "Videoaula",
  "quando": {
    "midia_tocando": true,
    "titulo_contem_algum": ["aula", "curso", "tutorial", "lecture"]
  },
  "sugerir": { "categoria": "Estudos" }
}
```

Regras iniciais: videoaula, programação, reunião, jogos e escrita. O editor usa listas e botões; ninguém precisa ver JSON.

### Hábitos
Contagem local simples: *depois do contexto X, o app Y foi aberto em até 10 minutos?* Só vira sugestão após pelo menos 5 ocorrências. Não é IA, e a interface consegue explicar: "Você costuma abrir o Obsidian durante aulas".

### Escolha
1. Reúne candidatos das regras e dos hábitos.
2. Remove apps já abertos, bloqueados ou recusados há pouco.
3. Regras criadas por você vencem; depois hábitos; depois regras de fábrica.
4. Mostra no máximo 3 opções.

### Freios contra irritação
- O contexto precisa durar 20 segundos.
- Intervalo mínimo de 15 minutos entre balões.
- O balão some em 8 segundos e nunca rouba o foco do teclado.
- Duas recusas seguidas pausam aquela sugestão por uma semana.
- Opções sempre visíveis: "Agora não" e "Não sugerir mais".

Os números são pontos de partida e ficam nas configurações.

## 5. Modos

Um modo abre um conjunto de apps com um clique.

| Modo | Exemplo |
|---|---|
| Estudar | Obsidian + navegador + música |
| Trabalhar | Editor + e-mail + agenda |
| Jogar | Discord + Steam e personagem em silêncio |

A primeira versão só abre apps. Posicionar janelas e fechar programas ficam para depois.

## 6. Dados

| Tabela | Campos principais |
|---|---|
| `rules` | id, nome, condicoes, sugestao, origem, ativa |
| `suggestions` | id, item_id, motivo, data_hora, resposta |
| `context_stats` | contexto, item_id, ocorrencias |
| `modes`, `mode_items` | nome, ícone, itens e ordem |
| `ignored_apps` | executável |

Títulos de janelas não são gravados.

## 7. Tarefas, em ordem

- [ ] **1. Desenho:** aparência final e folha de expressões
- [ ] **2. Animação:** componente, máquina de estados e reação ao arrastar
- [ ] **3. Presença:** dormir, esconder em tela cheia, modo silencioso
- [ ] **4. Contexto:** leitura dos sinais e tela de diagnóstico
- [ ] **5. Regras:** motor, regras iniciais e testes automáticos
- [ ] **6. Balão:** sugestão, resposta e freios
- [ ] **7. Editor de regras**
- [ ] **8. Modos**
- [ ] **9. Hábitos:** contagem e explicação
- [ ] **10. Acessórios**

## 8. Pronto quando

- [ ] Uma videoaula com título claro sugere Estudos
- [ ] Nunca sugere um app que já está aberto
- [ ] Some em tela cheia e volta depois
- [ ] O balão não interrompe a digitação
- [ ] Toda sugestão responde "por que estou vendo isso?"
- [ ] Uso de CPU próximo de zero quando dorme
- [ ] Respeita a opção do Windows de reduzir animações
- [ ] Em uma semana de uso, ao menos 1 em cada 4 sugestões é aceita

## 9. Riscos

| Risco | Plano B |
|---|---|
| Sugestões erradas | Começar com poucas regras e mostrar o motivo |
| Alguns players não informam a mídia | Usar app e título |
| Arte demorar demais | Lançar com 4 estados: parada, comendo, sugerindo e dormindo |
