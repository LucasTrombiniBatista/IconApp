import { useEffect, useMemo, useRef, useState } from "react";
import { api, languageName, type Block, type LanguagePair, type Shot } from "./model";

// ---------- idioma do texto ----------

const WORDS: Record<string, string[]> = {
  en: ["the", "and", "to", "of", "is", "you", "your", "for", "with", "this", "in", "on", "are", "it", "be", "or", "from", "will", "can", "not", "all",
    "settings", "file", "files", "recent", "open", "save", "new", "sign", "out", "started", "getting", "download", "now", "search", "help",
    "home", "edit", "view", "account", "next", "back", "close", "cancel", "add", "remove", "delete", "share", "more", "show", "learn"],
  pt: ["de", "que", "não", "para", "com", "uma", "um", "os", "as", "do", "da", "dos", "das", "em", "no", "na", "você", "seu", "sua", "são", "mais", "como",
    "arquivo", "arquivos", "pasta", "tarefas", "abrir", "salvar", "novo", "nova", "buscar", "ajuda", "início", "editar", "conta", "próximo",
    "voltar", "fechar", "cancelar", "adicionar", "remover", "excluir", "compartilhar", "configurações", "recentes", "projetos", "ver"],
  es: ["de", "que", "el", "la", "los", "las", "para", "con", "una", "por", "su", "es", "y", "del", "más", "como", "archivo"],
  fr: ["le", "la", "les", "de", "des", "et", "est", "pour", "vous", "votre", "une", "dans", "sur", "pas", "avec", "fichier"],
  de: ["der", "die", "das", "und", "ist", "nicht", "mit", "sie", "ein", "eine", "für", "auf", "zu", "den", "ihre", "datei"],
  it: ["il", "di", "che", "la", "per", "non", "una", "con", "sono", "del", "della", "gli", "le", "tuo", "file"],
  nl: ["de", "het", "een", "en", "van", "niet", "voor", "met", "je", "uw", "zijn", "op", "bestand"],
};

/** Adivinha o idioma pelo alfabeto e pelas palavras mais comuns. */
export function detect(text: string): string | null {
  if (/[\u3040-\u30ff]/.test(text)) return "ja";
  if (/[\uac00-\ud7af]/.test(text)) return "ko";
  if (/[\u4e00-\u9fff]/.test(text)) return "zh";
  if (/[\u0400-\u04ff]/.test(text)) return /[іїєґ]/i.test(text) ? "uk" : "ru";
  const words = text.toLowerCase().match(/\p{L}+/gu) ?? [];
  let best: string | null = null;
  let score = 0;
  for (const [code, list] of Object.entries(WORDS)) {
    const set = new Set(list);
    const hits = words.filter((w) => set.has(w)).length;
    if (hits > score) [best, score] = [code, hits];
  }
  if (best === "pt" || best === "es") {
    // Acentos típicos desempatam os dois.
    if (/[ãõç]/.test(text)) best = "pt";
    else if (/[ñ¿¡]/.test(text)) best = "es";
  }
  return score > 0 ? best : null;
}

// ---------- tradução offline (tradutor do Firefox, dentro da janela) ----------

type Translator = { translate: (r: { from: string; to: string; text: string; html: boolean }) => Promise<{ target: { text: string } }> };
let offline: Promise<Translator> | null = null;

async function makeOffline(pairs: LanguagePair[]): Promise<Translator> {
  // Endereço completo: assim o Vite não tenta processar o arquivo da pasta public.
  const path = new URL("/bergamot/translator.js", location.href).href;
  const mod = await import(/* @vite-ignore */ path);
  class Backing extends mod.TranslatorBacking {
    async loadModelRegistery() {
      return pairs.map(({ from, to }) => ({ from, to, files: {} }));
    }
    async loadTranslationModel({ from, to }: { from: string; to: string }) {
      const parts = await api.offlineParts(from, to);
      const buffers: Record<string, ArrayBuffer> = {};
      for (const part of parts) buffers[part] = await api.offlineFile(from, to, part);
      const vocabs = buffers.vocab ? [buffers.vocab] : [buffers.srcvocab, buffers.trgvocab];
      return { model: buffers.model, shortlist: buffers.lex, vocabs, qualityModel: null, config: {} };
    }
  }
  const backing = new (Backing as unknown as new (options: object) => object)({ pivotLanguage: "en", downloadTimeout: 0 });
  return new mod.BatchTranslator({ workers: 1 }, backing) as Translator;
}

