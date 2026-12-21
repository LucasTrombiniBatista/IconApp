# IconApp features

[Versão em português](funcionalidades.md)

IconApp replaces your desktop icons with a pill at the top of the screen. This page shows each feature, what it is for and how to use it.

Note: the app interface is in Portuguese. Button names are shown in Portuguese with a translation.

![IconApp overview](media/demo.gif)

[Full video](media/iconapp-demo.mp4)

## Contents

1. [The pill](#the-pill)
2. [Search](#search)
3. [Categories and folders](#categories-and-folders)
4. [Adding apps](#adding-apps)
5. [Clean desktop](#clean-desktop)
6. [Games](#games)
7. [Uninstalled apps](#uninstalled-apps)
8. [Character, suggestions and modes](#character-suggestions-and-modes)
9. [Colors](#colors)
10. [AI chat](#ai-chat)
11. [MCP tools](#mcp-tools)
12. [Look at the screen](#look-at-the-screen)
13. [Translate the screen](#translate-the-screen)
14. [Tray, startup and backup](#tray-startup-and-backup)
15. [Privacy](#privacy)
16. [Shortcuts](#shortcuts)

## The pill

**What it is:** a black bar at the top of the screen, with the character and up to 5 colored categories.

**What it's for:** reach any app in two clicks, with no icons on the desktop.

**How to use:**
1. Click a category. A column with 5 apps drops down: favorites first, then the most used.
2. Click an app to open it.
3. Click outside or press `Esc` to close the column.
4. Click the character to open the panel.

After 3 seconds without use, the pill slides away. It comes back when the mouse reaches the top or with the global shortcut. It also hides during full-screen games and videos. In Settings you pick the position (left, center or right) and the monitor.

**Shortcut:** `Ctrl+Alt+Space` shows the pill. If another program already uses it, `Ctrl+Shift+Space` is used instead.

## Search

**What it is:** a search field in **Meus apps** (My apps), in the panel.

**What it's for:** find an app in any category without remembering where it is.

**How to use:**
1. Open the panel by clicking the character.
2. Type part of the name. Accents don't matter.
3. Press `Enter` to open the first result. The panel closes.

**Shortcut:** `Enter` opens the first result. `Esc` clears the search.

![Search](media/busca.gif)

## Categories and folders

**What it is:** groups of apps. The starting categories are Studies, Work, Games, Creation and Utilities.

**What it's for:** sort your apps the way you work.

**How to use:**
1. In the **Categorias** (Categories) tab, create, rename, reorder, change the icon and color, or delete a category.
2. Choose which categories show on the pill (up to 5).
3. In **Meus apps**, use **Nova pasta…** (New folder) to group apps inside a category. There is only one folder level.
4. Click an app's star to make it a favorite.

The limit is 12 categories, plus Favorites. Deleting a category with apps asks first and moves the apps to another one.

![Categories and folders](media/categorias.gif)

## Adding apps

**What it is:** the way to put apps, folders, files and sites in IconApp.

**What it's for:** build your list without typing paths.

**How to use:**
1. Drag a shortcut, program, folder or file onto the pill.
2. Drop it on a category to save it there, or anywhere else to review the name and category.
3. Or open **Cadastrar** (Add) and search the list of installed apps. This helps with Microsoft Store apps.

Duplicates are flagged instead of added twice. The app keeps a copy of the shortcut, so it still works if the original is deleted.

## Clean desktop

**What it is:** import your desktop shortcuts and hide the icons.

**What it's for:** an empty desktop without deleting anything.

**How to use:**
1. Open **Cadastrar > Trazer da área de trabalho** (Add > Bring from desktop).
2. Uncheck what you don't want and check the categories.
3. After importing, the app offers to hide the icons.
4. To bring them back: Settings tab, right-click on the pill, or the tray menu.

Hiding applies to all icons, including the Recycle Bin. Uninstalling IconApp brings the icons back.

## Games

**What it is:** a scan for games installed from Steam and Epic.

**What it's for:** put your games on the pill without hunting for shortcuts.

**How to use:**
1. Open **Cadastrar > Encontrar jogos** (Add > Find games).
2. Check the games and confirm the category.
3. Games from other stores are added by dragging their shortcut.

In Settings, **Horas da Steam** (Steam hours, off by default) puts the most played games first. The app never reads the Steam accounts file.

![Games](media/jogos.gif)

## Uninstalled apps

**What it is:** an automatic check for apps that left the computer.

**What it's for:** the pill never shows apps that no longer open.

**How it works:** the app checks on startup and every 5 minutes. Missing apps go to **Meus apps > Desinstalados** (Uninstalled). If you reinstall, they come back. When in doubt, such as a disconnected drive, nothing is removed.

## Character, suggestions and modes

**What it is:** the Living Pill, a character that suggests apps based on the time and your habits.

**What it's for:** bring up the right app at the right time, without getting in the way.

**How to use:**
1. When a bubble shows up, click **Abrir** (Open) or **Agora não** (Not now).
2. Right-click the character to switch modes: Study, Work or Play.
3. In a mode, its category comes first and only it gets suggestions.

The bubble fades after 15 seconds and never shows in full screen. **Agora não** snoozes for 4 hours. Suggestions can be turned off in Settings. The character only sees what was opened through IconApp.

## Colors

**What it is:** the color of the character and of each category.

**How to use:** in the **Cores** (Colors) tab, pick a preset, adjust RGB or type a code. The pill background is always black.

## AI chat

**What it is:** an optional chat with the character, using Claude, OpenAI or OpenCode Go.

**What it's for:** ask in plain text, like "open my study apps" or "sort my games".

**How to use:**
1. Open the **Conversa** (Chat) tab in the panel.
2. Choose the service and paste your key. The app tests the key before saving it.
3. Type your request.
4. The AI answers with buttons: open several apps, open a site or folder, switch mode or reorganize apps.
5. Nothing happens until you click. To reorganize, the app shows a summary and only changes things after **Aplicar** (Apply).

The AI only gets app names and categories, the mode and the time. Never file paths.

![AI chat](media/conversa.gif)

## MCP tools

**What it is:** a link to local MCP servers, which give the AI new tools.

**How to use:**
1. In **Conversa > Trocar > Ferramentas** (Chat > Change > Tools), add the server name and command (for example `npx -y package`).
2. When the AI wants to use a tool, a card shows the data.
3. Click **Permitir** (Allow) or **Recusar** (Deny). Every use asks for permission.

## Look at the screen

**What it is:** a button in the chat that takes a picture of the monitor.

**What it's for:** ask the AI about what is on screen.

**How to use:**
1. Click the look-at-the-screen button in the chat.
2. Check the preview and click **Usar esta imagem** (Use this image) or **Descartar** (Discard).
3. The image is sent only with your next message.

## Translate the screen

**What it is:** translates the text on your monitor in place, on top of the original.

**What it's for:** read an app, site or game in another language without copy and paste.

**How to use:**
1. Press `Ctrl+Shift+T`.
2. The app reads the text with Windows OCR and covers each block with the translation.
3. Hover a block to see the original.
4. Click **Copiar tudo** (Copy all) to copy the translation.
5. Press the shortcut again, press `Esc` or click outside to close.

By default translation is offline, using the Firefox translator. Each language pair is downloaded once (about 20 MB). You can also translate with the chat's AI: then only the text is sent, never the image. The target language and the shortcut can be changed in Settings.

Limits: OCR only reads languages installed in Windows. Very small text, exclusive full-screen games and protected video are not read. If the screen changes, press again.

**Shortcut:** `Ctrl+Shift+T` (can be changed in Settings).

![Translate the screen](media/traduzir.gif)

## Tray, startup and backup

- **Tray:** click the icon to show the pill. Right-click gives Show, Add app, Settings, Start with Windows and Quit.
- **Start with Windows:** on by default, can be turned off in Settings.
- **Single instance:** opening the app again just shows the pill.
- **Backup:** in **Ajustes > Cópia de segurança** (Settings > Backup), a `.json` file stores categories, apps, colors and settings, and works on another PC. Before restoring, the current state is saved.

## Privacy

- **Keys in the Windows vault:** AI keys live in Windows Credential Manager. They never go into the data file or the backup.
- **The AI never acts on its own:** every action is a button, and every MCP tool use asks for permission.
- **Offline translation by default:** screen text is translated on your computer. With AI, only the text is sent.
- **Your data stays on your PC:** the app doesn't read game store account data and doesn't watch other programs.

## Shortcuts

| Shortcut | What it does |
|---|---|
| `Ctrl+Alt+Space` (or `Ctrl+Shift+Space`) | Shows the pill |
| `Ctrl+Shift+T` | Translates the screen (can be changed) |
| `Esc` | Closes the column, the panel or the translation |
| `Enter` in search | Opens the first result |
