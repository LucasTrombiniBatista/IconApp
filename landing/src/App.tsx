import { useEffect, useRef, useState, type CSSProperties } from "react";
import { DOWNLOAD_URL, REPO_URL, TEXTS, type Lang } from "./texts";

const COLORS = ["#3B82F6", "#22C55E", "#F59E0B", "#A855F7", "#EC4899"];
const ICONS = ["📁", "📝", "🎵", "🎨", "🌐"];

function startLang(): Lang {
  const saved = localStorage.getItem("lang");
  if (saved === "pt" || saved === "en") return saved;
  return navigator.language.toLowerCase().startsWith("pt") ? "pt" : "en";
}

/** Faz os elementos com .reveal aparecerem quando entram na tela. */
function useReveal() {
  useEffect(() => {
    const seen = new IntersectionObserver(
      (entries) => entries.forEach((e) => e.isIntersecting && (e.target.classList.add("shown"), seen.unobserve(e.target))),
      { threshold: 0.15 },
    );
    document.querySelectorAll(".reveal").forEach((el) => seen.observe(el));
    return () => seen.disconnect();
  }, []);
}

function Pill({ search }: { search: string }) {
  const [open, setOpen] = useState<number | null>(null);
  useEffect(() => {
    // Abre uma categoria por vez, sozinha, até a pessoa passar o mouse.
    let i = 0;
    const timer = setInterval(() => setOpen((o) => (o === null ? (i++ % COLORS.length) : null)), 1600);
    return () => clearInterval(timer);
  }, []);
  return (
    <div className="pill-stage">
      <div className="pill">
        <div className="face"><i /><i /></div>
        {COLORS.map((c, k) => (
          <button key={c} className={`dot ${open === k ? "on" : ""}`} style={{ "--c": c } as CSSProperties} onMouseEnter={() => setOpen(k)} aria-label={`categoria ${k + 1}`}>
            {open === k && (
              <span className="column" style={{ borderColor: c }}>
                {ICONS.map((icon, n) => <span key={n} style={{ animationDelay: `${n * 60}ms` }}>{icon}</span>)}
              </span>
            )}
          </button>
        ))}
        <span className="search">{search}</span>
      </div>
    </div>
  );
}

function Compare({ label }: { label: string }) {
  const [x, setX] = useState(50);
  const box = useRef<HTMLDivElement>(null);
  const move = (clientX: number) => {
    const r = box.current!.getBoundingClientRect();
    setX(Math.min(100, Math.max(0, ((clientX - r.left) / r.width) * 100)));
  };
  const content = (title: string, text: string) => (
    <div className="sheet"><h4>{title}</h4><p>{text}</p><p className="muted">Recent files · Your subscription will renew next month.</p></div>
  );
  return (
    <div
      className="compare reveal"
      ref={box}
      onPointerMove={(e) => e.buttons && move(e.clientX)}
      onPointerDown={(e) => move(e.clientX)}
    >
      {content("Getting started", "Install the package and run the setup wizard to configure your workspace.")}
      <div className="translated" style={{ clipPath: `inset(0 0 0 ${x}%)` }}>
        <div className="sheet"><h4>Começando</h4><p>Instale o pacote e execute o assistente de configuração para configurar o workspace.</p><p className="muted">Arquivos recentes · Sua assinatura será renovada no próximo mês.</p></div>
      </div>
      <div className="handle" style={{ left: `${x}%` }}><span>↔</span></div>
      <small className="drag">{label}</small>
    </div>
  );
}

export default function App() {
  const [lang, setLang] = useState<Lang>(startLang);
  const t = TEXTS[lang];
  useReveal();
  useEffect(() => {
    localStorage.setItem("lang", lang);
    document.documentElement.lang = lang === "pt" ? "pt-BR" : "en";
  }, [lang]);

  return (
    <>
      <nav className="nav">
        <a className="brand" href="#top"><span className="mini" />IconApp</a>
        <div className="links">
          <a href="#funcoes">{t.nav[0]}</a>
          <a href="#traduzir">{t.nav[1]}</a>
          <a href="#privacidade">{t.nav[2]}</a>
          <button className="lang" onClick={() => setLang(lang === "pt" ? "en" : "pt")}>{lang === "pt" ? "PT · en" : "pt · EN"}</button>
          <a className="btn small" href={DOWNLOAD_URL}>{t.download}</a>
        </div>
      </nav>

      <header id="top" className="hero">
        <span className="badge rise">{t.badge}</span>
        <h1 className="rise" style={{ animationDelay: "80ms" }}>{t.title[0]}<br />{t.title[1]}</h1>
        <p className="lead rise" style={{ animationDelay: "160ms" }}>{t.lead}</p>
        <div className="ctas rise" style={{ animationDelay: "240ms" }}>
          <a className="btn" href={DOWNLOAD_URL}>{t.cta}</a>
          <a className="btn ghost" href="#video">{t.see}</a>
        </div>
        <small className="meta rise" style={{ animationDelay: "300ms" }}>{t.meta}</small>
        <Pill search={t.search} />
      </header>

      <section id="video" className="video reveal">
        <video src="/media/iconapp-demo.mp4" autoPlay muted loop playsInline poster="/media/demo.gif" />
      </section>

      <section id="funcoes" className="features">
        <h2 className="reveal">{t.featuresTitle}</h2>
        <div className="grid">
          {t.features.map(([title, text], i) => (
            <article key={title} className="card reveal" style={{ transitionDelay: `${(i % 3) * 90}ms`, "--c": [...COLORS, "#DC143C"][i] } as CSSProperties}>
              <i />
              <h3>{title}</h3>
              <p>{text}</p>
            </article>
          ))}
        </div>
      </section>

      <section id="traduzir" className="translate">
        <div className="reveal">
          <span className="key">{t.translateKey}</span>
          <h2>{t.translateTitle[0]}<br />{t.translateTitle[1]}</h2>
          <p>{t.translateText}</p>
        </div>
        <Compare label={t.drag} />
      </section>

      <section id="privacidade" className="privacy">
        {t.privacy.map((p, i) => (
          <div key={p} className="reveal" style={{ transitionDelay: `${i * 90}ms` }}>{["🔒", "👆", "📴"][i]} {p}</div>
        ))}
      </section>

      <section className="final">
        <h2 className="reveal">{t.finalTitle}</h2>
        <a className="btn dark reveal" href={DOWNLOAD_URL}>{t.finalButton}</a>
        <small className="reveal">{t.finalMeta}</small>
      </section>

      <footer>
        <span>© 2026 IconApp · {t.footer}</span>
        <span><a href={REPO_URL}>GitHub</a> · <a href="#privacidade">{t.nav[2]}</a></span>
      </footer>
    </>
  );
}
