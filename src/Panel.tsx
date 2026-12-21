import { useState } from "react";
import { AppIcon, Face, Icon } from "./art";
import { Chat } from "./Chat";
import { TranslationRows } from "./Translation";
import { Apps, Categories, Swatches } from "./Organize";
import {
  api,
  BLACK,
  contrast,
  DEFAULT_COLORS,
  fullColors,
  homes,
  toHex,
  toRgb,
  type Category,
  type CategoryId,
  type Colors,
  type DesktopScan,
  type Draft,
  type Item,
  type Settings,
  type Side,
  type Snapshot,
  type Sort,
  type ModeId,
} from "./model";

export type Tab = "apps" | "cadastrar" | "categorias" | "cores" | "ajustes" | "conversa";

const TABS: [Tab, string][] = [
  ["apps", "Meus apps"],
  ["cadastrar", "Cadastrar"],
  ["categorias", "Categorias"],
  ["cores", "Cores"],
  ["ajustes", "Ajustes"],
  ["conversa", "Conversa"],
];

export type Props = {
  tab: Tab;
  onTab: (tab: Tab) => void;
  categories: Category[];
  category: CategoryId;
  onCategory: (id: CategoryId) => void;
  items: Item[];
  sort: Sort;
  onSort: (sort: Sort) => void;
  colors: Colors;
  onColors: (colors: Colors) => void;
  still: boolean;
  onStill: (still: boolean) => void;
  pinned: boolean;
  steamHours: boolean;
  suggestions: boolean;
  onSuggestions: (enabled: boolean) => void;
  mode: ModeId | null;
  onMode: (mode: ModeId | null) => void;
  onSteamHours: (enabled: boolean) => void;
  onPinned: (pinned: boolean) => void;
  shortcut: string | null;
  settings?: Settings;
  onPlace: (side: Side, monitor: string | null) => void;
  onAutostart: (enabled: boolean) => void;
  onIconsHidden: (hidden: boolean) => Promise<void>;
  onRestored: (snapshot: Snapshot) => void;
  scan?: DesktopScan;
  onScan: (scan?: DesktopScan) => void;
  open: boolean;
  drafts: Draft[];
  onDrafts: (drafts: Draft[]) => void;
  onPaths: (paths: string[]) => Promise<void>;
  onSnapshot: (snapshot: Snapshot) => void;
  onOpen: (id: string) => void;
  /** Abre o app e fecha o painel. */
  onLaunch: (id: string) => void;
  onClose: () => void;
  hungry: boolean;
  message: string;
  say: (message: unknown) => void;
};

export function Panel(props: Props) {
  return (
    <div className={props.open ? "panel is-open" : "panel"} inert={!props.open}>
      <header>
        <button className="plain" onClick={props.onClose} aria-label="Voltar para a pílula">
          <Face mood={props.hungry ? "hungry" : "idle"} size={44} />
        </button>
        <nav>
          {TABS.map(([id, name]) => (
            <button key={id} aria-current={props.tab === id ? "page" : undefined} onClick={() => props.onTab(id)}>
              {name}
            </button>
          ))}
        </nav>
        <button className="plain" onClick={props.onClose} aria-label="Fechar">
          <Icon name="close" />
        </button>
      </header>
      {props.tab === "apps" && <Apps {...props} />}
      {props.tab === "cadastrar" && <Register {...props} />}
      {props.tab === "categorias" && <Categories {...props} />}
      {props.tab === "cores" && <ColorEditor {...props} />}
      {props.tab === "ajustes" && <Preferences {...props} />}
      {props.tab === "conversa" && <Chat onOpen={props.onOpen} onMode={props.onMode} onSnapshot={props.onSnapshot} say={props.say} />}
      <p className="status" role="status">
        {props.message}
      </p>
    </div>
  );
}

function CategorySelect(props: {
  categories: Category[];
  value: CategoryId;
  label: string;
  onChange: (id: CategoryId) => void;
}) {
  return (
    <select value={props.value} aria-label={props.label} onChange={(event) => props.onChange(event.target.value)}>
      {homes(props.categories).map(({ id, name }) => (
        <option key={id} value={id}>
          {name}
        </option>
      ))}
    </select>
  );
}

