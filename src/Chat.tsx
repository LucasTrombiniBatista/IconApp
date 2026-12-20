import { useEffect, useRef, useState } from "react";
import { Face } from "./art";
import {
  api,
  MODES,
  type AiAction,
  type AiCall,
  type AiProvider,
  type AiStatus,
  type AiTurn,
  type McpServer,
  type ModeId,
  type Snapshot,
} from "./model";

const PROVIDERS: { id: AiProvider; name: string; where: string }[] = [
  { id: "claude", name: "Claude", where: "console.anthropic.com" },
  { id: "openai", name: "OpenAI", where: "platform.openai.com" },
  { id: "opencode", name: "OpenCode Go", where: "opencode.ai, no Console" },
];

type Message = AiTurn & {
  actions?: AiAction[];
  call?: AiCall | null;
  pending?: string[];
  /** O que a pessoa decidiu sobre a ferramenta. */
  answered?: "permitida" | "recusada";
};

/** A conversa fica guardada enquanto o app estiver aberto, mesmo trocando de aba. */
let kept: Message[] = [];

const clock = () =>
  new Date().toLocaleString("pt-BR", { weekday: "long", hour: "2-digit", minute: "2-digit" });

const names = (list: string[]) =>
  list.length < 2 ? list.join("") : `${list.slice(0, -1).join(", ")} e ${list[list.length - 1]}`;

const turns = (messages: Message[]): AiTurn[] =>
  messages.map(({ role, text, image, raw, results }) => ({ role, text, image, raw, results }));

