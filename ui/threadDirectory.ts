export type Thread = { id: string; title: string; project: string | null; updated: number };
export type Project = { id: string; name: string; roots: string[]; created_at?: string | number | null };

type DirectoryLocale = 'zh' | 'en';
const metadata = {
  zh: { intl: 'zh-CN', cloud: '云端', local: '本地', created: '创建于 ', cloudPath: 'ChatGPT 云端项目（无本地路径）', unknownPath: '未提供本地路径', unknownTime: '时间未知' },
  en: { intl: 'en-US', cloud: 'Cloud', local: 'Local', created: 'Created ', cloudPath: 'ChatGPT cloud project (no local path)', unknownPath: 'No local path provided', unknownTime: 'Time unknown' },
};

function projectDetails(sidebar: Project[], locale: DirectoryLocale) {
  const t = metadata[locale];
  const creationTime = new Intl.DateTimeFormat(t.intl, {
    year: 'numeric', month: '2-digit', day: '2-digit', hour: '2-digit', minute: '2-digit', hour12: false,
  });
  const names = new Map<string, Project[]>();
  for (const p of sidebar) {
    const key = p.name.trim().normalize().toLowerCase();
    const peers = names.get(key) ?? [];
    peers.push(p);
    names.set(key, peers);
  }
  const details = new Map<string, string>();
  for (const peers of names.values()) {
    if (peers.length === 1) continue;
    const ties = new Map<string, string[]>();
    for (const p of peers) {
      const cloud = p.id.startsWith('chatgpt:');
      const roots = p.roots.join('\n');
      const sameRoots = peers.some((q) => q !== p && q.roots.join('\n') === roots);
      let detail = cloud ? t.cloud : t.local;
      if (roots && !sameRoots) {
        const others = peers.filter((q) => q !== p).flatMap((q) => q.roots);
        const root = p.roots.find((r) => !others.includes(r)) ?? p.roots[0];
        const parts = root.split('/').filter(Boolean);
        // Show the shortest useful path, keeping at least the parent folder.
        let suffix = parts.slice(-2).join('/');
        for (let n = 3; n <= parts.length && others.some((r) => r.endsWith('/' + suffix)); n++)
          suffix = parts.slice(-n).join('/');
        detail = suffix || root;
      } else if (p.created_at != null) {
        const date = new Date(p.created_at);
        if (Number.isFinite(date.getTime())) detail += ' · ' + t.created + creationTime.format(date);
      }
      const ids = ties.get(detail) ?? [];
      ids.push(p.id);
      ties.set(detail, ids);
    }
    // Keep fallback numbers stable when the sidebar is reordered.
    for (const [detail, ids] of ties) {
      ids.sort().forEach((id, i) => details.set(id, ids.length > 1 ? detail + ' (' + (i + 1) + ')' : detail));
    }
  }
  return details;
}

export function projectLabels(sidebar: Project[], locale: DirectoryLocale = 'zh') {
  const t = metadata[locale];
  const details = projectDetails(sidebar, locale);
  return new Map(sidebar.map((p) => {
    const detail = details.get(p.id);
    const label = detail ? p.name + ' · ' + detail : p.name;
    const path = p.roots.join('\n') || (p.id.startsWith('chatgpt:') ? t.cloudPath : t.unknownPath);
    const tooltip = detail ? label + '\n' + path : path;
    return [p.id, { ...p, label, detail, tooltip }];
  }));
}

export function threadDirectory(sidebar: Project[], threads: Thread[], locale: DirectoryLocale = 'zh') {
  const updatedTime = new Intl.DateTimeFormat(metadata[locale].intl, {
    dateStyle: 'medium',
    timeStyle: 'medium',
    hour12: false,
  });
  // Sidebar order and explicit assignments are independent of thread recency.
  const projects = projectLabels(sidebar, locale);
  const groups = new Map<string, Thread[]>(sidebar.map((p) => [p.id, []]));
  for (const t of threads) {
    if (t.project) groups.get(t.project)?.push(t);
  }
  const labels = new Map<string, string>();
  for (const group of groups.values()) {
    const titles = new Set<string>();
    const repeated = new Set<string>();
    for (const { title } of group) {
      if (titles.has(title)) repeated.add(title);
      titles.add(title);
    }
    const used = new Set<string>();
    for (const t of group) {
      let label = t.title;
      if (repeated.has(t.title)) {
        const date = new Date(t.updated * 1000);
        const base = t.title + ' · ' + (Number.isFinite(date.getTime()) ? updatedTime.format(date) : metadata[locale].unknownTime);
        label = base;
        // Ties within a second are possible. Avoid exposing any part of the ID.
        for (let n = 2; used.has(label) || titles.has(label); n++) label = base + ' (' + n + ')';
      }
      labels.set(t.id, label);
      used.add(label);
    }
  }
  return { projects, groups, labels };
}