/** Os pares baixados permitem ir de `from` para `to`, direto ou passando pelo inglês? */
export function route(pairs: LanguagePair[], from: string, to: string): boolean {
  const has = (a: string, b: string) => pairs.some((p) => p.from === a && p.to === b);
  return has(from, to) || (has(from, "en") && has("en", to));
}

// ---------- a camada ----------

/**
 * Decide, bloco por bloco, de que idioma traduzir. Bloco curto sem pistas fica com o idioma
 * mais comum da tela. Bloco que já está no idioma de destino não é coberto (null).
 */
export function plan(texts: string[], target: string, unknown: string | null = null): { sources: (string | null)[]; main: string | null } {
  const found = texts.map(detect);
  const count = new Map<string, number>();
  for (const lang of found) if (lang && lang !== target) count.set(lang, (count.get(lang) ?? 0) + 1);
  const main = [...count].sort((a, b) => b[1] - a[1])[0]?.[0] ?? null;
  // Se o idioma de destino já aparece bastante na tela, texto curto sem pista fica como está:
  // provavelmente é um botão ou nome no seu idioma.
  const known = found.filter(Boolean).length;
  const home = found.filter((lang) => lang === target).length;
  const guess = known > 0 && home / known < 0.2;
  const sources = found.map((lang, i) => {
    const words = (texts[i].match(/\p{L}+/gu) ?? []).length;
    const source = lang ?? (guess || words >= 4 ? main ?? unknown : null);
    return source && source !== target ? source : null;
  });
  return { sources, main };
}

type State =
  | { kind: "reading" }
  | { kind: "working"; from: string | null; sources: (string | null)[] }
  | { kind: "done"; from: string | null; sources: (string | null)[]; texts: (string | null)[]; note: string | null; missing: string[] }
  | { kind: "error"; message: string; missing?: string[] };

/** Baixa o par direto ou, se não existir, os dois passando pelo inglês. */
async function fetchLanguage(from: string, to: string) {
  try {
    await api.offlineDownload(from, to);
  } catch {
    if (from !== "en") await api.offlineDownload(from, "en");
    if (to !== "en") await api.offlineDownload("en", to);
  }
}