export function Chat(props: {
  onOpen: (id: string) => void;
  onMode: (mode: ModeId | null) => void;
  onSnapshot: (snapshot: Snapshot) => void;
  say: (value: unknown) => void;
}) {
  const [status, setStatus] = useState<AiStatus>();
  const [setup, setSetup] = useState(false);
  const [messages, setMessages] = useState<Message[]>(kept);
  const [draft, setDraft] = useState("");
  const [waiting, setWaiting] = useState(false);
  const [shot, setShot] = useState<string>();
  const [image, setImage] = useState<string>();
  const [done, setDone] = useState<string[]>([]);
  const list = useRef<HTMLOListElement>(null);

  const reload = () => api.aiStatus().then(setStatus).catch(props.say);
  useEffect(() => void reload(), []);
  useEffect(() => {
    kept = messages;
    list.current?.scrollTo({ top: list.current.scrollHeight });
  }, [messages, shot]);

  if (!status) return null;
  const ready = status.provider && status.hasKey && status.model;
  if (!ready || setup)
    return (
      <Setup
        status={status}
        say={props.say}
        onDone={() => {
          setSetup(false);
          api
            .aiStatus()
            .then((next) => {
              // Outro serviço não entende a conversa guardada do anterior.
              if (next.provider !== status.provider) setMessages([]);
              setStatus(next);
            })
            .catch(props.say);
        }}
        canClose={!!ready}
      />
    );

  /** Manda a conversa e acrescenta a resposta; se der erro, volta ao que era. */
  const ask = async (next: Message[], undo: () => void) => {
    setMessages(next);
    setWaiting(true);
    try {
      const reply = await api.aiChat(turns(next), clock());
      setMessages([
        ...next,
        { role: "assistant", text: reply.text, actions: reply.actions, call: reply.call, raw: reply.raw, pending: reply.pending },
      ]);
    } catch (error) {
      undo();
      props.say(error);
    } finally {
      setWaiting(false);
    }
  };

  const send = () => {
    const text = draft.trim();
    if ((!text && !image) || waiting) return;
    const before = messages;
    const sent = image;
    setDraft("");
    setImage(undefined);
    void ask([...messages, { role: "user", text, image: sent }], () => {
      setMessages(before);
      setDraft(text);
      setImage(sent);
    });
  };

  /** Responde à ferramenta: o resultado vai para todas as chamadas daquela resposta. */
  const answer = async (at: number, allow: boolean) => {
    const message = messages[at];
    if (!message.call || waiting) return;
    let result = "A pessoa não permitiu usar essa ferramenta.";
    if (allow) {
      setWaiting(true);
      try {
        result = await api.mcpCall(message.call.server, message.call.tool, message.call.input);
      } catch (error) {
        result = `A ferramenta falhou: ${String(error)}`;
      } finally {
        setWaiting(false);
      }
    }
    const marked = messages.map((m, i) => (i === at ? { ...m, answered: allow ? "permitida" : "recusada" } : m)) as Message[];
    const results = (message.pending ?? []).map((id) => ({
      id,
      text: id === message.call!.id ? result : "Mostrei um botão para a pessoa.",
    }));
    void ask([...marked, { role: "tool", text: "", results }], () => setMessages(marked));
  };

  const run = async (key: string, action: AiAction) => {
    try {
      if (action.kind === "open") props.onOpen(action.id);
      if (action.kind === "openMany") for (const id of action.ids) props.onOpen(id);
      if (action.kind === "mode") props.onMode(action.mode);
      if (action.kind === "link") await api.openLink(action.target);
      if (action.kind === "organize") {
        props.onSnapshot(await api.applyChanges(action.changes));
        setDone([...done, key]);
      }
    } catch (error) {
      props.say(error);
    }
  };

  const look = async () => {
    try {
      setShot(await api.lookScreen());
    } catch (error) {
      props.say(error);
    }
  };

  const provider = PROVIDERS.find(({ id }) => id === status.provider)!;
  return (
    <div className="content chat">
      <p className="hint">
        {provider.name} · {status.model} ·{" "}
        <button className="link" onClick={() => setSetup(true)}>
          Trocar
        </button>
        {messages.length > 0 && (
          <>
            {" · "}
            <button className="link" onClick={() => setMessages([])}>
              Nova conversa
            </button>
          </>
        )}
      </p>
      <ol className="messages" ref={list}>
        {messages.length === 0 && (
          <li className="empty">
            <Face mood="curious" size={56} />
            <span>Peça para abrir apps, organizar a pílula, preparar uma atividade ou olhar a sua tela.</span>
          </li>
        )}
        {messages.map((message, i) =>
          message.role === "tool" ? null : (
            <li key={i} className={message.role}>
              {message.image && <img className="thumb" src={`data:image/png;base64,${message.image}`} alt="Tela enviada" />}
              {message.text && <p>{message.text}</p>}
              {message.actions?.some((a) => a.kind === "organize") &&
                message.actions.map(
                  (action, j) =>
                    action.kind === "organize" && (
                      <ul key={j} className="changes">
                        {action.lines.map((line) => (
                          <li key={line}>{line}</li>
                        ))}
                      </ul>
                    ),
                )}
              {!!message.actions?.length && (
                <div className="actions">
                  {message.actions.map((action, j) => {
                    const key = `${i}-${j}`;
                    const label =
                      action.kind === "open"
                        ? `Abrir ${action.name}`
                        : action.kind === "openMany"
                          ? `Abrir ${names(action.names)}`
                          : action.kind === "link"
                            ? `Abrir ${action.label}`
                            : action.kind === "organize"
                              ? done.includes(key)
                                ? "Mudanças aplicadas"
                                : `Aplicar ${action.changes.length === 1 ? "a mudança" : `as ${action.changes.length} mudanças`}`
                              : action.mode
                                ? `Mudar para o modo ${MODES.find(({ id }) => id === action.mode)?.name}`
                                : "Voltar ao modo livre";
                    return (
                      <button
                        key={j}
                        className="quiet"
                        title={action.kind === "link" ? action.target : undefined}
                        disabled={done.includes(key)}
                        onClick={() => void run(key, action)}
                      >
                        {label}
                      </button>
                    );
                  })}
                </div>
              )}
              {message.call && (
                <div className="permission">
                  <small>Quer usar uma ferramenta</small>
                  <b>
                    {message.call.server} › {message.call.tool}
                  </b>
                  <code>{JSON.stringify(message.call.input)}</code>
                  {message.answered ? (
                    <small>Você {message.answered === "permitida" ? "permitiu" : "recusou"}.</small>
                  ) : (
                    <div className="actions">
                      <button className="main" disabled={waiting || i !== messages.length - 1} onClick={() => void answer(i, true)}>
                        Permitir
                      </button>
                      <button className="quiet" disabled={waiting || i !== messages.length - 1} onClick={() => void answer(i, false)}>
                        Recusar
                      </button>
                    </div>
                  )}
                </div>
              )}
            </li>
          ),
        )}
        {waiting && (
          <li className="assistant waiting">
            <p>Pensando…</p>
          </li>
        )}
        {shot && (
          <li className="shot">
            <b>Esta imagem vai junto com a próxima mensagem</b>
            <img src={`data:image/png;base64,${shot}`} alt="Prévia da tela" />
            <span className="hint">Confira se não tem nada que você não queira mandar ao serviço de IA.</span>
            <div className="actions">
              <button
                className="main"
                onClick={() => {
                  setImage(shot);
                  setShot(undefined);
                }}
              >
                Usar esta imagem
              </button>
              <button className="quiet" onClick={() => setShot(undefined)}>
                Descartar
              </button>
            </div>
          </li>
        )}
      </ol>
      <form
        className="write"
        onSubmit={(event) => {
          event.preventDefault();
          send();
        }}
      >
        <button type="button" className="quiet look" disabled={waiting} onClick={() => void look()}>
          {image ? "Tela anexada ✓" : "Olhar a tela"}
        </button>
        <input
          value={draft}
          maxLength={2000}
          placeholder="Escreva para o personagem"
          aria-label="Mensagem"
          onChange={(event) => setDraft(event.target.value)}
        />
        <button className="main" disabled={waiting || (!draft.trim() && !image)}>
          Enviar
        </button>
      </form>
    </div>
  );
}

