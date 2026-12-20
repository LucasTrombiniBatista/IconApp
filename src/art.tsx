export type Mood = "idle" | "curious" | "hungry" | "happy" | "idea";

const BODY: Record<Mood, string> = {
  idle: "M28 22H68A26 26 0 0 1 68 74H28A26 26 0 0 1 28 22Z",
  curious: "M28 20H68A28 28 0 0 1 68 76H28A28 28 0 0 1 28 20Z",
  hungry: "M36 12H60A36 36 0 0 1 60 84H36A36 36 0 0 1 36 12Z",
  happy: "M24 28H72A22 22 0 0 1 72 74H24A22 22 0 0 1 24 28Z",
  idea: "M28 22H68A26 26 0 0 1 68 74H28A26 26 0 0 1 28 22Z",
};

/** Pílula viva. `look` desloca os olhos, de -1 a 1. */
export function Face({ mood, look = 0, size }: { mood: Mood; look?: number; size: number }) {
  return (
    <svg className="face" width={size} height={size} viewBox="0 0 96 96" aria-hidden>
      <path d={BODY[mood]} fill="var(--rosto)" />
      <g fill="color-mix(in srgb, var(--rosto) 58%, black)">
        <ellipse cx="18" cy="58" rx="6" ry="4" />
        <ellipse cx="78" cy="58" rx="6" ry="4" />
      </g>
      <g fill="var(--on-rosto)" className="eyes" style={{ transform: `translateX(${look * 6}px)` }}>
        {mood === "happy" ? (
          <path d="M29 51Q36 39 43 51Q36 45 29 51ZM53 51Q60 39 67 51Q60 45 53 51ZM37 60H59Q56 72 48 72Q40 72 37 60Z" />
        ) : mood === "idea" ? (
          <>
            <ellipse cx="36" cy="42" rx="5" ry="7" />
            <path d="M54 44Q60 36 66 44Q60 41 54 44Z" />
            <path d="M40 58Q48 66 56 58Q48 61 40 58Z" />
            <path className="spark" d="M82 6L84 12L90 14L84 16L82 22L80 16L74 14L80 12Z" fill="var(--rosto)" />
          </>
        ) : mood === "hungry" ? (
          <>
            <ellipse cx="34" cy="36" rx="7" ry="9" />
            <ellipse cx="62" cy="36" rx="7" ry="9" />
            <ellipse cx="48" cy="64" rx="16" ry="13" />
          </>
        ) : (
          <>
            <ellipse className="eye" cx="36" cy="46" rx="5" ry="7" />
            <ellipse className="eye" cx="60" cy="46" rx="5" ry="7" />
            <path d="M41 58Q48 67 55 58Q48 62 41 58Z" />
          </>
        )}
      </g>
    </svg>
  );
}

/** Ícones que uma categoria pode usar. */
const CATEGORY_ICONS = {
  estudos: "M2 9L12 4L22 9L12 14ZM6 11.5V17Q12 21 18 17V11.5M22 9V15",
  trabalho: "M3 8H21V20H3ZM9 8V4H15V8M3 13H21",
  jogos: "M7 7H17Q21 7 22 14Q22 19 19 18L16 15H8L5 18Q2 19 2 14Q3 7 7 7ZM8 9V13M6 11H10M15 11H18",
  criacao: "M4 20L5 15L16 4L20 8L9 19ZM13 7L17 11",
  utilitarios: "M4 4H10V10H4ZM14 4H20V10H14ZM4 14H10V20H4ZM14 14H20V20H14Z",
  favoritos: "M12 3L14.7 9L21 9.7L16.3 14L17.6 20.5L12 17.2L6.4 20.5L7.7 14L3 9.7L9.3 9Z",
  musica: "M9 18V5L20 3V16M9 18A3 3 0 1 1 3 18A3 3 0 1 1 9 18ZM20 16A3 3 0 1 1 14 16A3 3 0 1 1 20 16Z",
  video: "M3 5H21V19H3ZM10 9L15 12L10 15Z",
  conversa: "M3 4H21V16H12L7 20V16H3Z",
  internet: "M3 12A9 9 0 1 1 21 12A9 9 0 1 1 3 12ZM3 12H21M12 3Q17 12 12 21Q7 12 12 3Z",
  codigo: "M8 7L3 12L8 17M16 7L21 12L16 17",
  foto: "M3 7H8L10 4H14L16 7H21V20H3ZM8.5 13A3.5 3.5 0 1 1 15.5 13A3.5 3.5 0 1 1 8.5 13Z",
  coracao: "M12 20Q3 14 3 8.5Q3 4 7.5 4Q10.5 4 12 7Q13.5 4 16.5 4Q21 4 21 8.5Q21 14 12 20Z",
  compras: "M5 8H19L20 21H4ZM9 8V6A3 3 0 0 1 15 6V8",
};
export const ICON_CHOICES = Object.keys(CATEGORY_ICONS);

const ICONS: Record<string, string> = {
  ...CATEGORY_ICONS,
  desktop: "M3 4H21V16H3ZM8 20H16M12 16V20",
  search: "M4 10.5A6.5 6.5 0 1 1 17 10.5A6.5 6.5 0 1 1 4 10.5ZM15.5 15.5L21 21",
  up: "M6 15L12 9L18 15",
  add: "M12 5V19M5 12H19",
  close: "M6 6L18 18M18 6L6 18",
  more: "M6 10L12 16L18 10",
  gone: "M4 7H20M6 7L7 20H17L18 7M9 7V4H15V7",
  file: "M3 5H9L12 8H21V19H3Z",
};

export function Icon({ name, size = 22, filled }: { name: string; size?: number; filled?: boolean }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill={filled ? "currentColor" : "none"}
      stroke="currentColor"
      strokeWidth="2"
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden
    >
      <path d={ICONS[name] ?? ICONS.utilitarios} />
    </svg>
  );
}

export function AppIcon({ icon, name }: { icon: string | null; name: string }) {
  return icon ? <img src={icon} alt="" draggable={false} /> : <b aria-hidden>{name.slice(0, 2)}</b>;
}
