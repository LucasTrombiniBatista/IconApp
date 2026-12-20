import { useEffect, useRef, useState, type CSSProperties } from "react";
import { AppIcon, Icon, ICON_CHOICES } from "./art";
import type { Props } from "./Panel";
import {
  api,
  FAVORITES,
  homes,
  inCategory,
  MAX_ON_PILL,
  search,
  SWATCHES,
  usageText,
  type Category,
  type CategoryId,
  type Item,
  type Snapshot,
} from "./model";

const NEW_FOLDER = "+";
/** Os ids de categoria não têm barra; o que vem depois dela é a pasta. */
const placeOf = (category: CategoryId, folder: string | null) => (folder ? `${category}/${folder}` : category);

const byName = (a: string, b: string) => a.localeCompare(b, "pt-BR");
const foldersOf = (items: Item[], category: CategoryId) =>
  [...new Set(items.flatMap((item) => (item.category === category && item.folder ? [item.folder] : [])))].sort(byName);

function unused(name: string, taken: string[]) {
  let number = 1;
  let next = name;
  while (taken.some((other) => other.toLowerCase() === next.toLowerCase())) next = `${name} ${++number}`;
  return next;
}

export function Apps(props: Props) {
  const { items, categories, category, onCategory, onOpen, onLaunch, onSnapshot, onTab, say, open } = props;
  const gone = items.filter((item) => item.gone);
  const [wantGone, setWantGone] = useState(false);
  const [query, setQuery] = useState("");
  const [closed, setClosed] = useState<string[]>([]);
  const [fresh, setFresh] = useState<string>();
  const searchBox = useRef<HTMLInputElement>(null);
  useEffect(() => {
    // Abrir o painel e já sair digitando.
    if (open) searchBox.current?.focus();
  }, [open]);

  const searching = query.trim() !== "";
  const showGone = !searching && wantGone && gone.length > 0;
  const found = searching ? search(items, query) : [];
  const list = searching
    ? found
    : (showGone ? gone : items.filter((item) => inCategory(item, category))).sort((a, b) => byName(a.name, b.name));
  const grouped = !searching && !showGone && category !== FAVORITES;
  const folders = grouped ? foldersOf(list, category) : [];
  const change = (request: Promise<Snapshot>) => request.then(onSnapshot).catch(say);

  function move(item: Item, place: string) {
    if (place === NEW_FOLDER) {
      const folder = unused("Nova pasta", foldersOf(items, item.category));
      setFresh(placeOf(item.category, folder));
      return change(api.update({ ...item, folder }));
    }
    const [next, ...folder] = place.split("/");
    return change(api.update({ ...item, category: next, folder: folder.join("/") || null }));
  }

  const row = (item: Item) => (
    <li key={item.id}>
      <button className="open" disabled={item.gone} onClick={() => onOpen(item.id)} title={`Abrir ${item.name}`}>
        <AppIcon {...item} />
      </button>
      <input
        key={item.name}
        defaultValue={item.name}
        aria-label={`Nome de ${item.name}`}
        maxLength={60}
        onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
        onBlur={(event) => {
          const next = event.currentTarget.value.trim();
          if (!next) event.currentTarget.value = item.name;
          else if (next !== item.name) void change(api.update({ ...item, name: next }));
        }}
      />
      <small title={usageText(item)[1]}>{usageText(item)[0]}</small>
      <button
        className="plain star"
        aria-pressed={item.favorite}
        aria-label={`Favorito: ${item.name}`}
        title={item.favorite ? "Tirar dos favoritos" : "Favoritar: vem primeiro na coluna"}
        onClick={() => change(api.update({ ...item, favorite: !item.favorite }))}
      >
        <Icon name="favoritos" size={18} filled={item.favorite} />
      </button>
      <select
        aria-label={`Onde fica ${item.name}`}
        value={placeOf(item.category, item.folder)}
        onChange={(event) => void move(item, event.target.value)}
      >
        {homes(categories).flatMap(({ id, name }) => [
          <option key={id} value={id}>
            {name}
          </option>,
          ...foldersOf(items, id).map((folder) => (
            <option key={placeOf(id, folder)} value={placeOf(id, folder)}>
              {name} › {folder}
            </option>
          )),
        ])}
        {!searching && !showGone && grouped && <option value={NEW_FOLDER}>Nova pasta…</option>}
      </select>
      <button
        className="plain"
        aria-label={item.gone ? `Esquecer ${item.name}` : `Remover ${item.name} da pílula`}
        title={item.gone ? "Esquecer de vez" : "Remover da pílula (não desinstala)"}
        onClick={() => change(api.remove(item.id))}
      >
        <Icon name="close" size={18} />
      </button>
    </li>
  );

  const folderRow = (folder: string) => {
    const place = placeOf(category, folder);
    const inside = list.filter((item) => item.folder === folder);
    const isClosed = closed.includes(place);
    return (
      <li key={place} className="folder">
        <div>
          <button
            className="plain"
            aria-expanded={!isClosed}
            aria-label={`Pasta ${folder}`}
            onClick={() => setClosed(isClosed ? closed.filter((other) => other !== place) : [...closed, place])}
          >
            <Icon name="more" size={18} />
          </button>
          <input
            defaultValue={folder}
            aria-label={`Nome da pasta ${folder}`}
            maxLength={30}
            autoFocus={fresh === place}
            onFocus={(event) => fresh === place && event.currentTarget.select()}
            onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
            onBlur={(event) => {
              const next = event.currentTarget.value.trim();
              setFresh(undefined);
              if (!next) event.currentTarget.value = folder;
              else if (next !== folder) void change(api.renameFolder(category, folder, next));
            }}
          />
          <small>{inside.length === 1 ? "1 app" : `${inside.length} apps`}</small>
          <button
            className="plain"
            aria-label={`Desfazer a pasta ${folder}`}
            title="Desfazer a pasta (os apps continuam aqui)"
            onClick={() => change(api.renameFolder(category, folder, ""))}
          >
            <Icon name="close" size={18} />
          </button>
        </div>
        {!isClosed && <ul>{inside.map(row)}</ul>}
      </li>
    );
  };

  // Favoritos fica sempre em cima, para ser fácil de achar.
  const aside = [...categories].sort((a, b) => Number(b.id === FAVORITES) - Number(a.id === FAVORITES));

  return (
    <section className="apps">
      <aside>
        {aside.map(({ id, name, icon }) => (
          <button
            key={id}
            style={{ color: `var(--${id})` }}
            aria-pressed={!searching && !showGone && category === id}
            onClick={() => {
              setWantGone(false);
              setQuery("");
              onCategory(id);
            }}
          >
            <Icon name={icon} size={20} />
            <span>{name}</span>
            <small>{items.filter((item) => inCategory(item, id)).length}</small>
          </button>
        ))}
        <button className="gone" title="Abrir a pasta Área de Trabalho" onClick={() => void api.openPlace("desktop").catch(say)}>
          <Icon name="desktop" size={20} />
          <span>Área de trabalho</span>
        </button>
        {gone.length > 0 && (
          <button
            className="gone"
            aria-pressed={showGone}
            onClick={() => {
              setQuery("");
              setWantGone(true);
            }}
          >
            <Icon name="gone" size={20} />
            <span>Desinstalados</span>
            <small>{gone.length}</small>
          </button>
        )}
      </aside>
      <div className="content">
        <label className="search">
          <Icon name="search" size={18} />
          <input
            ref={searchBox}
            value={query}
            placeholder="Buscar em todos os apps"
            aria-label="Buscar em todos os apps"
            spellCheck={false}
            onChange={(event) => setQuery(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === "Enter" && found[0]) {
                setQuery("");
                onLaunch(found[0].id);
              }
              if (event.key === "Escape" && query) {
                event.stopPropagation();
                setQuery("");
              }
            }}
          />
          {found.length > 0 && <small>Enter abre o primeiro</small>}
        </label>
        {showGone && (
          <p className="hint">Saíram da pílula porque não estão mais no PC. Se você reinstalar, voltam sozinhos.</p>
        )}
        {list.length > 0 ? (
          <ul className="rows">
            {list.filter((item) => !grouped || !item.folder).map(row)}
            {folders.map(folderRow)}
          </ul>
        ) : searching ? (
          <div className="empty">
            <p>Nenhum app com “{query.trim()}”.</p>
          </div>
        ) : category === FAVORITES ? (
          <div className="empty">
            <p>Clique na estrela de um app para ele aparecer aqui.</p>
          </div>
        ) : (
          <div className="empty">
            <p>Nada em {categories.find(({ id }) => id === category)?.name} ainda.</p>
            <button className="main" onClick={() => onTab("cadastrar")}>
              Cadastrar um app
            </button>
          </div>
        )}
      </div>
    </section>
  );
}

