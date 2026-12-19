import * as React from 'react';
import { Check, Cpu, Download, Loader2, Play, RefreshCw, Square, Trash2, X } from 'lucide-react';
import { Button, cn } from '../framework/primitives';
import { apiFetch } from '../lib/api';
import type { ProviderConfig } from '../types/app';

type LocalAiState = 'ready' | 'loading' | 'stopped' | 'no_model' | 'no_binary';
type LocalAiFit = 'ok' | 'tight' | 'no' | 'unknown';

interface LocalAiStatus {
  status: LocalAiState;
  binary: string | null;
  port: number;
  base_url: string;
  config: { model: string; ctx: number; threads: number; extra_args: string };
  auto_threads: number;
  models: { name: string; size: number }[];
  catalog: {
    id: string;
    name: string;
    file: string;
    size_mb: number;
    note: string;
    min_ram_mb: number;
    tier: number;
    fit: LocalAiFit;
  }[];
  ram: { total_mb: number; available_mb: number } | null;
  recommended: string | null;
  download: {
    active: boolean;
    done: boolean;
    file: string;
    downloaded: number;
    total: number;
    error: string | null;
  };
  log_tail: string;
}

const STATE_LABEL: Record<LocalAiState, { text: string; cls: string }> = {
  ready: { text: 'พร้อมใช้งาน', cls: 'bg-emerald-500/15 text-emerald-300' },
  loading: { text: 'กำลังโหลดโมเดล…', cls: 'bg-amber-500/15 text-amber-300' },
  stopped: { text: 'หยุดอยู่', cls: 'bg-zinc-500/20 text-zinc-300' },
  no_model: { text: 'ยังไม่มีโมเดล', cls: 'bg-sky-500/15 text-sky-300' },
  no_binary: { text: 'ไม่พบ llama-server', cls: 'bg-red-500/15 text-red-300' },
};

const FIT_LABEL: Record<LocalAiFit, { text: string; cls: string } | null> = {
  ok: { text: 'แรมพอ', cls: 'bg-emerald-500/15 text-emerald-300' },
  tight: { text: 'แรมตึง', cls: 'bg-amber-500/15 text-amber-300' },
  no: { text: 'แรมไม่พอ', cls: 'bg-red-500/15 text-red-300' },
  unknown: null,
};

function fmtMb(mb: number): string {
  return mb >= 1024 ? `${(mb / 1024).toFixed(1)} GB` : `${Math.round(mb)} MB`;
}

function fmtBytes(n: number): string {
  if (n >= 1024 ** 3) return `${(n / 1024 ** 3).toFixed(2)} GB`;
  if (n >= 1024 ** 2) return `${Math.round(n / 1024 ** 2)} MB`;
  return `${Math.round(n / 1024)} KB`;
}

const CTX_OPTIONS = [2048, 4096, 8192, 16384, 32768, 65536, 131072];

function fmtCtx(v: number): string {
  return v >= 1024 ? `${v.toLocaleString()} (${Math.round(v / 1024)}K)` : String(v);
}

const inputCls =
  'h-9 w-full rounded-lg border border-[var(--line-strong)] bg-[var(--bg)] px-3 text-xs text-[var(--text)]';

