import { useEffect, useRef, useState } from 'react';
import { invoke } from '@tauri-apps/api/core';
import type { Locale } from './i18n';
import { Select } from './Select';
import './history.css';

type Status = 'checking' | 'reserved' | 'unknown' | 'not_sent' | 'received' | 'user_confirmed' | 'cancelled';
type Filter = '' | 'received' | 'unknown' | 'not_sent' | 'cancelled' | 'checking';
type Target = { version: number; target: string; title: string | null; project_id: string | null; project_name: string | null; due: number | null };
type HistoryRecord = Target & { id: string; updated_at: number; status: Status; preview: string };
type Attempt = { id: string; version: number; started_at: number | null; reserved_at: number | null; ended_at: number | null; status: Status; reason: string | null; queue_id: string | null };
type Page<T> = { items: T[]; more: boolean };
type Detail = { record: HistoryRecord; message: Target & { body: string }; attempts: Page<Attempt> };
const PAGE = 50;

const copy = {
  zh: {
    title: '发送历史', back: '← 返回主页', backList: '← 返回历史', open: '发送历史',
    note: '仅记录 Pacer 发起的操作，正文存于本机当前账号。最后一次记录更新满 90 天自动清理历史，不解除未决投递锁。',
    policy: '仅本机 · 保留 90 天', detailsLabel: '投递详情', emptyTitle: '暂无发送历史', emptyFiltered: '没有匹配的记录',
    compactStatuses: { checking: '核对中', reserved: '送达待确认', unknown: '送达待确认', not_sent: '发送前失败', received: '已入队', user_confirmed: '用户确认接收', cancelled: '已取消' },
    executionNote: '已入队不代表开始或完成。执行结果暂无法核实，请查看原对话。',
    filter: '按投递状态筛选', filters: { '': '全部', received: '已确认接收', unknown: '送达待确认', not_sent: '发送前失败', cancelled: '已取消', checking: '核对中' },
    statuses: { checking: '正在核对', reserved: '送达待确认', unknown: '送达待确认', not_sent: '发送前失败 · 未投递', received: '原生队列已接收', user_confirmed: '用户确认已接收', cancelled: '已取消 · 未投递' },
    execution: '执行状态', unknownExecution: '未知 · 未取得可信轮次状态', notApplicable: '不适用（未投递）',
    delivery: '投递状态', project: '项目', target: '对话', projectId: '项目 ID', targetId: '对话 ID', unknownTarget: '名称未核实',
    unknownProject: '项目未核实', planned: '计划时间', last: '记录更新时间', message: '完整消息正文',
    timeline: '尝试与确认记录', attempt: '尝试 ID', version: '消息版本', check: '开始核对', reservation: '持久化投递预约',
    end: '结果记录时间', queue: 'Codex 原生队列 ID', reason: '原因', bodyVersion: '查看该版本正文',
    latest: '返回最新版本', first: '上一页', next: '下一页', page: '第', pageSuffix: '页',
    empty: '从历史功能启用后开始记录，旧记录不会补录。', emptyFilterHint: '试试选择其他投递状态。', loading: '正在加载历史…',
    error: '无法确认当前账号或读取记录。历史已隐藏。', retry: '重新读取', noTime: '无记录',
    timeoutBefore: '入队前核对超时，本次未投递。',
    timeoutUnknown: '投递尝试期间超时，未取得接收证据。不会自动重发。',
    reasons: {
      receipt_not_recorded: '上次退出或切换账号前未保存接收证据；不会自动重发。',
      check_interrupted: '上次核对中断，未提交投递预约。',
      read_failed: '请求读取失败', queue_rpc_error: 'Codex 入队接口返回错误，接收仍待确认。', queue_receipt_mismatch: '入队回执无法精确匹配，接收仍待确认。', network_error: '网络连接失败', rate_limited: '请求受限',
      service_unavailable: '服务暂不可用', cli_unavailable: '读取工具不可用', in_progress: '其他读取正在进行',
      quota_unavailable: '额度数据不可用', quota: '额度不足', guard: '额度保护', target: '目标无法核实',
      stale: '核对结果失效', changed: '任务或账号状态变化', login: '登录状态不符',
      workspace: '工作区不唯一', identity_unavailable: '身份无法确认', desktop_changed: '桌面实例变化',
      desktop_unavailable: '桌面不可用', desktop_index: '桌面索引不可用', storage_error: '本地存储异常',
      unknown: '没有可信接收证据', conflict: '任务状态冲突', other: '其他未分类原因',
    } as Record<string, string>,
  },
  en: {
    title: 'Send history', back: '← Home', backList: '← History', open: 'Send history',
    note: 'Only Pacer operations are recorded. Full text stays on this device under the current account. History expires 90 days after its last update without releasing unresolved delivery locks.',
    policy: 'On-device · 90-day history', detailsLabel: 'Delivery details', emptyTitle: 'No send history yet', emptyFiltered: 'No matching records',
    compactStatuses: { checking: 'Checking', reserved: 'Unconfirmed', unknown: 'Unconfirmed', not_sent: 'Not sent', received: 'Queued', user_confirmed: 'User confirmed', cancelled: 'Cancelled' },
    executionNote: 'Queued does not mean started or completed. Execution cannot yet be verified; check the original conversation.',
    filter: 'Filter by delivery status', filters: { '': 'All', received: 'Received', unknown: 'Unconfirmed delivery', not_sent: 'Failed before sending', cancelled: 'Cancelled', checking: 'Checking' },
    statuses: { checking: 'Checking', reserved: 'Unconfirmed delivery', unknown: 'Unconfirmed delivery', not_sent: 'Failed before sending · not sent', received: 'Accepted by native queue', user_confirmed: 'Received (user confirmed)', cancelled: 'Cancelled · not sent' },
    execution: 'Execution', unknownExecution: 'Unknown · no verified turn status', notApplicable: 'Not applicable (not sent)',
    delivery: 'Delivery', project: 'Project', target: 'Conversation', projectId: 'Project ID', targetId: 'Conversation ID', unknownTarget: 'Name unverified',
    unknownProject: 'Project unverified', planned: 'Scheduled for', last: 'Last recorded update', message: 'Full message',
    timeline: 'Attempts and confirmations', attempt: 'Attempt ID', version: 'Message version', check: 'Started checks',
    reservation: 'Durable reservation', end: 'Result recorded', queue: 'Codex native queue ID', reason: 'Reason',
    bodyVersion: 'View this version', latest: 'View latest version', first: 'Previous', next: 'Next', page: 'Page', pageSuffix: '',
    empty: 'History starts when this feature is enabled. Earlier records are not reconstructed.', emptyFilterHint: 'Choose another delivery status.', loading: 'Loading history…',
    error: 'Could not verify the current account or read records. History is hidden.', retry: 'Reload', noTime: 'Not recorded',
    timeoutBefore: 'Checks timed out before queue submission; this attempt was not sent.',
    timeoutUnknown: 'Delivery attempt timed out without a receipt. Pacer will not resend automatically.',
    reasons: {
      receipt_not_recorded: 'No receipt was recorded before restart or account change. No automatic resend.',
      check_interrupted: 'Previous checks were interrupted before a reservation was committed.',
      read_failed: 'Request failed', queue_rpc_error: 'Codex queue RPC returned an error; delivery remains unconfirmed.', queue_receipt_mismatch: 'Queue receipt did not match exactly; delivery remains unconfirmed.', network_error: 'Network connection failed', rate_limited: 'Rate limited',
      service_unavailable: 'Service unavailable', cli_unavailable: 'Reader unavailable', in_progress: 'Another read is in progress',
      quota_unavailable: 'Quota unavailable', quota: 'Insufficient quota', guard: 'Quota protection', target: 'Target unverified',
      stale: 'Checks became stale', changed: 'Task or account changed', login: 'Login mismatch',
      workspace: 'Ambiguous workspace', identity_unavailable: 'Identity unverified', desktop_changed: 'Desktop changed',
      desktop_unavailable: 'Desktop unavailable', desktop_index: 'Desktop index unavailable', storage_error: 'Storage error',
      unknown: 'No verified receipt', conflict: 'Task conflict', other: 'Other unclassified reason',
    } as Record<string, string>,
  },
};

