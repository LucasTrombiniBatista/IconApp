// Troque aqui a versão e o link quando sair um instalador novo.
export const VERSION = "0.9.0";
export const DOWNLOAD_URL = `https://github.com/LucasTrombiniBatista/IconApp/releases/latest/download/IconApp_${VERSION}_x64-setup.exe`;
export const REPO_URL = "https://github.com/LucasTrombiniBatista/IconApp";

export type Lang = "pt" | "en";

export const TEXTS = {
  pt: {
    nav: ["Funções", "Traduzir a tela", "Privacidade"],
    download: "Baixar",
    badge: `Novo na ${VERSION} · Traduzir a tela`,
    title: ["Sua área de trabalho, limpa.", "Seus apps, a um clique."],
    lead: "O IconApp troca os ícones do Windows por uma pílula viva no topo da tela, com categorias, jogos, busca e um personagem que sugere o app certo na hora certa.",
    cta: "Baixar para Windows",
    see: "Ver em ação ↓",
    meta: "Gratuito · Windows 10 e 11 · 4,6 MB",
    search: "Buscar apps…",
    featuresTitle: "Tudo o que a área de trabalho deveria ser",
    features: [
      ["Categorias coloridas", "Estudos, Trabalho, Jogos… cada uma com os 5 apps que você mais usa."],
      ["Busca, pastas e favoritos", "Ache qualquer app digitando. Cores ajustáveis por RGB."],
      ["Jogos sozinhos", "Encontra os jogos da Steam e da Epic, sem você cadastrar nada."],
      ["Personagem e modos", "Estudar, Trabalhar, Jogar. A pílula sugere o app certo pela hora."],
      ["Conversa com IA (opcional)", "Claude, OpenAI ou OpenCode Go. Nada acontece sem o seu clique."],
      ["Área de trabalho limpa", "Importa os atalhos e esconde os ícones. Um botão traz tudo de volta."],
    ],
    translateKey: "Ctrl + Shift + T",
    translateTitle: ["Traduz a tela inteira.", "No lugar."],
    translateText: "A tradução aparece por cima do texto original, com as mesmas cores. Offline por padrão: nada sai do seu PC.",
    drag: "Arraste para comparar",
    privacy: ["Chaves no Cofre do Windows", "A IA nunca age sozinha", "Tradução offline"],
    finalTitle: "Limpe sua área de trabalho hoje.",
    finalButton: `Baixar IconApp ${VERSION}`,
    finalMeta: "Instalador do GitHub Releases · Windows 10/11",
    footer: "Feito no Brasil",
  },
  en: {
    nav: ["Features", "Translate the screen", "Privacy"],
    download: "Download",
    badge: `New in ${VERSION} · Translate the screen`,
    title: ["Your desktop, clean.", "Your apps, one click away."],
    lead: "IconApp swaps Windows desktop icons for a living pill at the top of the screen, with categories, games, search and a character that suggests the right app at the right time.",
    cta: "Download for Windows",
    see: "See it in action ↓",
    meta: "Free · Windows 10 and 11 · 4.6 MB",
    search: "Search apps…",
    featuresTitle: "Everything the desktop should be",
    features: [
      ["Colored categories", "Study, Work, Games… each one with the 5 apps you use most."],
      ["Search, folders and favorites", "Find any app by typing. Colors adjustable by RGB."],
      ["Games, found for you", "Finds your Steam and Epic games without any setup."],
      ["Character and modes", "Study, Work, Play. The pill suggests the right app for the time."],
      ["AI chat (optional)", "Claude, OpenAI or OpenCode Go. Nothing happens without your click."],
      ["A clean desktop", "Imports your shortcuts and hides the icons. One button brings them back."],
    ],
    translateKey: "Ctrl + Shift + T",
    translateTitle: ["Translates the whole screen.", "In place."],
    translateText: "The translation appears over the original text, in the same colors. Offline by default: nothing leaves your PC.",
    drag: "Drag to compare",
    privacy: ["Keys in the Windows vault", "The AI never acts alone", "Offline translation"],
    finalTitle: "Clean your desktop today.",
    finalButton: `Download IconApp ${VERSION}`,
    finalMeta: "Installer from GitHub Releases · Windows 10/11",
    footer: "Made in Brazil",
  },
} as const;
