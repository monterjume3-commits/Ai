import * as React from 'react';
import { Brain, Check, Loader2, Plus, RefreshCw, Trash2, User, Bot } from 'lucide-react';
import { Button, SegmentedControl, cn } from '../framework/primitives';
import { apiFetch, formatThaiShortDate } from '../lib/api';
import type { MemoryRecord } from '../types/app';

const KIND_OPTIONS = [
  { value: 'note', label: 'โน้ต' },
  { value: 'fact', label: 'ข้อเท็จจริง' },
  { value: 'preference', label: 'ความชอบ' },
  { value: 'remote', label: 'Remote' },
  { value: 'script', label: 'สคริปต์' },
] as const;

type KindValue = (typeof KIND_OPTIONS)[number]['value'];

function scopeLabel(scope: string): string {
  if (scope === 'global') return 'ทุกเกม';
  if (scope.startsWith('place:')) return `เกม ${scope.slice(6)}`;
  return scope;
}

export function MemoryPanel({ onNotice }: { onNotice: (msg: string) => void }) {
  const [items, setItems] = React.useState<MemoryRecord[]>([]);
  const [enabled, setEnabled] = React.useState(true);
  const [loading, setLoading] = React.useState(false);
  const [error, setError] = React.useState<string | null>(null);
  const [scopeFilter, setScopeFilter] = React.useState('all');
  const [query, setQuery] = React.useState('');
  const [busyId, setBusyId] = React.useState<string | null>(null);
  const [confirmId, setConfirmId] = React.useState<string | null>(null);
  const [confirmClear, setConfirmClear] = React.useState(false);

  // Add form
  const [title, setTitle] = React.useState('');
  const [content, setContent] = React.useState('');
  const [kind, setKind] = React.useState<KindValue>('note');
  const [newScope, setNewScope] = React.useState('global');
  const [saving, setSaving] = React.useState(false);

  const load = React.useCallback(async () => {
    setLoading(true);
    setError(null);
    try {
      const res = await apiFetch<{ enabled: boolean; memories: MemoryRecord[] }>('/api/memories');
      setItems(res.memories || []);
      setEnabled(res.enabled !== false);
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setLoading(false);
    }
  }, []);

  React.useEffect(() => {
    void load();
  }, [load]);

  const scopes = React.useMemo(() => {
    const set = new Set<string>(['global']);
    for (const m of items) set.add(m.scope);
    return Array.from(set);
  }, [items]);

  const visible = React.useMemo(() => {
    const q = query.trim().toLowerCase();
    return items.filter((m) => {
      if (scopeFilter !== 'all' && m.scope !== scopeFilter) return false;
      if (!q) return true;
      return m.title.toLowerCase().includes(q) || m.content.toLowerCase().includes(q);
    });
  }, [items, scopeFilter, query]);

  const toggleEnabled = async () => {
    const next = !enabled;
    setEnabled(next);
    try {
      await apiFetch('/api/memory/enabled', {
        method: 'PATCH',
        body: JSON.stringify({ enabled: next }),
      });
      onNotice(next ? 'เปิดความจำของ AI แล้ว' : 'ปิดความจำของ AI แล้ว (โน้ตยังอยู่ แต่จะไม่ถูกส่งให้ AI)');
    } catch (e) {
      setEnabled(!next);
      setError(e instanceof Error ? e.message : String(e));
    }
  };

  const handleAdd = async () => {
    if (!title.trim() || !content.trim()) return;
    setSaving(true);
    setError(null);
    try {
      await apiFetch('/api/memories', {
        method: 'POST',
        body: JSON.stringify({ title, content, kind, scope: newScope }),
      });
      setTitle('');
      setContent('');
      onNotice('บันทึกโน้ตแล้ว');
      await load();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async (id: string) => {
    if (confirmId !== id) {
      setConfirmId(id);
      return;
    }
    setBusyId(id);
    setError(null);
    try {
      await apiFetch(`/api/memories/${encodeURIComponent(id)}`, { method: 'DELETE' });
      setItems((prev) => prev.filter((m) => m.id !== id));
      onNotice('ลบโน้ตแล้ว');
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setBusyId(null);
      setConfirmId(null);
    }
  };

  const handleClearScope = async () => {
    if (scopeFilter === 'all') return;
    if (!confirmClear) {
      setConfirmClear(true);
      return;
    }
    setError(null);
    try {
      const res = await apiFetch<{ deleted?: number }>(
        `/api/memories?scope=${encodeURIComponent(scopeFilter)}`,
        { method: 'DELETE' }
      );
      onNotice(`ล้างแล้ว ${res.deleted ?? 0} โน้ต`);
      await load();
    } catch (e) {
      setError(e instanceof Error ? e.message : String(e));
    } finally {
      setConfirmClear(false);
    }
  };

  return (
    <div className="space-y-4">
      {/* Header + enable switch */}
      <div className="flex flex-wrap items-center justify-between gap-3 rounded-2xl border border-[var(--line-strong)] bg-[var(--card)] p-4">
        <div className="flex items-center gap-3">
          <Brain className="size-5 text-[var(--accent)]" />
          <div>
            <div className="text-sm font-semibold text-[var(--text)]">ความจำถาวรของ AI</div>
            <div className="text-[11px] text-[var(--faint)]">
              โน้ตเก็บในเครื่องนี้เท่านั้น ไม่ส่งออกไปที่อื่น
            </div>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <Button size="sm" variant="ghost" onClick={() => void load()} disabled={loading}>
            {loading ? <Loader2 className="size-3.5 animate-spin" /> : <RefreshCw className="size-3.5" />}
          </Button>
          <Button size="sm" variant={enabled ? 'accent' : 'secondary'} onClick={() => void toggleEnabled()}>
            <span>{enabled ? 'เปิดอยู่' : 'ปิดอยู่'}</span>
          </Button>
        </div>
      </div>

      {error && (
        <div className="rounded-xl border border-red-500/30 bg-red-500/10 px-3 py-2 text-xs text-red-300">
          {error}
        </div>
      )}

      {/* Add form */}
      <div className="space-y-3 rounded-2xl border border-[var(--line-strong)] bg-[var(--card)] p-4">
        <div className="text-xs font-semibold text-[var(--muted)]">
          เพิ่มโน้ตของคุณเอง (AI จะแก้หรือลบไม่ได้)
        </div>
        <input
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          maxLength={80}
          placeholder="หัวข้อ เช่น ภาษาที่ใช้ตอบ"
          className="h-9 w-full rounded-lg border border-[var(--line-strong)] bg-[var(--bg)] px-3 text-xs text-[var(--text)]"
        />
        <textarea
          value={content}
          onChange={(e) => setContent(e.target.value)}
          maxLength={1200}
          rows={3}
          placeholder="เนื้อหา (ห้ามใส่ API key / token / รหัสผ่าน)"
          className="w-full rounded-lg border border-[var(--line-strong)] bg-[var(--bg)] px-3 py-2 text-xs text-[var(--text)]"
        />
        <div className="flex flex-wrap items-center gap-2">
          <SegmentedControl
            ariaLabel="ชนิดโน้ต"
            value={kind}
            onChange={setKind}
            options={KIND_OPTIONS.map((k) => ({ value: k.value, label: k.label }))}
          />
          <select
            value={newScope}
            onChange={(e) => setNewScope(e.target.value)}
            className="h-8 rounded-lg border border-[var(--line-strong)] bg-[var(--bg)] px-2 text-xs text-[var(--text)]"
          >
            {scopes.map((s) => (
              <option key={s} value={s}>
                {scopeLabel(s)}
              </option>
            ))}
          </select>
          <Button
            size="sm"
            variant="primary"
            className="ml-auto"
            onClick={() => void handleAdd()}
            disabled={saving || !title.trim() || !content.trim()}
          >
            {saving ? <Loader2 className="size-3.5 animate-spin" /> : <Plus className="size-3.5" />}
            <span>เพิ่มโน้ต</span>
          </Button>
        </div>
      </div>

      {/* Filters */}
      <div className="flex flex-wrap items-center gap-2">
        <select
          value={scopeFilter}
          onChange={(e) => {
            setScopeFilter(e.target.value);
            setConfirmClear(false);
          }}
          className="h-8 rounded-lg border border-[var(--line-strong)] bg-[var(--bg)] px-2 text-xs text-[var(--text)]"
        >
          <option value="all">ทุกขอบเขต ({items.length})</option>
          {scopes.map((s) => (
            <option key={s} value={s}>
              {scopeLabel(s)} ({items.filter((m) => m.scope === s).length})
            </option>
          ))}
        </select>
        <input
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          placeholder="ค้นหาโน้ต"
          className="h-8 min-w-0 flex-1 rounded-lg border border-[var(--line-strong)] bg-[var(--bg)] px-3 text-xs text-[var(--text)]"
        />
        {scopeFilter !== 'all' && visible.length > 0 && (
          <Button size="sm" variant="danger" onClick={() => void handleClearScope()}>
            <Trash2 className="size-3.5" />
            <span>{confirmClear ? 'กดอีกครั้งเพื่อยืนยันล้างทั้งหมด' : 'ล้างขอบเขตนี้'}</span>
          </Button>
        )}
      </div>

      {/* List */}
      {visible.length === 0 ? (
        <div className="rounded-2xl border border-dashed border-[var(--line-strong)] p-6 text-center text-xs text-[var(--faint)]">
          {loading ? 'กำลังโหลด…' : items.length === 0 ? 'ยังไม่มีโน้ต' : 'ไม่พบโน้ตที่ตรงกับตัวกรอง'}
        </div>
      ) : (
        <ul className="space-y-2">
          {visible.map((m) => {
            const mine = m.source === 'user';
            return (
              <li
                key={m.id}
                className="rounded-xl border border-[var(--line-strong)] bg-[var(--card)] p-3"
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0">
                    <div className="truncate text-xs font-semibold text-[var(--text)]">{m.title}</div>
                    <div className="mt-1 flex flex-wrap items-center gap-1.5 text-[10.5px] text-[var(--faint)]">
                      <span
                        className={cn(
                          'inline-flex items-center gap-1 rounded-md px-1.5 py-0.5',
                          mine ? 'bg-sky-500/15 text-sky-300' : 'bg-violet-500/15 text-violet-300'
                        )}
                      >
                        {mine ? <User className="size-3" /> : <Bot className="size-3" />}
                        {mine ? 'คุณเขียน' : 'AI เขียน'}
                      </span>
                      <span>{m.kind}</span>
                      <span>·</span>
                      <span>{scopeLabel(m.scope)}</span>
                      <span>·</span>
                      <span>{formatThaiShortDate(m.updated_at)}</span>
                      {m.hits > 0 && (
                        <>
                          <span>·</span>
                          <span>ใช้ {m.hits} ครั้ง</span>
                        </>
                      )}
                    </div>
                  </div>
                  <Button
                    size="sm"
                    variant={confirmId === m.id ? 'danger' : 'ghost'}
                    onClick={() => void handleDelete(m.id)}
                    disabled={busyId === m.id}
                  >
                    {busyId === m.id ? (
                      <Loader2 className="size-3.5 animate-spin" />
                    ) : confirmId === m.id ? (
                      <Check className="size-3.5" />
                    ) : (
                      <Trash2 className="size-3.5" />
                    )}
                    {confirmId === m.id && <span>ยืนยันลบ</span>}
                  </Button>
                </div>
                <p className="mt-2 whitespace-pre-wrap break-words text-xs leading-relaxed text-[var(--muted)]">
                  {m.content}
                </p>
              </li>
            );
          })}
        </ul>
      )}
    </div>
  );
}