export const historyLabel = (locale: Locale) => copy[locale].open;

export function HistoryIcon({ size = 16 }: { size?: number }) {
  return (
    <svg viewBox="0 0 24 24" width={size} height={size} fill="none" stroke="currentColor"
      strokeWidth="1.8" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
      <path d="M3 11a9 9 0 1 1 2.25 6M3 5v6h6" />
      <path d="M12 7v5l3 2" />
    </svg>
  );
}

function ForwardIcon() {
  return <svg viewBox="0 0 16 16" width="14" height="14" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round" aria-hidden="true"><path d="m6 4 4 4-4 4" /></svg>;
}

export function HistoryPanel({ epoch, locale, pending, onBack }: { epoch: string; locale: Locale; pending: string | null; onBack: () => void }) {
  const t = copy[locale];
  const [filter, setFilter] = useState<Filter>('');
  const [offset, setOffset] = useState(0);
  const [list, setList] = useState<Page<HistoryRecord> | null>(null);
  const [selected, select] = useState<string | null>(null);
  const [version, setVersion] = useState<number | null>(null);
  const [attemptOffset, setAttemptOffset] = useState(0);
  const [detail, setDetail] = useState<Detail | null>(null);
  const [error, setError] = useState(false);
  const [retry, bump] = useState(0);
  const heading = useRef<HTMLHeadingElement>(null);

  // Never reuse a response after a binding, filter, detail or page change.
  // Revalidate at intervals while shown; a failed identity check hides text.
  useEffect(() => {
    let closed = false, inFlight = false;
    setError(false);
    setList(null);
    setDetail(null);
    const refresh = async () => {
      if (closed || inFlight) return;
      inFlight = true;
      try {
        if (selected) {
          const result = await invoke<Detail>('live_history_detail', { epoch, id: selected, version, offset: attemptOffset });
          if (!closed) setDetail(result);
        } else {
          const result = await invoke<Page<HistoryRecord>>('live_history', { epoch, filter: filter || null, offset });
          if (!closed) setList(result);
        }
        if (!closed) setError(false);
      } catch {
        if (!closed) {
          setList(null);
          setDetail(null);
          setError(true);
        }
      } finally {
        inFlight = false;
      }
    };
    void refresh();
    const timer = window.setInterval(() => void refresh(), 2000);
    return () => { closed = true; window.clearInterval(timer); };
  }, [epoch, filter, offset, selected, version, attemptOffset, retry]);
  useEffect(() => { heading.current?.focus({ preventScroll: true }); }, [selected === null]);

  const goList = () => { setDetail(null); select(null); setVersion(null); setAttemptOffset(0); };
  useEffect(() => {
    const key = (event: KeyboardEvent) => {
      if (event.key !== 'Escape' || event.defaultPrevented || document.querySelector('.theme-popover,.select-menu')) return;
      event.preventDefault();
      if (selected) goList(); else onBack();
    };
    window.addEventListener('keydown', key);
    return () => window.removeEventListener('keydown', key);
  }, [selected, onBack]);

  const time = (value: number | null) => value === null ? t.noTime : new Date(value * 1000).toLocaleString(locale === 'zh' ? 'zh-CN' : 'en-US');
  const effectiveStatus = (item: HistoryRecord): Status => pending === item.id && (item.status === 'checking' || item.status === 'unknown') ? 'checking' : item.status;
  const status = (item: HistoryRecord) => t.statuses[effectiveStatus(item)];
  const shortTime = (value: number) => {
    const date = new Date(value * 1000);
    return date.toLocaleString(locale === 'zh' ? 'zh-CN' : 'en-US', {
      ...(date.getFullYear() !== new Date().getFullYear() ? { year: '2-digit' as const } : {}),
      month: 'numeric', day: 'numeric', hour: '2-digit', minute: '2-digit', hour12: false,
    });
  };
  const execution = (value: Status) => value === 'cancelled' || value === 'not_sent' ? t.notApplicable : t.unknownExecution;
  const targetName = (message: Target) => message.title || t.unknownTarget;
  const projectName = (message: Target) => message.project_name || t.unknownProject;
  const reason = (item: Attempt) => item.reason === 'read_timeout'
    ? (item.status === 'not_sent' ? t.timeoutBefore : t.timeoutUnknown)
    : item.reason ? (t.reasons[item.reason] || t.reasons.other) : null;
  const pager = (value: number, more: boolean, set: (value: number) => void) => (value > 0 || more) && (
    <div className="history-pager">
      <button type="button" disabled={!value} onClick={() => set(Math.max(0, value - PAGE))}>{t.first}</button>
      <small>{t.page} {value / PAGE + 1} {t.pageSuffix}</small>
      <button type="button" disabled={!more} onClick={() => set(value + PAGE)}>{t.next}</button>
    </div>
  );
  return (
    <section className="panel-pane history-pane" aria-label={t.title}>
      <div className="history-nav">
        <div className="history-nav-left">
          <button type="button" className="btn-back" onClick={selected ? goList : onBack}>{selected ? t.backList : t.back}</button>
          <h1 ref={heading} tabIndex={-1}>{t.title}</h1>
        </div>
        {!selected && <div className="history-filter">
          <span>{t.delivery}</span>
          <Select className="history-select" aria-label={t.filter} value={filter || 'all'} onChange={(event) => {
            const value = event.target.value;
            setList(null); setOffset(0); setFilter((value === 'all' ? '' : value) as Filter);
          }}>
            {(Object.keys(t.filters) as Filter[]).map((key) => <option key={key} value={key || 'all'}>{t.filters[key]}</option>)}
          </Select>
        </div>}
      </div>
      <details className="history-policy">
        <summary>{t.policy}</summary>
        <p>{t.note}</p>
      </details>
      {error && <div className="history-placeholder history-error" role="alert">
        <div className="empty-icon"><HistoryIcon size={19} /></div>
        <p>{t.error}</p><button type="button" onClick={() => bump(n => n + 1)}>{t.retry}</button>
      </div>}
      {!error && (selected ? !detail : !list) && <p role="status" className="history-loading">{t.loading}</p>}
      {!selected && list && !error && <>
        {list.items.length === 0 ? <div className="history-placeholder">
          <div className="empty-icon"><HistoryIcon size={20} /></div>
          <strong>{filter ? t.emptyFiltered : t.emptyTitle}</strong>
          <p>{filter ? t.emptyFilterHint : t.empty}</p>
        </div> :
        <div className="history-list">
          {list.items.map(item => <button className="history-record" key={item.id} type="button" onClick={() => { setDetail(null); select(item.id); }}
            aria-label={`${targetName(item)} · ${projectName(item)} · ${status(item)} · ${time(item.updated_at)} · ${item.preview}`}>
            <strong className="history-record-title" title={targetName(item)}>{targetName(item)}</strong>
            <span className={'history-status history-record-status ' + effectiveStatus(item)} title={status(item)}>{t.compactStatuses[effectiveStatus(item)]}</span>
            <span className="history-record-forward"><ForwardIcon /></span>
            <span className="history-project" title={projectName(item)}>{projectName(item)}</span>
            <time className="history-record-time" dateTime={new Date(item.updated_at * 1000).toISOString()} title={time(item.updated_at)}>{shortTime(item.updated_at)}</time>
            <span className="history-preview" title={item.preview}>{item.preview}</span>
          </button>)}
        </div>}
        {pager(offset, list.more, setOffset)}
      </>}
      {selected && detail && !error && <>
        <section className="history-card history-detail">
          <div className="history-detail-head">
            <div className="history-detail-target">
              <strong>{targetName(detail.message)}</strong>
              <small>{projectName(detail.message)}</small>
            </div>
            <span className={'history-status ' + effectiveStatus(detail.record)}>{status(detail.record)}</span>
          </div>
          <div className="history-execution">
            <strong>{t.execution}</strong>
            <span>{execution(detail.record.status)}</span>
          </div>
          <p className="history-execution-note">{t.executionNote}</p>
        </section>
        <div className="history-section-heading history-body-head">
          <div><h2>{t.message}</h2><span className="history-version">{t.version} {detail.message.version}</span></div>
          {detail.message.version !== detail.record.version && <button type="button" onClick={() => { setDetail(null); setVersion(null); }}>{t.latest}</button>}
        </div>
        <pre className="history-body">{detail.message.body}</pre>
        <h2 className="history-section-title">{t.detailsLabel}</h2>
        <section className="history-card history-metadata">
          <dl>
            <dt>{t.planned}</dt><dd>{time(detail.message.due)}</dd>
            <dt>{t.last}</dt><dd>{time(detail.record.updated_at)}</dd>
            <dt>{t.project}</dt><dd>{projectName(detail.message)}</dd>
            {detail.message.project_id && <><dt>{t.projectId}</dt><dd className="history-id">{detail.message.project_id}</dd></>}
            <dt>{t.target}</dt><dd>{targetName(detail.message)}</dd>
            <dt>{t.targetId}</dt><dd className="history-id">{detail.message.target}</dd>
          </dl>
        </section>
        <h2 className="history-section-title">{t.timeline}</h2>
        <div className="history-timeline">
          {detail.attempts.items.map(at => <article className="history-card history-attempt" key={at.id}>
            <div className="history-attempt-head">
              <span className={'history-status ' + at.status}>{t.statuses[at.status]}</span>
              <small className="history-version">{t.version} {at.version}</small>
            </div>
            {reason(at) && <p className="history-reason">{reason(at)}</p>}
            <dl>
              <dt>{t.check}</dt><dd>{time(at.started_at)}</dd>
              <dt>{t.reservation}</dt><dd>{time(at.reserved_at)}</dd>
              <dt>{t.end}</dt><dd>{time(at.ended_at)}</dd>
              <dt>{t.attempt}</dt><dd className="history-id">{at.id}</dd>
              {at.queue_id && <><dt>{t.queue}</dt><dd className="history-id">{at.queue_id}</dd></>}
            </dl>
            {at.version !== detail.message.version && <button type="button" className="history-version-action" onClick={() => { setDetail(null); setVersion(at.version); }}>{t.bodyVersion}</button>}
          </article>)}
        </div>
        {pager(attemptOffset, detail.attempts.more, setAttemptOffset)}
      </>}
    </section>
  );
}