/** Programas MCP que a conversa pode usar, sempre com permissão. */
function Servers(props: { say: (value: unknown) => void }) {
  const [servers, setServers] = useState<McpServer[]>([]);
  const [adding, setAdding] = useState(false);
  const [name, setName] = useState("");
  const [command, setCommand] = useState("");
  const [busy, setBusy] = useState(false);
  const reload = () => api.mcpServers().then(setServers).catch(props.say);
  useEffect(() => void reload(), []);

  const add = async () => {
    setBusy(true);
    try {
      const count = await api.mcpAdd(name, command);
      props.say(`Servidor conectado, com ${count} ${count === 1 ? "ferramenta" : "ferramentas"}`);
      setName("");
      setCommand("");
      setAdding(false);
      void reload();
    } catch (error) {
      props.say(error);
    } finally {
      setBusy(false);
    }
  };

  return (
    <section className="servers">
      <b>Ferramentas (MCP)</b>
      <p className="hint">
        Programas que dão mais ferramentas à IA, como agenda ou notas. Cada uso pede a sua permissão. Só adicione
        programas em que você confia: eles rodam no seu computador.
      </p>
      <ul>
        {servers.map((server) => (
          <li key={server.name}>
            <b>{server.name}</b>
            <code>{server.command}</code>
            <button
              className="link"
              onClick={() => api.mcpRemove(server.name).then(reload).catch(props.say)}
              aria-label={`Remover ${server.name}`}
            >
              Remover
            </button>
          </li>
        ))}
      </ul>
      {adding ? (
        <form
          className="add-server"
          onSubmit={(event) => {
            event.preventDefault();
            void add();
          }}
        >
          <input value={name} placeholder="Nome, como agenda" aria-label="Nome do servidor" onChange={(e) => setName(e.target.value)} />
          <input
            value={command}
            placeholder="Comando, como npx -y @exemplo/servidor"
            aria-label="Comando do servidor"
            onChange={(e) => setCommand(e.target.value)}
          />
          <button className="main" disabled={busy || !name.trim() || !command.trim()}>
            {busy ? "Conectando…" : "Adicionar"}
          </button>
        </form>
      ) : (
        <button className="quiet" onClick={() => setAdding(true)}>
          Adicionar servidor
        </button>
      )}
    </section>
  );
}