export default function Overlay() {
  const [shot, setShot] = useState<Shot | null>(null);
  const [state, setState] = useState<State>({ kind: "reading" });
  const [hover, setHover] = useState<number | null>(null);
  const [copied, setCopied] = useState(false);
  const started = useRef(false);

  const close = () => void api.closeOverlay();

  useEffect(() => {
    const key = (event: KeyboardEvent) => event.key === "Escape" && close();
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);

  const run = async () => {
    {
      const shot = await api.overlayShot();
      setShot(shot);
      if (!shot) return setState({ kind: "error", message: "Nada para traduzir" });
      if (shot.error) return setState({ kind: "error", message: shot.error });
      const texts = shot.blocks.map((b) => b.text);
      const ia = shot.engine === "ia";
      // Com IA, ela mesma reconhece o idioma: só fica de fora o que já está no destino.
      // Com IA, o idioma não precisa ser reconhecido aqui: a IA reconhece.
      const { sources: wanted, main } = plan(texts, shot.target, ia ? "?" : null);
      if (!wanted.some(Boolean)) {
        return setState({
          kind: "error",
          message: ia || main ? `Tudo já está em ${languageName(shot.target)}` : "Não reconheci o idioma. Tente a tradução com IA nos Ajustes",
        });
      }
      setState({ kind: "working", from: main, sources: wanted });
      try {
        const out: (string | null)[] = texts.map(() => null);
        let note: string | null = null;
        let lacking: string[] = [];
        if (ia) {
          const picked = texts.filter((_, i) => wanted[i]);
          const translated = await api.translateAi(picked, shot.target);
          let k = 0;
          wanted.forEach((w, i) => w && (out[i] = translated[k++]));
        } else {
          const pairs = await api.offlineInstalled();
          const langs = [...new Set(wanted.filter((w): w is string => !!w))];
          const ready = langs.filter((from) => route(pairs, from, shot.target));
          const missing = langs.filter((from) => !ready.includes(from));
          if (missing.length) {
            note = `Falta baixar ${missing.map((m) => `${languageName(m)} → ${languageName(shot.target)}`).join(", ")}`;
          }
          lacking = missing;
          if (!ready.length) return setState({ kind: "error", message: note!, missing });
          offline ??= makeOffline(pairs);
          const translator = await offline;
          await Promise.all(
            texts.map(async (text, i) => {
              const from = wanted[i];
              if (!from || !ready.includes(from)) return;
              // Título curto sem ponto confunde o modelo pequeno: o ponto final ajuda e depois sai.
              const short = !/[.!?:]$/.test(text.trim()) && text.trim().split(/\s+/).length <= 4;
              const result = (await translator.translate({ from, to: shot.target, text: short ? `${text.trim()}.` : text, html: false })).target.text;
              let clean = short ? result.trim().replace(/[.。]$/, "") : result.trim();
              // O modelo às vezes põe um travessão ou aspas que não estavam no original.
              if (!/^[-–—"'«]/.test(text.trim())) clean = clean.replace(/^[-–—"'«]\s*/, "");
              out[i] = clean;
            }),
          );
        }
        setState({ kind: "done", from: main, sources: wanted, texts: out, note, missing: lacking });
      } catch (error) {
        offline = null;
        setState({ kind: "error", message: String(error) });
      }
    }
  };

  useEffect(() => {
    if (started.current) return;
    started.current = true;
    void run();
  }, []);

  const missing = (state.kind === "error" && state.missing) || (state.kind === "done" && state.missing) || [];
  const download = async () => {
    const target = shot?.target ?? "pt";
    setState({ kind: "error", message: "Baixando o idioma… (cerca de 20 MB)" });
    try {
      for (const from of missing) await fetchLanguage(from, target);
      offline = null;
      await run();
    } catch (error) {
      setState({ kind: "error", message: `Não consegui baixar: ${error}` });
    }
  };

  const scale = shot?.scale ?? 1;
  const texts = state.kind === "done" ? state.texts : null;
  const sources = state.kind === "working" || state.kind === "done" ? state.sources : null;
  const from = state.kind === "working" || state.kind === "done" ? state.from : null;
  const label = useMemo(() => {
    if (!shot) return "Lendo a tela…";
    const engine = shot.engine === "ia" ? "IA" : "Offline";
    return `${from ? languageName(from) : "Vários"} → ${languageName(shot.target)} · ${engine}`;
  }, [shot, from]);

  const copy = async () => {
    if (!texts) return;
    await navigator.clipboard.writeText(texts.filter(Boolean).join("\n\n"));
    setCopied(true);
  };

  return (
    <div className="overlay" onClick={(event) => event.target === event.currentTarget && close()}>
      {shot?.blocks.map((block, i) => sources?.[i] && (texts === null || texts[i]) && (
        <Box
          key={i}
          index={i}
          block={block}
          scale={scale}
          text={texts?.[i] ?? null}
          hovered={hover === i}
          onHover={(on) => setHover(on ? i : null)}
        />
      ))}
      <div className="overlay-bar" role="status">
        <i />
        <span>{state.kind === "error" ? state.message : state.kind === "done" ? (state.note ?? label) : `Traduzindo… ${label}`}</span>
        {missing.length > 0 && <button onClick={download}>Baixar e traduzir</button>}
        {texts && <button onClick={copy}>{copied ? "Copiado" : "Copiar tudo"}</button>}
        <button className="close" onClick={close}>
          Fechar
        </button>
      </div>
    </div>
  );
}

/** Tamanho de letra que faz o texto caber na caixa. */
export function fit(text: string, w: number, h: number, line: number): number {
  let size = Math.max(9, Math.min(line * 0.8, 64));
  const area = (s: number) => {
    const perLine = Math.max(1, Math.floor(w / (s * 0.52)));
    const lines = Math.ceil(text.length / perLine);
    return lines * s * 1.2;
  };
  while (size > 9 && area(size) > h) size -= 0.5;
  return size;
}

function Box(props: { index: number; block: Block; scale: number; text: string | null; hovered: boolean; onHover: (on: boolean) => void }) {
  const { block, scale, text, hovered } = props;
  const [x, y, w, h] = [block.x / scale - 3, block.y / scale - 2, block.w / scale + 6, block.h / scale + 4];
  const size = text ? fit(text, w - 6, h, block.line / scale) : 0;
  return (
    <>
      <div
        data-i={props.index}
        className={`overlay-box${text ? "" : " is-waiting"}`}
        style={{ left: x, top: y, width: w, minHeight: h, background: block.background, color: block.color, fontSize: size }}
        onMouseEnter={() => props.onHover(true)}
        onMouseLeave={() => props.onHover(false)}
      >
        {text}
      </div>
      {hovered && text && (
        <div className="overlay-original" style={{ left: x, top: y + h + 6, maxWidth: Math.max(w, 320) }}>
          Original: {block.text}
        </div>
      )}
    </>
  );
}