export function Categories({ categories, items, colors, onColors, onSnapshot, say }: Props) {
  /** Linha aberta para trocar ícone e cor. */
  const [editing, setEditing] = useState<CategoryId>();
  const [deleting, setDeleting] = useState<CategoryId>();
  const [fresh, setFresh] = useState<CategoryId>();
  const freshField = useRef<HTMLInputElement>(null);
  const editingRow = useRef<HTMLLIElement>(null);
  useEffect(() => freshField.current?.select(), [fresh]);
  useEffect(() => {
    // As opções abrem embaixo da linha, que pode estar no fim da lista.
    if (editing) editingRow.current?.scrollIntoView({ block: "nearest" });
  }, [editing]);

  async function save(next: Category[]) {
    try {
      onSnapshot(await api.setCategories(next));
      return true;
    } catch (error) {
      say(error);
      return false;
    }
  }
  const edit = (id: CategoryId, change: Partial<Category>) =>
    save(categories.map((c) => (c.id === id ? { ...c, ...change } : c)));

  async function create() {
    const id = `c${Date.now().toString(36)}`;
    const name = unused("Nova categoria", categories.map((c) => c.name));
    const used = Object.values(colors);
    const free = SWATCHES.find(([, hex]) => !used.includes(hex)) ?? SWATCHES[categories.length % SWATCHES.length];
    const onPill = categories.filter((c) => c.onPill).length < MAX_ON_PILL;
    if (await save([...categories, { id, name, icon: "coracao", onPill }])) {
      onColors({ ...colors, [id]: free[1] });
      setFresh(id);
      setEditing(id);
    }
  }

  function shift(index: number, by: number) {
    const next = [...categories];
    [next[index], next[index + by]] = [next[index + by], next[index]];
    void save(next);
  }

  const row = (category: Category, index: number) => {
    const { id, name, icon } = category;
    const count = items.filter((item) => inCategory(item, id)).length;
    // Inclui os desinstalados, que também mudam de categoria.
    const moving = items.filter((item) => item.category === id).length;
    const heir = homes(categories).find((other) => other.id !== id);
    const remove = () => {
      setDeleting(undefined);
      void save(categories.filter((other) => other.id !== id));
    };
    return (
      <li key={id} ref={editing === id ? editingRow : undefined}>
        <span className="order">
          <button aria-label={`Subir ${name}`} disabled={index === 0} onClick={() => shift(index, -1)}>
            <Icon name="up" size={16} />
          </button>
          <button
            aria-label={`Descer ${name}`}
            disabled={index === categories.length - 1}
            onClick={() => shift(index, 1)}
          >
            <Icon name="more" size={16} />
          </button>
        </span>
        <button
          className="category"
          style={{ "--c": `var(--${id})` } as CSSProperties}
          aria-label={`Ícone e cor de ${name}`}
          title="Trocar ícone e cor"
          aria-expanded={editing === id}
          onClick={() => setEditing(editing === id ? undefined : id)}
        >
          <Icon name={icon} />
        </button>
        <input
          key={name}
          ref={fresh === id ? freshField : undefined}
          defaultValue={name}
          aria-label={`Nome de ${name}`}
          maxLength={24}
          onKeyDown={(event) => event.key === "Enter" && event.currentTarget.blur()}
          onBlur={async (event) => {
            const field = event.currentTarget;
            const next = field.value.trim();
            setFresh(undefined);
            if (next === name) return;
            if (!next || !(await edit(id, { name: next }))) field.value = name;
          }}
        />
        {deleting === id ? (
          <>
            <small>{`${moving === 1 ? "1 app vai" : `${moving} apps vão`} para ${heir?.name}`}</small>
            <button className="quiet" onClick={remove}>
              Apagar
            </button>
            <button className="quiet" onClick={() => setDeleting(undefined)}>
              Cancelar
            </button>
          </>
        ) : (
          <>
            <small>{count === 1 ? "1 app" : `${count} apps`}</small>
            <button
              className="switch small"
              role="switch"
              aria-checked={category.onPill}
              aria-label={`${name} na pílula`}
              onClick={() => edit(id, { onPill: !category.onPill })}
            >
              Na pílula
              <i />
            </button>
            <button
              className="plain"
              aria-label={`Apagar ${name}`}
              title="Apagar categoria"
              style={{ visibility: id === FAVORITES || !heir ? "hidden" : undefined }}
              onClick={() => (moving ? setDeleting(id) : remove())}
            >
              <Icon name="close" size={18} />
            </button>
          </>
        )}
        {editing === id && (
          <div className="looks" style={{ "--c": `var(--${id})` } as CSSProperties}>
            {ICON_CHOICES.map((choice) => (
              <button
                key={choice}
                className="category"
                aria-label={`Ícone ${choice}`}
                aria-pressed={choice === icon}
                onClick={() => edit(id, { icon: choice })}
              >
                <Icon name={choice} size={18} />
              </button>
            ))}
            <Swatches value={colors[id]} onChange={(hex) => onColors({ ...colors, [id]: hex })} />
          </div>
        )}
      </li>
    );
  };

  return (
    <section className="categories">
      <div className="top">
        <p className="hint">Até {MAX_ON_PILL} aparecem na pílula, nesta ordem. As outras ficam no painel.</p>
        <button className="main" onClick={create}>
          Nova categoria
        </button>
      </div>
      <ul className="rows">{categories.map(row)}</ul>
    </section>
  );
}

export function Swatches(props: { value: string; onChange: (hex: string) => void }) {
  return (
    <div className="swatches">
      {SWATCHES.map(([name, hex]) => (
        <button
          key={hex}
          title={name}
          aria-label={name}
          aria-pressed={hex === props.value}
          style={{ background: hex }}
          onClick={() => props.onChange(hex)}
        />
      ))}
    </div>
  );
}
