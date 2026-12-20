import * as React from 'react';
import {
  Check,
  Copy,
  Download,
  FileCode2,
  History,
  Pencil,
  Plus,
  RefreshCw,
  Search,
  Trash2,
  X,
} from 'lucide-react';
import { apiFetch, scriptDownloadUrl, scriptsExportUrl } from '../lib/api';
import { copyText } from '../framework/primitives';

type Origin = 'studio' | 'ai' | 'manual';

interface ScriptItem {
  path: string;
  name: string;
  className: string;
  bytes: number;
  updatedAt: string;
  origin: Origin;
  versions: number;
}

interface ScriptDetail extends ScriptItem {
  source: string;
  version: number;
}

interface VersionItem {
  version: number;
  bytes: number;
  origin: Origin;
  createdAt: string;
}

interface VersionDetail {
  version: number;
  source: string;
  createdAt: string;
}

interface ScriptStorePanelProps {
  chatId: string;
  open: boolean;
  onClose: () => void;
}

// เทมเพลต UltimateSaveInstance (โหลด prepass.luau จาก GitHub ต้นฉบับ แล้วรันผ่าน executor)
// ใช้กับเกมของตัวเองหรือเกมที่ได้รับอนุญาตเท่านั้น
const USI_TEMPLATE = [
  '-- UltimateSaveInstance (ใช้กับเกมของตัวเอง/ที่ได้รับอนุญาตเท่านั้น)',
  '-- ต้องใช้ executor ที่มี loadstring, request/HttpGet, writefile; ตัวเลือกดูที่ README ของ USI',
  'local usiprepass = loadstring(game:HttpGet("https://raw.githubusercontent.com/RiseBlox/UltimateSaveInstance/main/prepass.luau", true))()',
  '',
  'local Options = {} -- ตัวเลือกของ USI',
  '',
  'local PrepassOptions = {',
  '    RequestsPerMinute  = 480,',
  '    MaxInFlight        = 30,',
  '    ApiUrl             = "https://api.lua.expert/v1/decompile",',
  '    DecompilerOptions  = nil,',
  '    IgnoreCache        = false,',
  '    CacheFolder        = "usiprepass_cache",',
  '    CacheExpirySeconds = 7 * 24 * 60 * 60,',
  '    Verbose            = true,',
  '    SkipPrepass        = false,',
  '    SkipSaveInstance   = false,',
  '}',
  '',
  'usiprepass(Options, PrepassOptions)',
  '',
].join('\n');

const ORIGIN_LABEL: Record<Origin, string> = {
  studio: 'Studio',
  ai: 'AI เขียน',
  manual: 'เขียนเอง',
};

const ORIGIN_STYLE: Record<Origin, string> = {
  studio: 'border-emerald-500/30 bg-emerald-500/15 text-emerald-300',
  ai: 'border-violet-500/30 bg-violet-500/15 text-violet-300',
  manual: 'border-amber-500/30 bg-amber-500/15 text-amber-300',
};

function formatBytes(n: number): string {
  if (n < 1024) return `${n} B`;
  return `${(n / 1024).toFixed(1)} KB`;
}

function formatWhen(iso: string): string {
  const d = new Date(iso);
  if (Number.isNaN(d.getTime())) return iso;
  return d.toLocaleString('th-TH', { dateStyle: 'short', timeStyle: 'short' });
}

function OriginBadge({ origin }: { origin: Origin }) {
  return (
    <span
      className={`shrink-0 whitespace-nowrap rounded border px-1 py-px text-[9.5px] font-medium ${ORIGIN_STYLE[origin] ?? ORIGIN_STYLE.manual}`}
    >
      {ORIGIN_LABEL[origin] ?? origin}
    </span>
  );
}

const iconBtn =
  'grid size-7 shrink-0 place-items-center rounded-md border border-[var(--line-strong)] text-[var(--muted)] hover:text-[var(--text)]';
const textBtn =
  'inline-flex h-7 shrink-0 items-center gap-1 whitespace-nowrap rounded-md border border-[var(--line-strong)] px-2 text-[11px] text-[var(--muted)] hover:text-[var(--text)]';