export function LocalAiPanel({
  onNotice,
  onProvidersChanged,
}: {
  onNotice: (msg: string) => void;
  onProvidersChanged: (providers: ProviderConfig[]) => void;
}) {
  const [st, setSt] = React.useState<LocalAiStatus | null>(null);
  const [error, setError] = React.useState<string | null>(null);
  const [busy, setBusy] = React.useState(false);
  const [customUrl, setCustomUrl] = React.useState('');
  const [customPath, setCustomPath] = React.useState('');
  const [ctx, setCtx] = React.useState(4096);
  const [threads, setThreads] = React.useState(0);
  const [extra, setExtra] = React.useState('');
  const draftReady = React.useRef(false);

  const load = React.useCallback(async () => {
    try {
      const s = await apiFetch<LocalAiStatus>('/api/localai/status');
      setSt(s);
      if (!draftReady.current) {
        draftReady.current = true;
        setCtx(s.config.ctx);
        setThreads(s.config.threads);
        setExtra(s.config.extra_args);
      }
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  }, []);

  React.useEffect(() => {
    void load();
  }, [load]);

  const fast = st?.status === 'loading' || st?.download.active;
  React.useEffect(() => {
    const t = window.setInterval(() => void load(), fast ? 1000 : 5000);
    return () => window.clearInterval(t);
  }, [load, fast]);

  const run = async (fn: () => Promise<void>) => {
    setBusy(true);
    setError(null);
    try {
      await fn();
      await load();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusy(false);
    }
  };

  const saveSettings = () =>
    apiFetch('/api/localai/config', {
      method: 'POST',
      body: JSON.stringify({ ctx, threads, extra_args: extra }),
    });

  const refreshProviders = async () => {
    const list = await apiFetch<{ providers: ProviderConfig[] }>('/api/providers');
    onProvidersChanged(list.providers);
  };

  const handleStart = () =>
    run(async () => {
      await saveSettings();
      await apiFetch('/api/localai/start', { method: 'POST' });
      await refreshProviders();
      onNotice('กำลังเริ่ม Local AI — เลือกผู้ให้บริการ "Local AI (ในเครื่อง)" ในแชทได้เลย');
    });

  const handleStop = () =>
    run(async () => {
      await apiFetch('/api/localai/stop', { method: 'POST' });
    });

  const handleDownload = (body: { id?: string; url?: string }) =>
    run(async () => {
      await apiFetch('/api/localai/download', { method: 'POST', body: JSON.stringify(body) });
      setCustomUrl('');
    });

  const handleSelect = (model: string) =>
    run(async () => {
      await apiFetch('/api/localai/config', { method: 'POST', body: JSON.stringify({ model }) });
      setCustomPath('');
    });

  const handleDelete = (name: string) =>
    run(async () => {
      await apiFetch(`/api/localai/models/${encodeURIComponent(name)}`, { method: 'DELETE' });
    });

  if (!st) {
    return (
      <div className="flex items-center gap-2 text-xs text-[var(--faint)]">
        <Loader2 className="size-3.5 animate-spin" />
        <span>{error ?? 'กำลังโหลด…'}</span>
      </div>
    );
  }

  const label = STATE_LABEL[st.status];
  const dl = st.download;
  const pct = dl.total > 0 ? Math.min(100, Math.round((dl.downloaded / dl.total) * 100)) : 0;
  const running = st.status === 'ready' || st.status === 'loading';
  const canStart = !running && st.binary !== null && st.config.model !== '';
  const recommended = st.catalog.find((c) => c.id === st.recommended) ?? null;
  const recommendedHave = recommended ? st.models.some((m) => m.name === recommended.file) : false;

  return (
    <div className="space-y-4">
      {/* Status */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-[var(--line-strong)] bg-[var(--card)] p-4">
        <div className="flex items-center gap-3">
          <Cpu className="size-5 text-[var(--accent)]" />
          <div>
            <div className="text-sm font-semibold text-[var(--text)]">Local AI (รันในเครื่องนี้)</div>
            <div className="mt-1 flex flex-wrap items-center gap-2 text-[11px]">
              <span className={cn('rounded-md px-1.5 py-0.5', label.cls)}>{label.text}</span>
              <span className="text-[var(--faint)]">ไม่ต้องใช้เน็ตตอนคุย · ข้อมูลไม่ออกนอกเครื่อง</span>
            </div>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <Button size="sm" variant="ghost" onClick={() => void load()}>
            <RefreshCw className="size-3.5" />
          </Button>
          {running ? (
            <Button size="sm" variant="danger" onClick={() => void handleStop()} disabled={busy}>
              <Square className="size-3.5" />
              <span>หยุด</span>
            </Button>
          ) : (
            <Button size="sm" variant="accent" onClick={() => void handleStart()} disabled={busy || !canStart}>
              {busy ? <Loader2 className="size-3.5 animate-spin" /> : <Play className="size-3.5" />}
              <span>เริ่ม</span>
            </Button>
          )}
        </div>
      </div>

      {error && (
        <div className="rounded-xl border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-300">{error}</div>
      )}

      {st.status === 'no_binary' && (
        <div className="rounded-xl border border-amber-500/30 bg-amber-500/10 px-3 py-2 text-xs text-amber-200">
          ไม่พบ llama-server ในเครื่อง ถ้าใช้ APK ที่บิลด์ใหม่จะมีมาในตัว ถ้าใช้ Termux ให้ติดตั้ง llama.cpp
          หรือกำหนดตัวแปร RYZEX_LLAMA_SERVER ชี้ไปที่ไฟล์ llama-server
        </div>
      )}

      {/* Download progress */}
      {(dl.active || dl.error || dl.done) && (
        <div className="space-y-2 rounded-2xl border border-[var(--line-strong)] bg-[var(--card)] p-4">
          <div className="flex items-center justify-between gap-2 text-xs">
            <span className="truncate font-medium text-[var(--text)]">{dl.file}</span>
            {dl.active && (
              <Button size="sm" variant="ghost" onClick={() => void run(() => apiFetch('/api/localai/download/cancel', { method: 'POST' }).then(() => undefined))}>
                <X className="size-3.5" />
                <span>ยกเลิก</span>
              </Button>
            )}
          </div>
          {dl.active && (
            <>
              <div className="h-2 overflow-hidden rounded-full bg-[var(--bg)]">
                <div className="h-full bg-[var(--accent)] transition-all" style={{ width: `${pct}%` }} />
              </div>
              <div className="text-[11px] text-[var(--faint)]">
                {fmtBytes(dl.downloaded)}
                {dl.total > 0 ? ` / ${fmtBytes(dl.total)} (${pct}%)` : ''}
              </div>
            </>
          )}
          {!dl.active && dl.done && (
            <div className="flex items-center gap-1.5 text-xs text-emerald-300">
              <Check className="size-3.5" />
              <span>ดาวน์โหลดเสร็จและเลือกใช้โมเดลนี้แล้ว กดเริ่มได้เลย</span>
            </div>
          )}
          {!dl.active && dl.error && <div className="text-xs text-red-300">{dl.error}</div>}
        </div>
      )}

      {/* Catalog */}
      <div className="space-y-2">
        <div className="text-xs font-semibold text-[var(--muted)]">ดาวน์โหลดโมเดลฟรี (ลิขสิทธิ์เปิด)</div>

        {/* RAM check + recommendation */}
        <div className="space-y-2 rounded-xl border border-[var(--line-strong)] bg-[var(--card)] p-3 text-xs">
          {st.ram ? (
            <>
              <div className="text-[var(--text)]">
                แรมเครื่องนี้: ว่าง {fmtMb(st.ram.available_mb)} จากทั้งหมด {fmtMb(st.ram.total_mb)}
              </div>
              {running && (
                <div className="text-[10.5px] text-[var(--faint)]">
                  ตอนนี้โมเดลกำลังรันอยู่ จึงกินแรมไปส่วนหนึ่ง ถ้าจะเทียบโมเดลให้ชัด ให้กดหยุดก่อนแล้วรีเฟรช
                </div>
              )}
              {recommended ? (
                <div className="flex items-center justify-between gap-3">
                  <div className="min-w-0">
                    <div className="text-[10.5px] text-[var(--faint)]">เหมาะกับเครื่องนี้</div>
                    <div className="truncate font-semibold text-[var(--text)]">{recommended.name}</div>
                    {recommended.fit === 'tight' && (
                      <div className="text-[10.5px] text-amber-300">แรมว่างตอนนี้น้อย ปิดแอปอื่นก่อนเริ่มใช้</div>
                    )}
                  </div>
                  {recommendedHave ? (
                    <Button
                      size="sm"
                      variant="secondary"
                      onClick={() => void handleSelect(recommended.file)}
                      disabled={busy || st.config.model === recommended.file}
                    >
                      <Check className="size-3.5" />
                      <span>{st.config.model === recommended.file ? 'ใช้อยู่' : 'ใช้ตัวนี้'}</span>
                    </Button>
                  ) : (
                    <Button
                      size="sm"
                      variant="primary"
                      onClick={() => void handleDownload({ id: recommended.id })}
                      disabled={busy || dl.active}
                    >
                      <Download className="size-3.5" />
                      <span>ดาวน์โหลด</span>
                    </Button>
                  )}
                </div>
              ) : (
                <div className="text-amber-300">แรมเครื่องนี้น้อยกว่าที่โมเดลในรายการต้องการ ลองปิดแอปอื่นแล้วกดรีเฟรช</div>
              )}
            </>
          ) : (
            <div className="text-[var(--faint)]">ตรวจแรมบนระบบนี้ไม่ได้ เลือกโมเดลเองโดยดูค่า "แรมประมาณ" ในแต่ละรายการ</div>
          )}
        </div>

        {st.catalog.map((c) => {
          const have = st.models.some((m) => m.name === c.file);
          const fit = FIT_LABEL[c.fit];
          return (
            <div
              key={c.id}
              className="flex flex-col gap-2.5 rounded-xl border border-[var(--line-strong)] bg-[var(--card)] p-3 sm:flex-row sm:items-center sm:justify-between sm:gap-3"
            >
              <div className="min-w-0">
                <div className="truncate text-xs font-semibold text-[var(--text)]">{c.name}</div>
                <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-[10.5px] text-[var(--faint)]">
                  {c.id === st.recommended && (
                    <span className="rounded-md bg-sky-500/15 px-1.5 py-0.5 text-sky-300">แนะนำสำหรับเครื่องนี้</span>
                  )}
                  {fit && <span className={cn('rounded-md px-1.5 py-0.5', fit.cls)}>{fit.text}</span>}
                  <span>
                    ~{c.size_mb} MB · {c.note}
                  </span>
                </div>
              </div>
              {have ? (
                <Button size="sm" variant="secondary" className="w-full sm:w-auto" onClick={() => void handleSelect(c.file)} disabled={busy || st.config.model === c.file}>
                  <Check className="size-3.5" />
                  <span>{st.config.model === c.file ? 'ใช้อยู่' : 'ใช้ตัวนี้'}</span>
                </Button>
              ) : (
                <Button size="sm" variant="primary" className="w-full sm:w-auto" onClick={() => void handleDownload({ id: c.id })} disabled={busy || dl.active}>
                  <Download className="size-3.5" />
                  <span>ดาวน์โหลด</span>
                </Button>
              )}
            </div>
          );
        })}

        <div className="flex gap-2">
          <input
            value={customUrl}
            onChange={(e) => setCustomUrl(e.target.value)}
            placeholder="หรือวางลิงก์ https://…/โมเดล.gguf โดยตรง"
            className={inputCls}
          />
          <Button size="sm" variant="secondary" onClick={() => void handleDownload({ url: customUrl })} disabled={busy || dl.active || !customUrl.trim()}>
            <Download className="size-3.5" />
          </Button>
        </div>
        <div className="flex gap-2">
          <input
            value={customPath}
            onChange={(e) => setCustomPath(e.target.value)}
            placeholder="หรือใช้ไฟล์ที่มีอยู่แล้ว เช่น /data/data/com.termux/files/home/models/x.gguf"
            className={inputCls}
          />
          <Button size="sm" variant="secondary" onClick={() => void handleSelect(customPath)} disabled={busy || !customPath.trim()}>
            <Check className="size-3.5" />
          </Button>
        </div>
      </div>

      {/* Installed */}
      {st.models.length > 0 && (
        <div className="space-y-2">
          <div className="text-xs font-semibold text-[var(--muted)]">โมเดลที่อยู่ในเครื่อง</div>
          {st.models.map((m) => (
            <div
              key={m.name}
              className="flex items-center justify-between gap-2 rounded-xl border border-[var(--line-strong)] bg-[var(--card)] p-3"
            >
              <div className="min-w-0">
                <div className="truncate text-xs text-[var(--text)]">{m.name}</div>
                <div className="text-[10.5px] text-[var(--faint)]">{fmtBytes(m.size)}</div>
              </div>
              <div className="flex gap-1">
                <Button size="sm" variant={st.config.model === m.name ? 'accent' : 'secondary'} onClick={() => void handleSelect(m.name)} disabled={busy}>
                  {st.config.model === m.name ? 'ใช้อยู่' : 'เลือก'}
                </Button>
                <Button size="sm" variant="ghost" onClick={() => void handleDelete(m.name)} disabled={busy || (running && st.config.model === m.name)}>
                  <Trash2 className="size-3.5" />
                </Button>
              </div>
            </div>
          ))}
        </div>
      )}
      {st.config.model.startsWith('/') && (
        <div className="text-[11px] text-[var(--faint)]">กำลังใช้ไฟล์ภายนอก: {st.config.model}</div>
      )}

      {/* Settings */}
      <div className="space-y-3 rounded-2xl border border-[var(--line-strong)] bg-[var(--card)] p-4">
        <div className="text-xs font-semibold text-[var(--muted)]">ตั้งค่าขั้นสูง (มีผลตอนกดเริ่ม)</div>
        <div className="grid grid-cols-2 items-start gap-3">
          <label className="space-y-1">
            <div className="text-[11px] text-[var(--muted)]">Context (token)</div>
            <select value={ctx} onChange={(e) => setCtx(Number(e.target.value))} className={inputCls}>
              {(CTX_OPTIONS.includes(ctx) ? CTX_OPTIONS : [...CTX_OPTIONS, ctx].sort((a, b) => a - b)).map((v) => (
                <option key={v} value={v}>
                  {fmtCtx(v)}
                </option>
              ))}
            </select>
          </label>
          <label className="space-y-1">
            <div className="text-[11px] text-[var(--muted)]">เธรด</div>
            <input type="number" min={0} max={32} value={threads} onChange={(e) => setThreads(Math.min(32, Math.max(0, Number(e.target.value) || 0)))} className={inputCls} />
            <div className="text-[10.5px] text-[var(--faint)]">0 = อัตโนมัติ (ตอนนี้ {st.auto_threads})</div>
          </label>
        </div>
        {ctx >= 32768 && (
          <div className="rounded-lg bg-amber-500/10 px-3 py-2 text-[10.5px] leading-relaxed text-amber-300">
            Context 32K ขึ้นไปกินแรมเพิ่มมาก (โมเดลระดับ 4B ที่ 32K อาจเพิ่มราว 4–5 GB) และโมเดลต้องรองรับความยาวนี้ ถ้าแอปปิดเองตอนกดเริ่ม ให้ลดค่านี้ลง
          </div>
        )}
        <label className="block space-y-1">
          <div className="text-[11px] text-[var(--muted)]">อาร์กิวเมนต์เพิ่มเติมของ llama-server</div>
          <input value={extra} onChange={(e) => setExtra(e.target.value)} placeholder="เว้นว่างได้" className={inputCls} />
        </label>
      </div>

      {/* Log */}
      {st.log_tail && st.status !== 'ready' && (
        <div className="space-y-1">
          <div className="text-xs font-semibold text-[var(--muted)]">log ล่าสุดของ llama-server</div>
          <pre className="max-h-48 overflow-auto whitespace-pre-wrap break-words rounded-xl border border-[var(--line-strong)] bg-[var(--bg)] p-3 text-[10.5px] text-[var(--faint)]">
            {st.log_tail}
          </pre>
        </div>
      )}
    </div>
  );
}
