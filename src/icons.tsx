const shapes = {
  play: <path d="M8 5.5v13l10.5-6.5z" fill="currentColor" />,
  stop: <rect x="6.5" y="6.5" width="11" height="11" rx="2.5" fill="currentColor" />,
  plus: <path d="M12 5v14M5 12h14" />,
  import: <path d="M12 4v11M7 11l5 5 5-5M5 20h14" />,
  export: <path d="M12 20V8M7 12l5-5 5 5M5 4h14" />,
  back: <path d="M14.5 5.5 8 12l6.5 6.5" />,
  search: <path d="M17 11a6 6 0 1 1-12 0 6 6 0 0 1 12 0ZM20 20l-4.5-4.5" />,
  check: <path d="M5 12.5 9.5 17 19 7.5" />,
  warning: <path d="M12 6v7.5M12 17.5v.1" />,
  cross: <path d="m6.5 6.5 11 11M17.5 6.5l-11 11" />,
};

export function Glyph({ name }: { name: keyof typeof shapes }) {
  return (
    <svg className="glyph" viewBox="0 0 24 24" aria-hidden>
      {shapes[name]}
    </svg>
  );
}

/** Drawn here, not loaded as an image, because the app's security policy blocks inlined images. */
export function Logo() {
  return (
    <svg className="logo" viewBox="0 0 64 64" aria-hidden>
      <path d="M9 19h8l8 18h14l8-18h8v38H45V46H19v11H9Z" />
      <path className="piece" d="M26 8h12l-4 17h-4Z" />
    </svg>
  );
}