function Register(props: Props) {
  const { categories, drafts, onDrafts, onPaths, onSnapshot, onTab, onCategory, hungry, say, scan, onScan } = props;
  const [busy, setBusy] = useState(false);
  const edit = (path: string, change: Partial<Draft>) =>
    onDrafts(drafts.map((draft) => (draft.path === path ? { ...draft, ...change, error: null } : draft)));

  async function run(task: () => Promise<void>) {
    setBusy(true);
    try {
      await task();
    } catch (error) {
      say(error);
    } finally {
      setBusy(false);
    }
  }

  const [fromStores, setFromStores] = useState(false);
  const findGames = () =>
    run(async () => {
      const found = await api.findGames();
      setFromStores(found.length > 0);
      onDrafts(found);
      if (!found.length) say("Nenhum jogo novo: os instalados da Steam e da Epic já estão aqui");
    });
  const chosen = drafts.filter((draft) => !draft.skip);
  const save = () =>
    run(async () => {
      const { snapshot, failed } = await api.add(chosen);
      onSnapshot(snapshot);
      onDrafts(failed);
      const saved = chosen.length - failed.length;
      if (failed.length === 0 && !scan) {
        onCategory(chosen[0].category);
        onTab("apps");
      }
      if (saved > 0) say(saved === 1 ? "1 app guardado" : `${saved} apps guardados`);
    });
  const search = () =>
    run(async () => {
      const found = await api.desktopScan();
      onScan(found);
      if (found.shortcuts.length) await onPaths(found.shortcuts);
    });

  if (scan && !drafts.length && !busy) return <HideOffer {...props} scan={scan} />;

  return (
    <section className="register">
      {(scan || fromStores) && drafts.length > 0 ? (
        <div>
          <h2>
            Achei {drafts.length} {fromStores ? "instalado" : "atalho"}
            {drafts.length > 1 && "s"} {drafts.length > 1 ? "novos" : "novo"}
            {fromStores && " na Steam e na Epic"}
          </h2>
          <p className="hint">
            Desmarque o que não quer e confira a categoria.{!fromStores && " Os originais continuam onde estão."}
          </p>
        </div>
      ) : (
        <div className={hungry ? "drop hungry" : "drop"}>
          <Face mood={hungry ? "hungry" : "idle"} size={drafts.length ? 64 : 120} />
          <div>
            <h2>{hungry ? "Pode soltar" : "Solte os atalhos aqui"}</h2>
            <p>Vale atalho da área de trabalho ou programa (.exe). O original continua onde está.</p>
            <div className="actions">
              <button
                className={drafts.length ? "quiet" : "main"}
                disabled={busy}
                onClick={() =>
                  run(async () => {
                    const paths = await api.pick();
                    if (paths.length) await onPaths(paths);
                  })
                }
              >
                <Icon name="file" size={18} /> Procurar no computador
              </button>
              {drafts.length === 0 && (
                <button className="quiet" disabled={busy} onClick={search}>
                  <Icon name="desktop" size={18} /> Trazer da área de trabalho
                </button>
              )}
              {drafts.length === 0 && (
                <button className="quiet" disabled={busy} onClick={findGames}>
                  <Icon name="jogos" size={18} /> Encontrar jogos
                </button>
              )}
            </div>
          </div>
        </div>
      )}
      {drafts.length > 0 && (
        <>
          <ul className="rows">
            {drafts.map((draft) => (
              <li key={draft.path} className={draft.skip ? "skipped" : undefined}>
                <input
                  type="checkbox"
                  checked={!draft.skip}
                  aria-label={`Guardar ${draft.name}`}
                  onChange={(event) => edit(draft.path, { skip: !event.target.checked })}
                />
                <span className="open">
                  <AppIcon {...draft} />
                </span>
                <input
                  value={draft.name}
                  maxLength={60}
                  aria-label={`Nome de ${draft.name}`}
                  onChange={(event) => edit(draft.path, { name: event.target.value })}
                />
                {draft.error && <small className="error">{draft.error}</small>}
                <CategorySelect
                  categories={categories}
                  value={draft.category}
                  label={`Categoria de ${draft.name}`}
                  onChange={(category) => edit(draft.path, { category })}
                />
              </li>
            ))}
          </ul>
          <footer>
            <button
              className="quiet"
              disabled={busy}
              onClick={() => {
                onDrafts([]);
                onScan(undefined);
                setFromStores(false);
              }}
            >
              Cancelar
            </button>
            <button className="main" disabled={busy || !chosen.length} onClick={save}>
              {chosen.length === 1 ? "Guardar 1 app" : `Guardar ${chosen.length} apps`}
            </button>
          </footer>
        </>
      )}
    </section>
  );
}

const count = (total: number, one: string, many: string) => (total ? [`${total} ${total === 1 ? one : many}`] : []);

