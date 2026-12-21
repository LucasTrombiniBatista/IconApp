import { useEffect, useState } from "react";
import { api, LANGUAGES, languageName, type LanguagePair, type Translation } from "./model";

const MB = (bytes: number) => `${Math.max(1, Math.round(bytes / 1_000_000))} MB`;

/** Converte a tecla apertada no que o Windows entende. Precisa de um modificador, menos nas teclas F. */
export function readShortcut(event: { ctrlKey: boolean; altKey: boolean; shiftKey: boolean; metaKey: boolean; keyCode: number; key: string }) {
  const { keyCode } = event;
  const letter = (keyCode >= 0x30 && keyCode <= 0x39) || (keyCode >= 0x41 && keyCode <= 0x5a);
  const fkey = keyCode >= 0x70 && keyCode <= 0x87;
  if (!letter && !fkey) return null;
  const modifiers = (event.altKey ? 1 : 0) | (event.ctrlKey ? 2 : 0) | (event.shiftKey ? 4 : 0) | (event.metaKey ? 8 : 0);
  if (!modifiers && !fkey) return null;
  const names = [event.ctrlKey && "Ctrl", event.altKey && "Alt", event.shiftKey && "Shift", event.metaKey && "Win"].filter(Boolean);
  const key = fkey ? `F${keyCode - 0x6f}` : String.fromCharCode(keyCode);
  return { modifiers, key: keyCode, label: [...names, key].join("+") };
}

export function TranslationRows(props: { say: (text: string) => void }) {
  const [settings, setSettings] = useState<Translation | null>(null);
  const [hasAi, setHasAi] = useState(false);
  const [installed, setInstalled] = useState<LanguagePair[]>([]);
  const [available, setAvailable] = useState<LanguagePair[] | null>(null);
  const [choice, setChoice] = useState("");
  const [recording, setRecording] = useState(false);
  const [busy, setBusy] = useState<string | null>(null);

  useEffect(() => {
    void api.translation().then(setSettings);
    void api.aiStatus().then((s) => setHasAi(!!s.provider && s.hasKey));
    void api.offlineInstalled().then(setInstalled);
  }, []);

  if (!settings) return null;

  const save = async (next: Translation) => {
    try {
      setSettings(await api.setTranslation(next));
    } catch (error) {
      props.say(String(error));
    }
  };

  const record = (event: React.KeyboardEvent) => {
    event.preventDefault();
    if (event.key === "Escape") return setRecording(false);
    const read = readShortcut(event.nativeEvent);
    if (!read) return;
    setRecording(false);
    void save({ ...settings, ...read });
  };

  const showMore = async () => {
    try {
      setBusy("lista");
      const list = await api.offlineAvailable();
      setAvailable(list.filter((p) => !installed.some((i) => i.from === p.from && i.to === p.to)));
    } catch (error) {
      props.say(String(error));
    } finally {
      setBusy(null);
    }
  };

  const download = async (value: string) => {
    const [from, to] = value.split(">");
    try {
      setBusy(value);
      const pair = await api.offlineDownload(from, to);
      setInstalled((list) => [...list, pair]);
      setAvailable((list) => list?.filter((p) => !(p.from === from && p.to === to)) ?? null);
      setChoice("");
      props.say(`${languageName(from)} → ${languageName(to)} baixado`);
    } catch (error) {
      props.say(String(error));
    } finally {
      setBusy(null);
    }
  };

  const remove = async ({ from, to }: LanguagePair) => {
    await api.offlineRemove(from, to);
    setInstalled((list) => list.filter((p) => !(p.from === from && p.to === to)));
  };

  // Sugere primeiro os pares que chegam no idioma escolhido.
  const sorted = [...(available ?? [])].sort((a, b) => Number(b.to === settings.target) - Number(a.to === settings.target));

  return (
    <>
      <div className="row plain">
        <b>Traduzir a tela</b>
        <small>Traduz o texto do monitor no lugar. Esc fecha</small>
      </div>
      <div className="row">
        <b>Atalho</b>
        <small>{recording ? "Aperte as teclas novas, ou Esc para cancelar" : "Clique e aperte as teclas novas"}</small>
        <button
          className={`shortcut${recording ? " is-recording" : ""}`}
          aria-label="Atalho de traduzir a tela"
          onClick={(event) => {
            event.currentTarget.focus();
            setRecording(true);
          }}
          onKeyDown={recording ? record : undefined}
          onBlur={() => setRecording(false)}
        >
          {recording ? "…" : settings.label}
        </button>
      </div>
      <div className="row">
        <b>Traduzir para</b>
        <small>Idioma do texto que aparece por cima</small>
        <select aria-label="Traduzir para" value={settings.target} onChange={(e) => void save({ ...settings, target: e.target.value })}>
          {LANGUAGES.map(([code, name]) => (
            <option key={code} value={code}>
              {name}
            </option>
          ))}
        </select>
      </div>
      <div className="row">
        <b>Quem traduz</b>
        <small>{hasAi ? "Offline: nada sai do PC. IA: usa a chave da Conversa" : "Offline: nada sai do PC. Para usar IA, configure a Conversa"}</small>
        <div className="segments" role="group" aria-label="Quem traduz">
          <button aria-pressed={settings.engine === "offline"} onClick={() => void save({ ...settings, engine: "offline" })}>
            Offline
          </button>
          <button
            aria-pressed={settings.engine === "ia"}
            disabled={!hasAi}
            onClick={() => void save({ ...settings, engine: "ia" })}
          >
            IA
          </button>
        </div>
      </div>
      <div className="row languages">
        <b>Idiomas offline</b>
        <small>
          {installed.length
            ? installed.map((p) => `${languageName(p.from)} → ${languageName(p.to)} · ${MB(p.size)}`).join(" · ")
            : "Nenhum baixado ainda. Cada par tem cerca de 20 MB"}
        </small>
        {available === null ? (
          <button className="quiet" disabled={busy !== null} onClick={showMore}>
            {busy === "lista" ? "Buscando…" : "Baixar outro idioma"}
          </button>
        ) : (
          <div className="download">
            <select aria-label="Idioma para baixar" value={choice} onChange={(e) => setChoice(e.target.value)}>
              <option value="">Escolha</option>
              {sorted.map((p) => (
                <option key={`${p.from}>${p.to}`} value={`${p.from}>${p.to}`}>
                  {languageName(p.from)} → {languageName(p.to)} · {MB(p.size)}
                </option>
              ))}
            </select>
            <button className="quiet" disabled={!choice || busy !== null} onClick={() => void download(choice)}>
              {busy && busy !== "lista" ? "Baixando…" : "Baixar"}
            </button>
          </div>
        )}
        {installed.length > 0 && (
          <ul className="pairs">
            {installed.map((p) => (
              <li key={`${p.from}${p.to}`}>
                {languageName(p.from)} → {languageName(p.to)}
                <button className="quiet" onClick={() => void remove(p)}>
                  Remover
                </button>
              </li>
            ))}
          </ul>
        )}
      </div>
      <div className="row plain">
        <b>Privacidade</b>
        <small>Com IA, o texto lido da tela vai para o serviço. A imagem nunca vai. Os idiomas vêm do Firefox (Mozilla)</small>
      </div>
    </>
  );
}
