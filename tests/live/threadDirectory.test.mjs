import assert from 'node:assert/strict';
import test from 'node:test';
import { projectLabels, threadDirectory } from '../../ui/threadDirectory.ts';

test('sidebar order, aliases, empty and cloud projects survive without synthesizing folders', () => {
  const sidebar = [
    { id: 'b', name: 'Alias', roots: ['/work/first', '/work/second'] },
    { id: 'chatgpt:project:c', name: 'Online', roots: [] },
    { id: 'a', name: 'Alias', roots: ['/work/first'] },
    { id: 'empty', name: 'No chats', roots: ['/work/empty'] },
  ];
  const threads = ['a', null, 'missing', 'b'].map((project, i) => ({
    project, id: String(i), title: 'Notes', updated: 100,
  }));
  const { projects, groups, labels } = threadDirectory(sidebar, threads);
  assert.deepEqual([...projects.keys()], sidebar.map((p) => p.id));
  assert.deepEqual([...projects.values()].map((p) => p.name), sidebar.map((p) => p.name));
  assert.ok(projects.get('b').tooltip.endsWith('/work/first\n/work/second'));
  assert.equal(projects.get('chatgpt:project:c').tooltip, 'ChatGPT 云端项目（无本地路径）');
  assert.equal(projects.get('empty').label, 'No chats');
  assert.deepEqual([...groups.values()], [[threads[3]], [], [threads[0]], []]);
  assert.deepEqual([...labels.values()], ['Notes', 'Notes']);
});

test('same names use distinguishing folders and retain complete paths on hover', () => {
  const items = ['/work/a/shared/demo', '/work/b/shared/demo'].map((root, i) => ({
    id: String(i), name: 'Sample', roots: [root],
  }));
  const rows = [...projectLabels(items).values()];
  assert.deepEqual(rows.map((p) => p.detail), ['a/shared/demo', 'b/shared/demo']);
  for (const row of rows) assert.ok(row.tooltip.endsWith(row.roots[0]));
});

test('cloud and same-root projects show creation time and stable fallback numbers', () => {
  const items = [
    { id: 'chatgpt:project:x', name: 'Demo', roots: [], created_at: '2026-01-01T01:02:03.000000+00:00' },
    { id: 'chatgpt:project:y', name: 'Demo', roots: [], created_at: '2026-02-01T01:02:03.000000+00:00' },
    { id: 'a', name: 'Demo', roots: ['/work/demo'], created_at: 1700000000000 },
    { id: 'b', name: 'Demo', roots: ['/work/demo'], created_at: 1700000000000 },
    { id: 'c', name: 'Demo', roots: ['/work/demo'] },
  ];
  const rows = projectLabels(items);
  const reversed = projectLabels([...items].reverse());
  assert.equal(new Set([...rows.values()].map((p) => p.label)).size, items.length);
  for (const p of rows.values()) {
    assert.equal(p.label, reversed.get(p.id).label);
    if (!p.roots.length) {
      assert.match(p.detail, /^云端 · 创建于 2026/);
      assert.match(p.tooltip, /无本地路径/);
    } else {
      assert.ok(p.tooltip.endsWith('/work/demo'));
      if (p.created_at) assert.match(p.detail, /^本地 · 创建于 .*\(\d\)$/);
    }
  }
});

test('titles need timestamps only within the same project, even with tied update times', () => {
  const chat = { project: '/work/a', title: 'Notes', updated: 1700000000 };
  const rows = [
    { ...chat, id: 'synthetic-00000001' },
    { ...chat, id: 'synthetic-00000002' },
    { ...chat, id: 'synthetic-00000003', updated: chat.updated - 86400 },
    { ...chat, id: 'synthetic-00000004', project: '/work/b' },
    { ...chat, id: 'synthetic-00000005', title: 'Summary' },
  ];
  const { labels, groups } = threadDirectory(['/work/a', '/work/b'].map((id) => ({ id, name: id, roots: [id] })), rows);
  assert.deepEqual(groups.get(chat.project).map((t) => t.id), [rows[0].id, rows[1].id, rows[2].id, rows[4].id]);
  assert.equal(new Set(labels.values()).size, rows.length);
  for (const { id } of rows.slice(0, 3)) {
    assert.match(labels.get(id), /^Notes · .*\d\d:\d\d/);
    assert.ok(!labels.get(id).includes(id.slice(-8)));
  }
  assert.equal(labels.get(rows[3].id), 'Notes');
  assert.equal(labels.get(rows[4].id), 'Summary');
});

test('English metadata localizes generated labels and safe invalid dates without exposing IDs', () => {
  const sidebar = [
    { id: 'chatgpt:project:a', name: 'Shared', roots: [], created_at: '2026-12-01T09:00:00Z' },
    { id: 'codex:project:a', name: 'Shared', roots: ['/work/shared'], created_at: 1700000000000 },
    { id: 'codex:project:b', name: 'Shared', roots: ['/work/shared'], created_at: 1700000000000 },
  ];
  const en=projectLabels(sidebar,'en');
  assert.match(en.get('chatgpt:project:a').detail,/^Cloud · Created/);
  assert.match(en.get('chatgpt:project:a').tooltip,/no local path/);
  assert.match(en.get('codex:project:a').detail,/^Local · Created/);
  assert.notEqual(en.get('codex:project:a').label,en.get('codex:project:b').label);
  const bad = ['synthetic-invalid-a','synthetic-invalid-b'].map(id=>({
    id, project:'codex:project:a',title:'Synthetic thread',updated:Number.MAX_SAFE_INTEGER,
  }));
  const enRows=threadDirectory(sidebar,bad,'en').labels;
  const zhRows=threadDirectory(sidebar,bad).labels;
  assert.equal(new Set(enRows.values()).size,2);
  assert.equal(new Set(zhRows.values()).size,2);
  for(const row of enRows.values()) {
    assert.match(row,/Time unknown/);
    assert.ok(!row.includes('synthetic-invalid'));
  }
  for(const row of zhRows.values())assert.match(row,/时间未知/);
});