/** Último passo da importação. Só esconde se a pessoa pedir. */
function HideOffer({ scan, onScan, onTab, settings, onIconsHidden, say }: Props & { scan: DesktopScan }) {
  const leave = () => {
    onScan(undefined);
    onTab("apps");
  };
  const others = [...count(scan.folders, "pasta", "pastas"), ...count(scan.files, "arquivo", "arquivos"), "a Lixeira"];
  const hidden = settings?.iconsHidden;
  return (
    <section className="register">
      <div className="drop offer">
        <Face mood="happy" size={120} />
        <div>
          <h2>{hidden ? "Sua área de trabalho já está limpa" : "Esconder os ícones da área de trabalho?"}</h2>
          <p>
            {hidden
              ? "Os ícones estão escondidos. Para trazer tudo de volta, use a aba Ajustes."
              : `O Windows esconde tudo junto: ${new Intl.ListFormat("pt-BR").format(others)} também ${others.length > 1 ? "somem" : "some"} da tela. Nada é apagado, e você traz tudo de volta em Ajustes.`}
          </p>
          <div className="actions">
            {hidden ? (
              <button className="main" onClick={leave}>
                Ver meus apps
              </button>
            ) : (
              <>
                <button
                  className="main"
                  onClick={async () => {
                    await onIconsHidden(true);
                    say("Para trazer os ícones de volta, use a aba Ajustes");
                    leave();
                  }}
                >
                  Esconder ícones
                </button>
                <button className="quiet" onClick={leave}>
                  Agora não
                </button>
              </>
            )}
          </div>
        </div>
      </div>
    </section>
  );
}

function BackupRow({ items, onRestored, say }: Props) {
  const [asking, setAsking] = useState(false);
  const [busy, setBusy] = useState(false);
  async function run(task: () => Promise<void>) {
    setBusy(true);
    await task().catch(say);
    setBusy(false);
  }
  const save = () =>
    run(async () => {
      const today = new Date().toLocaleDateString("sv-SE");
      if (await api.saveBackup(`IconApp ${today}.json`)) say("Cópia salva");
    });
  const restore = () =>
    run(async () => {
      const snapshot = await api.restoreBackup();
      setAsking(false);
      if (!snapshot) return;
      onRestored(snapshot);
      say(`Cópia restaurada: ${snapshot.items.length} apps`);
    });
  return (
    <div className="row">
      <b>{asking ? "Trocar tudo pela cópia?" : "Cópia de segurança"}</b>
      <small>
        {asking
          ? `Seus ${items.length} apps e ajustes atuais serão trocados`
          : "Guarda apps, categorias, cores e ajustes em um arquivo"}
      </small>
      <div className="actions">
        {asking ? (
          <>
            <button className="main" disabled={busy} onClick={restore}>
              Escolher arquivo
            </button>
            <button className="quiet" disabled={busy} onClick={() => setAsking(false)}>
              Cancelar
            </button>
          </>
        ) : (
          <>
            <button className="quiet" disabled={busy} onClick={save}>
              Salvar
            </button>
            <button className="quiet" disabled={busy} onClick={() => setAsking(true)}>
              Restaurar
            </button>
          </>
        )}
      </div>
    </div>
  );
}