function Setup(props: { status: AiStatus; canClose: boolean; onDone: () => void; say: (value: unknown) => void }) {
  const [status, setStatus] = useState(props.status);
  const [provider, setProvider] = useState<AiProvider>(status.provider ?? "claude");
  const [key, setKey] = useState("");
  const [models, setModels] = useState<string[]>([]);
  const [model, setModel] = useState(status.model ?? "");
  const [busy, setBusy] = useState(false);
  const saved = status.provider === provider && status.hasKey;
  const info = PROVIDERS.find(({ id }) => id === provider)!;

  useEffect(() => {
    setModels([]);
    setModel(status.provider === provider ? (status.model ?? "") : "");
    if (saved) api.aiModels(provider).then(setModels).catch(props.say);
  }, [provider, saved]);

  const saveKey = async () => {
    setBusy(true);
    try {
      const found = await api.aiSaveKey(provider, key);
      setKey("");
      setModels(found);
      const next = await api.aiStatus();
      setStatus(next);
      setModel(next.model ?? "");
      if (next.model) props.onDone();
      else props.say("Chave guardada. Agora escolha o modelo");
    } catch (error) {
      props.say(error);
    } finally {
      setBusy(false);
    }
  };

  return (
    <div className="content setup">
      <Face mood="idle" size={88} />
      <div>
        <h2>Converse com o personagem</h2>
        <p className="hint">
          Escolha o serviço e cole a sua chave de API. Ela fica no cofre do Windows, fora do arquivo do app. Ele
          só conta à IA os nomes, as categorias e as pastas dos seus apps, o modo e a hora.
        </p>
        <div className="segmented" role="radiogroup" aria-label="Serviço">
          {PROVIDERS.map(({ id, name }) => (
            <button key={id} role="radio" aria-checked={provider === id} onClick={() => setProvider(id)}>
              {name}
            </button>
          ))}
        </div>
        <form
          className="key"
          onSubmit={(event) => {
            event.preventDefault();
            void saveKey();
          }}
        >
          <input
            type="password"
            value={key}
            autoComplete="off"
            placeholder={saved ? "Chave guardada. Cole outra para trocar" : "Chave de API"}
            aria-label="Chave de API"
            onChange={(event) => setKey(event.target.value)}
          />
          <button className="main" disabled={busy || !key.trim()}>
            {busy ? "Testando…" : "Guardar chave"}
          </button>
        </form>
        <p className="hint">Crie a chave em {info.where}. O uso é cobrado na sua conta do serviço.</p>
        {saved && (
          <>
            <label className="model">
              <b>Modelo</b>
              <select
                value={model}
                onChange={(event) => {
                  setModel(event.target.value);
                  api.aiChoose(provider, event.target.value).then(props.onDone).catch(props.say);
                }}
              >
                <option value="" disabled>
                  {models.length ? "Escolha um modelo" : "Carregando…"}
                </option>
                {models.map((id) => (
                  <option key={id}>{id}</option>
                ))}
              </select>
            </label>
            <Servers say={props.say} />
            <p className="actions">
              {props.canClose && (
                <button className="quiet" onClick={props.onDone}>
                  Voltar à conversa
                </button>
              )}
              <button
                className="quiet"
                onClick={() => api.aiForget(provider).then(props.onDone).catch(props.say)}
              >
                Apagar a chave
              </button>
            </p>
          </>
        )}
      </div>
    </div>
  );
}
