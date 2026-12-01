import { APP_TOOLS, type AppToolId } from './core/routing';
import { APP_NAME, isDesktop } from './core/platform';

interface Props {
  onOpen: (id: AppToolId) => void;
}

function ToolGlyph({ id }: { id: AppToolId }) {
  // Simple line icons, drawn in currentColor.
  switch (id) {
    case 'hirth':
      return (
        <svg viewBox="0 0 48 48" aria-hidden="true">
          <circle cx="24" cy="24" r="17" fill="none" stroke="currentColor" strokeWidth="2.5" />
          <circle cx="24" cy="24" r="5" fill="none" stroke="currentColor" strokeWidth="2.5" />
          {Array.from({ length: 12 }, (_, i) => {
            const a = (i / 12) * Math.PI * 2;
            return (
              <line
                key={i}
                x1={24 + Math.cos(a) * 9}
                y1={24 + Math.sin(a) * 9}
                x2={24 + Math.cos(a) * 17}
                y2={24 + Math.sin(a) * 17}
                stroke="currentColor"
                strokeWidth="2"
              />
            );
          })}
        </svg>
      );
    case 'image3d':
      return (
        <svg viewBox="0 0 48 48" aria-hidden="true">
          <rect x="6" y="10" width="22" height="22" rx="2" fill="none" stroke="currentColor" strokeWidth="2.5" />
          <path d="M28 18l10-5 6 3v16l-10 5-6-3" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinejoin="round" />
          <circle cx="14" cy="18" r="3" fill="currentColor" />
        </svg>
      );
    case 'simplify':
      return (
        <svg viewBox="0 0 48 48" aria-hidden="true">
          <path d="M24 6l16 9v18l-16 9-16-9V15z" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinejoin="round" />
          <path d="M8 15l16 9 16-9M24 24v18" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinejoin="round" />
        </svg>
      );
    case 'perfboard':
      return (
        <svg viewBox="0 0 48 48" aria-hidden="true">
          <rect x="6" y="6" width="36" height="36" rx="3" fill="none" stroke="currentColor" strokeWidth="2.5" />
          {[14, 24, 34].flatMap((x) => [14, 24, 34].map((y) => <circle key={`${x}-${y}`} cx={x} cy={y} r="2.4" fill="currentColor" />))}
        </svg>
      );
    case 'pcb':
      return (
        <svg viewBox="0 0 48 48" aria-hidden="true">
          <path d="M8 34h10l6-10h16M8 14h14l4 6" fill="none" stroke="currentColor" strokeWidth="2.5" strokeLinecap="round" strokeLinejoin="round" />
          <circle cx="40" cy="24" r="3.5" fill="none" stroke="currentColor" strokeWidth="2.5" />
          <path d="M30 4v8l3 4 3-4V4" fill="none" stroke="currentColor" strokeWidth="2" strokeLinejoin="round" />
        </svg>
      );
  }
}

export default function HomePage({ onOpen }: Props) {
  return (
    <div className="home">
      <header className="home-hero">
        <div className="home-mark" aria-hidden="true">D</div>
        <div>
          <h1>{APP_NAME}</h1>
          <p>Workshop tools for 3D printing, CNC and electronics. Pick a tool to continue.</p>
        </div>
      </header>
      <div className="home-grid">
        {APP_TOOLS.map((t) => (
          <button
            key={t.id}
            type="button"
            className="home-card"
            style={{ ['--card-accent' as string]: t.accent }}
            onClick={() => onOpen(t.id)}
          >
            <span className="home-card-icon">
              <ToolGlyph id={t.id} />
            </span>
            <span className="home-card-body">
              <span className="home-card-cat">{t.category}</span>
              <span className="home-card-title">{t.label}</span>
              <span className="home-card-text">{t.blurb}</span>
            </span>
            <span className="home-card-go" aria-hidden="true">
              Open →
            </span>
          </button>
        ))}
      </div>
      <footer className="home-foot muted tiny">
        Everything runs locally {isDesktop() ? 'on this Mac' : 'in your browser'} — no files are uploaded.
      </footer>
    </div>
  );
}