function ColorEditor({ categories, colors, onColors }: Props) {
  const [part, setPart] = useState("rosto");
  const parts = [{ id: "rosto", name: "Personagem" }, ...categories];
  const value = colors[part];
  // Categorias criadas por você não têm cor original; a delas não muda.
  const defaults = fullColors(categories.filter(({ id }) => id in DEFAULT_COLORS), {});
  const rgb = toRgb(value);
  const set = (hex: string) => onColors({ ...colors, [part]: hex.toUpperCase() });

  return (
    <section className="colors">
      <div className="preview">
        <Face mood="idle" size={150} />
        <div className="parts">
          {parts.map(({ id, name }) => (
            <button key={id} aria-pressed={part === id} onClick={() => setPart(id)}>
              <i style={{ background: colors[id] }} />
              {name}
            </button>
          ))}
        </div>
      </div>
      <div className="sliders">
        <h2>{parts.find(({ id }) => id === part)?.name}</h2>
        <Swatches value={value} onChange={set} />
        {(["R", "G", "B"] as const).map((channel, index) => {
          const at = (v: number) => toHex(rgb.map((old, i) => (i === index ? v : old)));
          return (
            <label key={channel}>
              <b>{channel}</b>
              <input
                type="range"
                min={0}
                max={255}
                value={rgb[index]}
                style={{ background: `linear-gradient(90deg, ${at(0)}, ${at(255)})` }}
                onChange={(event) => set(at(Number(event.target.value)))}
              />
              <output>{rgb[index]}</output>
            </label>
          );
        })}
        <label>
          <b>Código</b>
          <input
            key={value}
            className="code"
            defaultValue={value}
            maxLength={7}
            spellCheck={false}
            onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
            onBlur={(event) => {
              const hex = event.currentTarget.value.trim();
              if (/^#[0-9a-f]{6}$/i.test(hex)) set(hex);
              else event.currentTarget.value = value;
            }}
          />
        </label>
        <p className={contrast(value, BLACK) < 3 ? "error" : "hint"}>
          {contrast(value, BLACK) < 3
            ? "Cor escura demais: vai sumir no fundo preto"
            : "As cores são salvas sozinhas"}
        </p>
        <button className="quiet" onClick={() => onColors({ ...colors, ...defaults })}>
          Voltar às cores originais
        </button>
      </div>
    </section>
  );
}

const SIDES: [Side, string][] = [
  ["left", "Esquerda"],
  ["center", "Centro"],
  ["right", "Direita"],
];

function Preferences(props: Props) {
  const { suggestions, onSuggestions, steamHours, onSteamHours, settings, sort, onSort, onPlace, onAutostart, onIconsHidden, still, onStill, pinned, onPinned, shortcut } = props;
  if (!settings) return <section className="preferences" />;
  const { side, monitor, monitors, autostart, iconsHidden } = settings;
  const missing = monitor !== null && !monitors.some(({ id }) => id === monitor);
  return (
    <section className="preferences">
      <div className="row">
        <b>Posição no topo da tela</b>
        <small>Onde a pílula aparece</small>
        <div className="segments" role="group" aria-label="Posição no topo da tela">
          {SIDES.map(([id, name]) => (
            <button key={id} aria-pressed={side === id} onClick={() => onPlace(id, monitor)}>
              {name}
            </button>
          ))}
        </div>
      </div>
      <div className="row">
        <b>Monitor</b>
        <small>Se ele for desligado, a pílula vai para o principal</small>
        <select
          aria-label="Monitor"
          value={monitor ?? ""}
          onChange={(event) => onPlace(side, event.target.value || null)}
        >
          <option value="">Principal</option>
          {monitors.map(({ id, label }) => (
            <option key={id} value={id}>
              {label}
            </option>
          ))}
          {missing && <option value={monitor}>Desconectado</option>}
        </select>
      </div>
      <Switch
        on={!pinned}
        onChange={(on) => onPinned(!on)}
        name="Esconder sem uso"
        hint={`Volta com o mouse no topo da tela${shortcut ? ` ou ${shortcut}` : ""}`}
      />
      <Switch
        on={autostart}
        onChange={onAutostart}
        name="Iniciar com o Windows"
        hint="Abre sozinho quando você liga o PC"
      />
      <Switch
        on={!still}
        onChange={(on) => onStill(!on)}
        name="Animações"
        hint="Valem mesmo com os efeitos do Windows desligados"
      />
      <div className="row">
        <b>Ordem da coluna</b>
        <small>Favoritos vêm primeiro</small>
        <div className="segments" role="group" aria-label="Ordem da coluna">
          <button aria-pressed={sort === "mostUsed"} onClick={() => onSort("mostUsed")}>
            Mais usados
          </button>
          <button aria-pressed={sort === "recent"} onClick={() => onSort("recent")}>
            Últimos abertos
          </button>
        </div>
      </div>
      <Switch
        on={suggestions}
        onChange={onSuggestions}
        name="Sugestões do personagem"
        hint="Ele lembra o que você abre em cada horário e sugere num balão. Só olha o IconApp. Some em tela cheia"
      />
      <Switch
        on={steamHours}
        onChange={onSteamHours}
        name="Usar as horas jogadas na Steam"
        hint="Lê o seu perfil da Steam neste PC para pôr os mais jogados primeiro. Nada sai do computador"
      />
      <Switch
        on={iconsHidden}
        onChange={onIconsHidden}
        name="Esconder ícones da área de trabalho"
        hint="Some tudo da tela, inclusive a Lixeira. Nada é apagado"
      />
      <TranslationRows say={props.say} />
      <BackupRow {...props} />
    </section>
  );
}

function Switch(props: { on: boolean; onChange: (on: boolean) => void; name: string; hint: string }) {
  return (
    <button className="row switch" role="switch" aria-checked={props.on} onClick={() => props.onChange(!props.on)}>
      <b>{props.name}</b>
      <small>{props.hint}</small>
      <i />
    </button>
  );
}
