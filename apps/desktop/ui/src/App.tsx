import { useCallback, useEffect, useState } from "react";
import { strings, type Lang } from "./i18n";
import { PROTOCOL_FACTS } from "./protocol";
import {
  connectDevice,
  enableDemo,
  fetchButtonState,
  fetchFrameLog,
  listDevices,
  pingDevice,
  readDeviceName,
  readSetting,
  writeSetting,
  type DeviceDto,
  type FrameLogDto,
  type LayoutRecordsDto,
  type OtaCheckDto,
  loadLayoutRecords,
  otaCheck,
  uploadLayoutRoundTrip,
} from "./bridge";

const BUTTON_BITS = 16;

function hex(n: number, width = 2): string {
  return n.toString(16).toUpperCase().padStart(width, "0");
}

function payloadHex(payload: number[]): string {
  return payload.map((b) => hex(b)).join(" ");
}

export function App() {
  const [lang, setLang] = useState<Lang>("en");
  const [pingResult, setPingResult] = useState<string | null>(null);
  const [frames, setFrames] = useState<FrameLogDto[]>([]);
  const [buttons, setButtons] = useState(0);
  const [devices, setDevices] = useState<DeviceDto[]>([]);
  const [selected, setSelected] = useState("");
  const [demoActive, setDemoActive] = useState(false);
  const [connMsg, setConnMsg] = useState<string | null>(null);
  const [deviceName, setDeviceName] = useState("");
  const [settingAddr, setSettingAddr] = useState(3);
  const [settingValue, setSettingValue] = useState(4);
  const [settingResult, setSettingResult] = useState<string | null>(null);
  const [uploadResult, setUploadResult] = useState<string | null>(null);
  const [layout, setLayout] = useState<LayoutRecordsDto | null>(null);
  const [ota, setOta] = useState<OtaCheckDto | null>(null);
  const t = strings[lang];

  const refreshName = useCallback(async () => {
    setDeviceName(await readDeviceName());
  }, []);

  const doReadSetting = useCallback(async () => {
    const v = await readSetting(settingAddr);
    setSettingResult(v >= 0 ? `0x${settingAddr.toString(16)} = ${v}` : t.noDevice);
  }, [settingAddr, t.noDevice]);

  const doWriteSetting = useCallback(async () => {
    const v = await writeSetting(settingAddr, settingValue);
    setSettingResult(v >= 0 ? t.written.replace("{v}", String(v)) : t.noDevice);
  }, [settingAddr, settingValue, t.noDevice, t.written]);

  const doUploadRoundTrip = useCallback(async () => {
    const r = await uploadLayoutRoundTrip();
    setUploadResult(
      r ? t.uploadDone.replace("{s}", String(r.steps)).replace("{a}", String(r.acked)) : t.noDevice,
    );
  }, [t.noDevice, t.uploadDone]);

  const doLoadLayout = useCallback(async () => {
    const r = await loadLayoutRecords();
    setLayout(r);
  }, []);

  const doOtaCheck = useCallback(async () => {
    setOta(await otaCheck());
  }, []);

  const ping = useCallback(async () => {
    setPingResult(await pingDevice());
  }, []);

  useEffect(() => {
    const id = window.setInterval(async () => {
      setFrames(await fetchFrameLog());
      setButtons(await fetchButtonState());
    }, 700);
    return () => window.clearInterval(id);
  }, []);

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
          <button type="button" className="primary" onClick={() => void ping()}>
            {t.pingDevice}
          </button>
        </nav>
      </header>

      <section className="panel" aria-label={t.device}>
        <h1 className="panel-title">{t.device}</h1>
        <div className="conn-row">
          <select
            aria-label={t.connect}
            value={selected}
            onChange={(e) => setSelected(e.target.value)}
          >
            <option value="">{t.scan}…</option>
            {devices.map((d) => (
              <option key={d.id} value={d.id}>
                {d.name || d.id} ({d.rssi ?? "?"} dBm)
              </option>
            ))}
          </select>
          <button
            type="button"
            onClick={() => void listDevices().then(setDevices)}
          >
            {t.scan}
          </button>
          <button
            type="button"
            className="primary"
            disabled={!selected}
            onClick={() => void connectDevice(selected).then(setConnMsg)}
          >
            {t.connect}
          </button>
          <button
            type="button"
            onClick={() => void enableDemo().then(() => setDemoActive(true))}
          >
            {t.demoMode}
          </button>
        </div>
        {demoActive ? <p className="demo-note muted">{t.demoActive}</p> : null}
        {connMsg ? <p className="mono">{connMsg}</p> : null}
        {devices.length === 0 ? <p className="muted">{t.noDevices}</p> : null}
        <p className="muted">{t.demoNote}</p>
        {pingResult ? <p className="mono">{pingResult}</p> : null}
        <ul className="facts">
          {PROTOCOL_FACTS.map((f) => (
            <li key={f.key}>
              <span className="fact-key">{f.key}</span>
              <span className="fact-value mono">{f.value}</span>
            </li>
          ))}
        </ul>
      </section>

      <section className="panel" aria-label={t.settings}>
        <h1 className="panel-title">{t.settings}</h1>
        <p className="muted">{t.settingsNote}</p>
        <div className="settings-row">
          <button type="button" onClick={() => void refreshName()}>
            {t.readName}
          </button>
          <span className="mono">{deviceName || t.unnamed}</span>
        </div>
        <div className="settings-row">
          <label>
            {t.address}
            <input
              type="number"
              min={0}
              max={255}
              value={settingAddr}
              onChange={(e) => setSettingAddr(Number(e.target.value) & 0xff)}
            />
          </label>
          <label>
            {t.value}
            <input
              type="number"
              min={0}
              max={255}
              value={settingValue}
              onChange={(e) => setSettingValue(Number(e.target.value) & 0xff)}
            />
          </label>
          <button type="button" onClick={() => void doReadSetting()}>
            {t.readSetting}
          </button>
          <button type="button" onClick={() => void doWriteSetting()}>
            {t.writeSetting}
          </button>
        </div>
        {settingResult ? <p className="mono">{settingResult}</p> : null}
        <div className="settings-row">
          <button type="button" onClick={() => void doUploadRoundTrip()}>
            {t.uploadLayout}
          </button>
          {uploadResult ? <span className="mono">{uploadResult}</span> : null}
        </div>
      </section>

      <section className="panel" aria-label={t.layoutTitle}>
        <h1 className="panel-title">{t.layoutTitle}</h1>
        <p className="muted">{t.layoutNote}</p>
        <div className="settings-row">
          <button type="button" onClick={() => void doLoadLayout()}>
            {t.layoutLoad}
          </button>
          <button type="button" className="primary" onClick={() => void doUploadRoundTrip()}>
            {t.layoutApply}
          </button>
        </div>
        {layout ? (
          <>
            <p className="mono">
              {t.layoutCounts
                .replace("{b}", String(layout.buttons.length))
                .replace("{g}", String(layout.geometry))
                .replace("{t}", String(layout.turbo))
                .replace("{s}", String(layout.slide_screen))
                .replace("{p}", String(layout.press_gun))}
            </p>
            <div className="table-wrap">
              <table className="log-table">
                <thead>
                  <tr>
                    <th scope="col">#</th>
                    <th scope="col">{t.layoutKey}</th>
                    <th scope="col">{t.layoutRecord}</th>
                  </tr>
                </thead>
                <tbody>
                  {layout.buttons.map((b) => (
                    <tr key={b.index}>
                      <td className="mono">{b.index}</td>
                      <td className="mono">0x{b.key.toString(16).toUpperCase()}</td>
                      <td className="mono">{b.hex}</td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
            {layout.macros.length > 0 ? (
              <p className="mono">
                {t.layoutMacros}{" "}
                {layout.macros.map((m) => `#${m.slot}: ${m.points}pts`).join("  ")}
              </p>
            ) : null}
          </>
        ) : (
          <p className="muted">{t.layoutEmpty}</p>
        )}
      </section>

      <section className="panel" aria-label={t.otaTitle}>
        <h1 className="panel-title">{t.otaTitle}</h1>
        <p className="muted">{t.otaNote}</p>
        <div className="settings-row">
          <button type="button" onClick={() => void doOtaCheck()}>
            {t.otaCheck}
          </button>
        </div>
        {ota ? (
          <p className="mono">
            {ota.update_available
              ? t.otaFound
                  .replace("{p}", ota.product ?? "?")
                  .replace("{v}", ota.version ?? "?")
                  .replace("{f}", ota.file_name ?? "?")
              : `${t.otaNone} (${ota.status})`}
          </p>
        ) : null}
      </section>

      <section className="panel" aria-label={t.keyTest}>
        <h1 className="panel-title">{t.keyTest}</h1>
        <p className="muted">{t.keyTestNote}</p>
        <div className="leds" role="status">
          {Array.from({ length: BUTTON_BITS }, (_, i) => {
            const on = (buttons & (1 << i)) !== 0;
            return (
              <span
                key={i}
                className={on ? "led led-on" : "led"}
                aria-label={`${t.bit} ${i}`}
              >
                {i}
              </span>
            );
          })}
        </div>
      </section>

      <section className="panel" aria-label={t.inspector}>
        <h1 className="panel-title">{t.inspector}</h1>
        {frames.length === 0 ? (
          <p className="muted">{t.noFrames}</p>
        ) : (
          <table className="log-table">
            <thead>
              <tr>
                <th scope="col">{t.direction}</th>
                <th scope="col">cmd</th>
                <th scope="col">seq</th>
                <th scope="col">payload</th>
              </tr>
            </thead>
            <tbody>
              {frames.map((f, i) => (
                <tr key={i}>
                  <td className={f.dir === "tx" ? "dir dir-tx" : "dir dir-rx"}>
                    {f.dir === "tx" ? "→" : "←"}
                  </td>
                  <td className="mono">0x{hex(f.cmd)}</td>
                  <td className="mono">{f.seq}</td>
                  <td className="mono">{payloadHex(f.payload)}</td>
                </tr>
              ))}
            </tbody>
          </table>
        )}
      </section>

      <footer className="credits">
        <p>{t.builtOn}</p>
        <p>{t.nonAffiliation}</p>
      </footer>
    </main>
  );
}