export function ScriptStorePanel({ chatId, open, onClose }: ScriptStorePanelProps) {
  const base = `/api/chats/${encodeURIComponent(chatId)}/scripts`;

  const [items, setItems] = React.useState<ScriptItem[]>([]);
  const [query, setQuery] = React.useState('');
  const [originFilter, setOriginFilter] = React.useState<'all' | Origin>('all');
  const [loading, setLoading] = React.useState(false);
  const [error, setError] = React.useState('');
  const [selected, setSelected] = React.useState<ScriptDetail | null>(null);
  const [copied, setCopied] = React.useState(false);

  // แก้ไข / เพิ่มใหม่
  const [mode, setMode] = React.useState<'view' | 'edit' | 'new'>('view');
  const [draftName, setDraftName] = React.useState('');
  const [draftSource, setDraftSource] = React.useState('');
  const [saving, setSaving] = React.useState(false);

  // ประวัติเวอร์ชัน
  const [showVersions, setShowVersions] = React.useState(false);
  const [versions, setVersions] = React.useState<VersionItem[]>([]);
  const [preview, setPreview] = React.useState<VersionDetail | null>(null);

  const load = React.useCallback(async () => {
    setLoading(true);
    setError('');
    try {
      const res = await apiFetch<{ items: ScriptItem[] }>(base);
      setItems(res.items || []);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  }, [base]);

  React.useEffect(() => {
    if (open) {
      setSelected(null);
      setMode('view');
      setShowVersions(false);
      setPreview(null);
      void load();
    }
  }, [open, load]);

  React.useEffect(() => {
    if (!open) return;
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape') onClose();
    };
    window.addEventListener('keydown', onKey);
    return () => window.removeEventListener('keydown', onKey);
  }, [open, onClose]);

  const loadVersions = async (path: string) => {
    try {
      const res = await apiFetch<{ items: VersionItem[] }>(
        `${base}/versions?path=${encodeURIComponent(path)}`
      );
      setVersions(res.items || []);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const openScript = async (path: string) => {
    setMode('view');
    setPreview(null);
    try {
      const res = await apiFetch<ScriptDetail>(`${base}/read?path=${encodeURIComponent(path)}`);
      setSelected(res);
      if (showVersions) void loadVersions(path);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const toggleVersions = () => {
    if (!selected) return;
    const next = !showVersions;
    setShowVersions(next);
    setPreview(null);
    if (next) void loadVersions(selected.path);
  };

  const openVersion = async (v: number) => {
    if (!selected) return;
    try {
      const res = await apiFetch<VersionDetail>(
        `${base}/read?path=${encodeURIComponent(selected.path)}&version=${v}`
      );
      setPreview(res);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const startNew = () => {
    setSelected(null);
    setPreview(null);
    setShowVersions(false);
    setDraftName('');
    setDraftSource('');
    setMode('new');
  };

  const startUsiTemplate = () => {
    setSelected(null);
    setPreview(null);
    setShowVersions(false);
    setDraftName('UltimateSaveInstance');
    setDraftSource(USI_TEMPLATE);
    setMode('new');
  };

  const startEdit = () => {
    if (!selected) return;
    setDraftName(selected.name);
    setDraftSource(selected.source);
    setMode('edit');
  };

  const saveDraft = async () => {
    if (!draftSource.trim()) {
      setError('ต้องใส่โค้ดก่อนบันทึก');
      return;
    }
    if (mode === 'new' && !draftName.trim()) {
      setError('ต้องตั้งชื่อสคริปต์');
      return;
    }
    setSaving(true);
    setError('');
    try {
      const body =
        mode === 'edit' && selected
          ? {
              path: selected.path,
              name: selected.name,
              className: selected.className,
              source: draftSource,
              origin: selected.origin === 'ai' ? 'ai' : 'manual',
            }
          : { name: draftName.trim(), source: draftSource, origin: 'manual' };
      const res = await apiFetch<{ path: string }>(base, {
        method: 'POST',
        body: JSON.stringify(body),
      });
      await load();
      setMode('view');
      await openScript(res.path);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setSaving(false);
    }
  };

  const restoreVersion = async () => {
    if (!selected || !preview) return;
    setSaving(true);
    try {
      await apiFetch(base, {
        method: 'POST',
        body: JSON.stringify({
          path: selected.path,
          name: selected.name,
          className: selected.className,
          source: preview.source,
          origin: selected.origin === 'ai' ? 'ai' : 'manual',
        }),
      });
      await load();
      setPreview(null);
      await openScript(selected.path);
      await loadVersions(selected.path);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setSaving(false);
    }
  };

  const deleteSelected = async () => {
    if (!selected) return;
    if (!window.confirm(`ลบ "${selected.name}" และประวัติเวอร์ชันทั้งหมด?`)) return;
    try {
      await apiFetch(`${base}?path=${encodeURIComponent(selected.path)}`, { method: 'DELETE' });
      setSelected(null);
      setShowVersions(false);
      await load();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  if (!open) return null;

  const q = query.trim().toLowerCase();
  const shown = items.filter(
    (i) =>
      (originFilter === 'all' || i.origin === originFilter) &&
      (!q || i.path.toLowerCase().includes(q) || i.className.toLowerCase().includes(q))
  );
  const counts = {
    all: items.length,
    studio: items.filter((i) => i.origin === 'studio').length,
    ai: items.filter((i) => i.origin === 'ai').length,
    manual: items.filter((i) => i.origin === 'manual').length,
  };
  const canEdit = selected ? selected.origin !== 'studio' : false;
  const shownSource = preview ? preview.source : selected?.source || '';

  return (
    <div
      className="fixed inset-0 z-50 flex items-center justify-center bg-black/60 p-2 md:p-3"
      onClick={(e) => {
        if (e.target === e.currentTarget) onClose();
      }}
    >
      <div className="flex h-[92dvh] w-full max-w-5xl md:h-[88vh] flex-col overflow-hidden rounded-xl border border-[var(--line-strong)] bg-[var(--side-solid)] shadow-2xl">
        {/* Header: มือถือ = แถว 1 ชื่อ+ปุ่มปิด, แถว 2 ปุ่มคำสั่ง; เดสก์ท็อป = แถวเดียว */}
        <div className="flex flex-wrap items-center gap-2 border-b border-[var(--line)] p-3">
          <div className="order-1 flex min-w-0 flex-1 flex-nowrap items-center gap-1.5 overflow-hidden text-[13px] font-semibold text-[var(--text)] md:gap-2 md:text-sm">
            <FileCode2 className="size-4 shrink-0 text-sky-300" />
            <span className="shrink-0 whitespace-nowrap">ที่เก็บสคริปต์</span>
            <span className="shrink-0 whitespace-nowrap font-mono text-[11px] font-normal text-[var(--faint)]">
              {items.length}
              <span className="max-md:hidden"> ตัว</span>
            </span>
          </div>
          <button
            type="button"
            onClick={onClose}
            title="ปิด"
            aria-label="ปิด"
            className="order-2 grid size-9 shrink-0 place-items-center rounded-md border border-[var(--line-strong)] text-[var(--muted)] hover:text-[var(--text)] md:order-3 md:size-7"
          >
            <X className="size-4 md:size-3.5" />
          </button>
          <div className="order-3 flex w-full flex-wrap items-center gap-1.5 md:order-2 md:w-auto">
            <button type="button" onClick={startNew} className={textBtn}>
              <Plus className="size-3" /> เพิ่ม<span className="max-md:hidden">สคริปต์</span>
            </button>
            <button
              type="button"
              onClick={startUsiTemplate}
              title="เพิ่มเทมเพลต UltimateSaveInstance"
              className={textBtn}
            >
              <FileCode2 className="size-3" /> SaveInstance
            </button>
            <button type="button" onClick={() => void load()} title="รีเฟรช" className={iconBtn}>
              <RefreshCw className={loading ? 'size-3 animate-spin' : 'size-3'} />
            </button>
            {items.length > 0 && (
              <>
                <a href={scriptsExportUrl(chatId, 'lua')} download className={textBtn}>
                  <Download className="size-3" /> <span className="max-md:hidden">ทั้งหมด</span> .lua
                </a>
                <a
                  href={scriptsExportUrl(chatId, 'json')}
                  download
                  className={textBtn + ' max-md:hidden'}
                >
                  <Download className="size-3" /> .json
                </a>
              </>
            )}
          </div>
        </div>

        {error && (
          <div className="flex items-center justify-between px-3 pt-2 text-xs text-red-400">
            <span>{error}</span>
            <button type="button" onClick={() => setError('')} className="text-[var(--faint)]">
              <X className="size-3" />
            </button>
          </div>
        )}

        <div className="flex min-h-0 flex-1 max-md:flex-col">
          {/* รายการ */}
          <div className="flex w-[38%] min-w-0 flex-col border-r border-[var(--line)] max-md:h-2/5 max-md:w-full max-md:border-b max-md:border-r-0">
            <div className="flex flex-wrap gap-1 border-b border-[var(--line)] px-2.5 py-2 text-[10.5px]">
              {(
                [
                  ['all', 'ทั้งหมด'],
                  ['studio', 'Studio'],
                  ['ai', 'AI เขียน'],
                  ['manual', 'เขียนเอง'],
                ] as const
              ).map(([key, label]) => (
                <button
                  key={key}
                  type="button"
                  onClick={() => setOriginFilter(key)}
                  className={
                    'rounded-full border px-2 py-0.5 ' +
                    (originFilter === key
                      ? 'border-sky-500/40 bg-sky-500/15 text-sky-300'
                      : 'border-[var(--line-strong)] text-[var(--muted)] hover:text-[var(--text)]')
                  }
                >
                  {label} {counts[key]}
                </button>
              ))}
            </div>
            <div className="flex items-center gap-1.5 border-b border-[var(--line)] px-2.5 py-2">
              <Search className="size-3 text-[var(--faint)]" />
              <input
                value={query}
                onChange={(e) => setQuery(e.target.value)}
                placeholder="ค้นหาชื่อ / พาธ / คลาส"
                className="w-full bg-transparent text-xs text-[var(--text)] outline-none placeholder:text-[var(--faint)]"
              />
            </div>
            <div className="min-h-0 flex-1 overflow-y-auto">
              {items.length === 0 && !loading ? (
                <div className="p-5 text-center text-xs leading-6 text-[var(--faint)]">
                  ยังไม่มีสคริปต์ในที่เก็บ
                  <br />
                  • กดปุ่ม <b>เก็บ</b> ใต้โค้ดที่ AI เขียนในแชท
                  <br />
                  • กด <b>เพิ่มสคริปต์</b> เพื่อวางโค้ดเอง
                  <br />
                  • หรือกด <b>Send Scripts</b> ใน Roblox Studio
                </div>
              ) : (
                shown.map((it) => (
                  <button
                    key={it.path}
                    type="button"
                    onClick={() => void openScript(it.path)}
                    className={
                      'block w-full border-b border-[var(--line)] px-2.5 py-1.5 text-left hover:bg-[var(--panel)] ' +
                      (selected?.path === it.path ? 'bg-[var(--panel)]' : '')
                    }
                  >
                    <div className="flex items-center justify-between gap-2">
                      <span className="truncate text-xs font-medium text-[var(--text)]">{it.name}</span>
                      <OriginBadge origin={it.origin} />
                    </div>
                    <div className="truncate font-mono text-[10px] text-[var(--faint)]">{it.path}</div>
                    <div className="text-[10px] text-[var(--faint)]">
                      {it.className} · {formatBytes(it.bytes)} · {it.versions} เวอร์ชัน
                    </div>
                  </button>
                ))
              )}
            </div>
          </div>

          {/* ส่วนอ่าน / แก้ไข */}
          <div className="flex min-h-0 min-w-0 flex-1 flex-col">
            {mode === 'new' || mode === 'edit' ? (
              <>
                <div className="flex items-center justify-between gap-2 border-b border-[var(--line)] px-3 py-2">
                  {mode === 'new' ? (
                    <input
                      value={draftName}
                      onChange={(e) => setDraftName(e.target.value)}
                      placeholder="ชื่อสคริปต์ เช่น DoorHandler"
                      className="w-full rounded-md border border-[var(--line-strong)] bg-[var(--bg)] px-2 py-1 text-xs text-[var(--text)] outline-none"
                    />
                  ) : (
                    <div className="truncate text-xs font-semibold text-[var(--text)]">
                      แก้ไข: {selected?.name}
                    </div>
                  )}
                  <div className="flex shrink-0 items-center gap-1.5">
                    <button
                      type="button"
                      disabled={saving}
                      onClick={() => void saveDraft()}
                      className="inline-flex h-7 items-center gap-1 rounded-md border border-emerald-500/30 bg-emerald-500/15 px-2.5 text-[11px] font-medium text-emerald-300 disabled:opacity-50"
                    >
                      <Check className="size-3" /> บันทึก
                    </button>
                    <button type="button" onClick={() => setMode('view')} className={textBtn}>
                      ยกเลิก
                    </button>
                  </div>
                </div>
                <textarea
                  value={draftSource}
                  onChange={(e) => setDraftSource(e.target.value)}
                  spellCheck={false}
                  placeholder="วางหรือเขียนโค้ด Lua ที่นี่"
                  className="min-h-0 flex-1 resize-none bg-transparent p-3 font-mono text-[11px] leading-5 text-[var(--text)] outline-none select-text"
                />
              </>
            ) : selected ? (
              <>
                <div className="flex items-center justify-between gap-2 border-b border-[var(--line)] px-3 py-2">
                  <div className="min-w-0">
                    <div className="flex items-center gap-1.5">
                      <span className="min-w-0 truncate text-xs font-semibold text-[var(--text)]">
                        {selected.name}
                      </span>
                      <OriginBadge origin={selected.origin} />
                      <span className="font-mono text-[10px] text-[var(--faint)]">
                        v{preview ? preview.version : selected.version}
                      </span>
                    </div>
                    <div className="truncate font-mono text-[10px] text-[var(--faint)]">
                      {selected.path}
                    </div>
                  </div>
                  <div className="flex shrink-0 items-center gap-1.5">
                    <button
                      type="button"
                      onClick={toggleVersions}
                      title="ประวัติเวอร์ชัน"
                      className={
                        iconBtn + (showVersions ? ' bg-[var(--panel)] text-[var(--text)]' : '')
                      }
                    >
                      <History className="size-3" />
                    </button>
                    {canEdit && (
                      <button type="button" onClick={startEdit} title="แก้ไข" className={iconBtn}>
                        <Pencil className="size-3" />
                      </button>
                    )}
                    <button
                      type="button"
                      onClick={() =>
                        copyText(shownSource).then(() => {
                          setCopied(true);
                          window.setTimeout(() => setCopied(false), 1200);
                        })
                      }
                      title="คัดลอกโค้ด"
                      className={iconBtn}
                    >
                      {copied ? <Check className="size-3 text-emerald-400" /> : <Copy className="size-3" />}
                    </button>
                    <a
                      href={scriptDownloadUrl(chatId, selected.path)}
                      download
                      title="ดาวน์โหลด .lua (เวอร์ชันล่าสุด)"
                      className={iconBtn}
                    >
                      <Download className="size-3" />
                    </a>
                    <button
                      type="button"
                      onClick={() => void deleteSelected()}
                      title="ลบ"
                      className={iconBtn + ' hover:text-red-400'}
                    >
                      <Trash2 className="size-3" />
                    </button>
                  </div>
                </div>

                {preview && (
                  <div className="flex items-center justify-between gap-2 border-b border-amber-500/20 bg-amber-500/10 px-3 py-1.5 text-[11px] text-amber-200">
                    <span>
                      กำลังดูเวอร์ชัน {preview.version} · {formatWhen(preview.createdAt)}
                    </span>
                    <span className="flex items-center gap-1.5">
                      {canEdit && (
                        <button
                          type="button"
                          disabled={saving}
                          onClick={() => void restoreVersion()}
                          className="rounded border border-amber-400/40 px-2 py-0.5 hover:bg-amber-400/15 disabled:opacity-50"
                        >
                          ย้อนกลับเป็นเวอร์ชันนี้
                        </button>
                      )}
                      <button
                        type="button"
                        onClick={() => setPreview(null)}
                        className="rounded border border-amber-400/40 px-2 py-0.5 hover:bg-amber-400/15"
                      >
                        กลับล่าสุด
                      </button>
                    </span>
                  </div>
                )}

                <div className="flex min-h-0 flex-1">
                  <pre className="min-h-0 min-w-0 flex-1 overflow-auto p-3 font-mono text-[11px] leading-5 text-[var(--text)] select-text">
                    {shownSource || '-- (ว่าง)'}
                  </pre>
                  {showVersions && (
                    <div className="w-44 shrink-0 overflow-y-auto border-l border-[var(--line)]">
                      <div className="border-b border-[var(--line)] px-2.5 py-1.5 text-[10.5px] font-semibold text-[var(--muted)]">
                        ประวัติเวอร์ชัน
                      </div>
                      {versions.map((v) => (
                        <button
                          key={v.version}
                          type="button"
                          onClick={() => void openVersion(v.version)}
                          className={
                            'block w-full border-b border-[var(--line)] px-2.5 py-1.5 text-left hover:bg-[var(--panel)] ' +
                            (preview?.version === v.version ? 'bg-[var(--panel)]' : '')
                          }
                        >
                          <div className="flex items-center justify-between gap-1">
                            <span className="font-mono text-[11px] text-[var(--text)]">v{v.version}</span>
                            <OriginBadge origin={v.origin} />
                          </div>
                          <div className="text-[10px] text-[var(--faint)]">
                            {formatWhen(v.createdAt)} · {formatBytes(v.bytes)}
                          </div>
                        </button>
                      ))}
                    </div>
                  )}
                </div>
              </>
            ) : (
              <div className="flex flex-1 items-center justify-center text-xs text-[var(--faint)]">
                เลือกสคริปต์ทางซ้ายเพื่ออ่าน หรือกด “เพิ่มสคริปต์”
              </div>
            )}
          </div>
        </div>
      </div>
    </div>
  );
}
