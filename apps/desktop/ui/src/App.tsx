import { useCallback, useState } from "react";
import { strings, type Lang } from "./i18n";
import { PROTOCOL_FACTS } from "./protocol";

type Exchange = { cmd: string; seq: string; note: string };

export function App() {
  const [lang, setLang] = useState<Lang>("en");
  const [log, setLog] = useState<Exchange[]>([]);
  const t = strings[lang];

  const ping = useCallback(() => {
    // Demo-mode round-trip: the Tauri command lands with the app-core
    // milestone; the exchange shape is fixed here already.
    setLog((l) => [
      { cmd: "0x91", seq: String(l.length * 2 + 1), note: t.pingSent },
      ...l.slice(0, 31),
    ]);
  }, [t]);

  return (
    <main className="shell">
      <header className="bar">
        <div className="brand">
          <span className="brand-mark" aria-hidden />
          <span className="brand-name">Hyperlink</span>
        </div>
        <nav className="bar-actions">
          <select
            aria-label={t.language}
            value={lang}
            onChange={(e) => setLang(e.target.value as Lang)}
          >
            <option value="en">EN</option>
            <option value="zh">中文</option>
          </select>
          <button type="button" className="primary" onClick={ping}>
            {t.pingDevice}
          </button>
        </nav>
      </header>

      <section className="panel" aria-label={t.device}>
        <h1 className="panel-title">{t.device}</h1>
        <p className="muted">{t.demoNote}</p>
        <ul className="facts">
          {PROTOCOL_FACTS.map((f) => (
            <li key={f.key}>
              <span className="fact-key">{f.key}</span>
              <span className="fact-value mono">{f.value}</span>
            </li>
          ))}
        </ul>
      </section>

      <section className="panel" aria-label={t.activity}>
        <h1 className="panel-title">{t.activity}</h1>
        {log.length === 0 ? (
          <p className="muted">{t.noActivity}</p>
        ) : (
          <ul className="log">
            {log.map((e, i) => (
              <li key={i} className="mono">
                cmd {e.cmd} · seq {e.seq} · {e.note}
              </li>
            ))}
          </ul>
        )}
      </section>

      <footer className="credits">
        <p>{t.builtOn}</p>
        <p>{t.nonAffiliation}</p>
      </footer>
    </main>
  );
}
