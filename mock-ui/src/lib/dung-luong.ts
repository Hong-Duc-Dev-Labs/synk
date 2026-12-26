// Data and math of the disk tab. The web preview uses a fixed fake tree; the app will scan real drives.
// Colors and treemap rules follow Gridisk (MIT, github.com/dringz/gridisk).

export type Node = { name: string; bytes: number; files: number; dirs: number; dir: boolean; age: number; kids: Node[]; up: Node | null };
export type Drive = { letter: string; name: string; total: number; used: number; color: string };

// decimal units, so the sample numbers read like the reference
const GB = 1e9, MB = 1e6;
export const PALETTE = ['#ff641f', '#ffb644', '#83c5ae', '#9ba9ec', '#f79676', '#b4c57d', '#df9962', '#95999b'];
export const DRIVES: Drive[] = [
  { letter: 'C:', name: 'System', total: 512 * GB, used: 344 * GB, color: PALETTE[0] },
  { letter: 'D:', name: 'Workspace', total: 1000 * GB, used: 962 * GB, color: PALETTE[1] },
  { letter: 'E:', name: 'Media', total: 4000 * GB, used: 2520 * GB, color: PALETTE[2] },
];

const num = (v: number, digits: number) => v.toLocaleString('vi', { minimumFractionDigits: digits, maximumFractionDigits: digits });
export function parts(b: number): [string, string] {
  if (b >= 1e12) return [num(b / 1e12, 2), 'TB'];
  if (b >= GB) return [num(b / GB, 1), 'GB'];
  if (b >= MB) return [num(b / MB, 1), 'MB'];
  if (b >= 1e3) return [num(b / 1e3, 1), 'KB'];
  return [String(Math.round(b)), 'B'];
}
export const size = (b: number) => parts(b).join(' ');
export const count = (n: number) => n.toLocaleString('vi');
export function pct(n: number, all: number): string {
  const p = (n * 100) / (all || 1);
  return n > 0 && p < 0.1 ? '<0,1%' : num(p, 1) + '%';
}
export const ageText = (d: number) => (d < 1 ? 'hôm nay' : d < 365 ? `${d} ngày trước` : `${num(d / 365, 1)} năm trước`);

export const path = (n: Node): string => (n.up ? path(n.up).replace(/\\$/, '') + '\\' + n.name : n.name);
export const chain = (n: Node): Node[] => (n.up ? [...chain(n.up), n] : [n]);

/* ---- fake tree: the same seed always gives the same tree ---- */
type Spec = [name: string, gb: number, kids?: Spec[]];
const DEMO: Spec[] = [
  ['Footage', 459.8, [
    ['Camera A', 110.2, [['Kyoto', 41.7], ['A001_C024.mov', 8.6], ['A001_C025.mov', 7.8], ['SlowMo_Clip_04.mkv', 7.5]]],
    ['Masters', 94.3, [['Iceland', 36.3], ['Coastline_master.mov', 9.1], ['Kyoto_master.mov', 8.6], ['Iceland_master.mov', 8.8], ['Screen_Capture_03.mov', 6.2], ['Rough_Cut_06.mp4', 4.6]]],
    ['Previews', 90.4, [['Iceland', 25.2], ['Coastline_preview_v03.mp4', 9.3], ['Kyoto_preview_v06.mp4', 8.7], ['Iceland_preview_v04.mp4', 7.5], ['Field_notes_preview_v02.mp4', 6.9], ['Daybreak_preview_v01.mp4', 6.8], ['Coastline_preview_v04.mp4', 5.6]]],
    ['Color grades', 59.2, [['Oslo', 27.7], ['SlowMo_Clip_02.mkv', 8.1], ['SlowMo_Clip_07.mkv', 5.3], ['Behind_Scenes.mov', 5.3]]],
    ['Proxies', 54.5, [['Trondheim', 14.8], ['Rough_Cut_02.mp4', 8.3], ['Screen_Capture_01.mov', 7.3]]],
    ['Aerials', 51.2, [['Coastline', 8.1], ['Graded_Export.mov', 6.1], ['Screen_Capture_05.mov', 5.5], ['Final_Master.mov', 4.3]]],
  ]],
  ['Archives', 189.1, [
    ['Backups', 64.0, [['Windows', 36.5]]],
    ['Disk images', 53.1, [['Studio', 27.0], ['Projects.iso', 8.2]]],
    ['Past projects', 37.2],
    ['Deliveries', 34.8],
  ]],
  ['Cache', 180.4, [['Temp exports', 47.0], ['Shaders', 38.7], ['Simulations', 35.6], ['Renders', 32.5], ['Transcodes', 26.6]]],
  ['Design', 51.4, [['Brand', 15.6], ['Print', 15.0], ['Interfaces', 12.0], ['Research', 8.8]]],
  ['Projects', 34.4, [['render-kit', 9.4], ['Examples', 7.6], ['desktop-app', 6.8], ['Test suite', 5.2]]],
  ['Photos', 14.7],
  ['Audio', 13.5],
  ['Documents', 3.6],
];
const WORDS = ['Coastline', 'Iceland', 'Kyoto', 'Oslo', 'Daybreak', 'Harbor', 'Field', 'Studio', 'Archive', 'Draft'];
const EXT: Record<string, string[]> = {
  Footage: ['mp4', 'mov', 'mov', 'mp4', 'mkv'], Archives: ['zip', 'iso', 'dmg', 'zip', 'rar'], Cache: ['tmp', 'cache', 'tmp', 'exr'],
  Design: ['psd', 'fig', 'png', 'ai'], Projects: ['js', 'exe', 'zip', 'log'], Photos: ['jpg', 'raw', 'png'], Audio: ['wav', 'mp3', 'flac'], Documents: ['pdf', 'docx', 'xlsx'],
};

export function fakeTree(root: string, total: number): Node {
  let seed = ([...root].reduce((a, c) => (a * 31 + c.charCodeAt(0)) % 2147483647, 7)) || 7;
  const rnd = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  const node = (name: string, bytes: number, up: Node | null, age: number): Node => ({ name, bytes, files: 1, dirs: 0, dir: false, age, kids: [], up });
  const days = () => 2 + ((rnd() ** 1.6 * 480) | 0);

  /** split `bytes` into a few big items and a long tail, down to files */
  function fill(n: Node, branch: string, bytes: number, depth: number) {
    const ext = EXT[branch] ?? ['mp4', 'zip', 'png'];
    const count = 16 + ((rnd() * 40) | 0);
    const w = Array.from({ length: count }, () => rnd() ** 2.2 + 0.06), sum = w.reduce((a, b) => a + b, 0);
    w.forEach((v, i) => {
      const b = Math.round((v / sum) * bytes);
      const sub = depth < 2 && b > 6 * GB && rnd() < 0.4;
      const word = WORDS[(rnd() * WORDS.length) | 0];
      const k = node(sub ? `${word} ${i + 1}` : `${word}_${String(i + 1).padStart(2, '0')}.${ext[(rnd() * ext.length) | 0]}`, b, n, days());
      if (sub) { k.dir = true; fill(k, branch, b, depth + 1); }
      n.kids.push(k);
    });
  }
  function build(spec: Spec, up: Node, branch: string, scale: number) {
    const [name, gb, kids] = spec;
    const n = node(name, Math.round(gb * GB * scale), up, days());
    up.kids.push(n);
    if (name.includes('.')) return;
    n.dir = true;
    if (!kids) return fill(n, branch, n.bytes, 1);
    let left = n.bytes;
    for (const k of kids) { build(k, n, branch, scale); left -= Math.round(k[1] * GB * scale); }
    if (left > n.bytes * 0.004) fill(n, branch, left, 1);
  }
  const top = node(root, 0, null, 0);
  top.dir = true;
  const scale = total / (DEMO.reduce((a, s) => a + s[1], 0) * GB);
  for (const s of DEMO) build(s, top, s[0], scale);
  const settle = (n: Node) => {
    if (!n.dir) return;
    n.kids.forEach(settle);
    n.kids.sort((a, b) => b.bytes - a.bytes);
    n.bytes = n.kids.reduce((a, k) => a + k.bytes, 0);
    n.files = n.kids.reduce((a, k) => a + k.files, 0);
    n.dirs = n.kids.reduce((a, k) => a + k.dirs + (k.dir ? 1 : 0), 0);
    n.age = Math.min(...n.kids.map(k => k.age));
  };
  settle(top);
  return top;
}

export function largest(n: Node, limit = 1000): Node[] {
  const out: Node[] = [];
  const walk = (x: Node) => (x.dir ? x.kids.forEach(walk) : out.push(x));
  walk(n);
  return out.sort((a, b) => b.bytes - a.bytes).slice(0, limit);
}

/** drop one item from the tree and subtract it from every ancestor */
export function remove(n: Node) {
  const up = n.up;
  if (!up) return;
  up.kids.splice(up.kids.indexOf(n), 1);
  for (let p: Node | null = up; p; p = p.up) {
    p.bytes -= n.bytes; p.files -= n.files; p.dirs -= n.dirs + (n.dir ? 1 : 0);
  }
}

/* ---- categories, search, filters, report groups ---- */
export const CATS = ['Video', 'Ảnh', 'Âm thanh', 'Nén / đĩa', 'Cài đặt', 'Dự án', 'Khác'] as const;
const BY_EXT: Record<string, number> = { mp4: 0, mov: 0, mkv: 0, png: 1, jpg: 1, psd: 1, raw: 1, wav: 2, mp3: 2, flac: 2, zip: 3, iso: 3, rar: 3, dmg: 3, exe: 4, msi: 4, prproj: 5, aep: 5, fig: 5, ai: 5 };
export const ext = (name: string) => (name.includes('.') ? name.slice(name.lastIndexOf('.') + 1).toLowerCase() : '');
export const category = (name: string) => BY_EXT[ext(name)] ?? 6;

export type Query = { text: string; cat: number; min: number; age: number };
export const active = (q: Query) => !!q.text.trim() || q.cat >= 0 || q.min > 0 || q.age > 0;

/** with `*` or `?` the whole name must match the pattern, otherwise a case-insensitive substring */
export function matcher(text: string): (name: string) => boolean {
  const t = text.trim().toLowerCase();
  if (!t) return () => true;
  if (!/[*?]/.test(t)) return n => n.toLowerCase().includes(t);
  const re = new RegExp('^' + t.replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '.*').replace(/\?/g, '.') + '$');
  return n => re.test(n.toLowerCase());
}

export type Found = { list: Node[]; count: number; bytes: number; hits: Map<Node, number>; found: Set<Node> };

/** `hits` holds matched bytes per branch, used to dim the map and label it */
export function find(root: Node, q: Query, limit = 1000): Found {
  const name = matcher(q.text), list: Node[] = [];
  const hits = new Map<Node, number>(), found = new Set<Node>();
  const walk = (n: Node, inHit: boolean): number => {
    const ok = n !== root && (!n.dir || (q.cat < 0 && !!q.text.trim())) && name(n.name) && (q.cat < 0 || category(n.name) === q.cat) && n.bytes >= q.min && (!q.age || n.age >= q.age);
    if (ok) { list.push(n); found.add(n); }
    let sum = 0;
    for (const k of n.kids) sum += walk(k, inHit || ok);
    if (ok || inHit) sum = n.bytes;       // files under a matched folder count once
    hits.set(n, sum);
    return sum;
  };
  const bytes = walk(root, false);
  list.sort((a, b) => b.bytes - a.bytes);
  return { list: list.slice(0, limit), count: list.length, bytes, hits, found };
}

export type Group = 'folder' | 'ext' | 'cat' | 'age';
export type Share = { name: string; bytes: number; files: number; node?: Node; query?: Partial<Query> };
const AGES: [string, number][] = [['Trên 1 năm', 365], ['6–12 tháng', 180], ['1–6 tháng', 30], ['Dưới 30 ngày', 0]];

export function breakdown(root: Node, by: Group): Share[] {
  const map = new Map<string, Share>();
  const add = (name: string, n: Node, extra: Partial<Share> = {}) => {
    const s = map.get(name) ?? { name, bytes: 0, files: 0, ...extra };
    s.bytes += n.bytes; s.files += n.dir ? n.files : 1;
    map.set(name, s);
  };
  if (by === 'folder') root.kids.forEach(k => add(k.name, k, { node: k }));
  else {
    const walk = (n: Node) => {
      if (n.dir) return n.kids.forEach(walk);
      if (by === 'ext') { const e = ext(n.name); add(e ? '.' + e : 'không đuôi', n, { query: e ? { text: '*.' + e } : {} }); }
      else if (by === 'cat') { const c = category(n.name); add(CATS[c], n, { query: { cat: c } }); }
      else { const [label, days] = AGES.find(a => n.age >= a[1])!; add(label, n, { query: { age: days } }); }
    };
    walk(root);
  }
  const all = [...map.values()].sort((a, b) => b.bytes - a.bytes);
  if (all.length <= 8) return all;
  const rest = all.slice(7);
  return [...all.slice(0, 7), { name: 'Còn lại', bytes: rest.reduce((a, s) => a + s.bytes, 0), files: rest.reduce((a, s) => a + s.files, 0) }];
}

/* ---- colors: every top-level branch owns a family of tones ---- */
export type Swatch = { base: string; text: string; accent: string; tones: string[] };
const BRANCH = [0x191a19, 0xff641f, 0xbebfb6, 0xffb644, 0x484944, 0xf79676, 0xb4c57d, 0xcdcdc6];
const mix = (a: number, b: number, t: number) =>
  [16, 8, 0].reduce((out, sh) => {
    const v = (a >> sh) & 255, u = (b >> sh) & 255;
    return out | (Math.round(v + (u - v) * t) << sh);
  }, 0);
const hex = (v: number) => '#' + v.toString(16).padStart(6, '0');

export const SWATCHES: Swatch[] = BRANCH.map(base => {
  const luma = (base >> 16) * 3 + ((base >> 8) & 255) * 6 + (base & 255);
  const bright = luma >= 1250;
  const tones = [0.18, 0.34, 0.25, 0.09].map(a => hex(bright ? mix(base, 0xffffff, a) : luma > 560 ? mix(base, 0, a * 0.7) : mix(base, 0xffffff, a * 0.57)));
  return { base: hex(base), text: bright ? '#101110' : '#fcfcfa', accent: hex(luma > 1800 ? mix(base, 0, 0.2) : base), tones };
});
export const swatch = (i: number) => SWATCHES[i % 8];

/* ---- squarified treemap (Bruls et al.), recursive with headers and a "N more" tail ---- */
export type Box = { x: number; y: number; w: number; h: number };
export function squarify(values: number[], box: Box): Box[] {
  const total = values.reduce((a, b) => a + b, 0);
  if (!total || box.w <= 0 || box.h <= 0) return values.map(() => ({ x: box.x, y: box.y, w: 0, h: 0 }));
  const area = values.map(v => (v / total) * box.w * box.h);
  const out: Box[] = [];
  let { x, y, w, h } = box, i = 0;
  const worst = (row: number[], side: number) => {
    const s = row.reduce((a, b) => a + b, 0);
    return Math.max((side * side * Math.max(...row)) / (s * s), (s * s) / (side * side * Math.min(...row)));
  };
  while (i < area.length) {
    const side = Math.min(w, h), row = [area[i]];
    while (i + row.length < area.length && worst([...row, area[i + row.length]], side) <= worst(row, side)) row.push(area[i + row.length]);
    const s = row.reduce((a, b) => a + b, 0), thick = s / side;
    let at = 0;
    for (const a of row) {
      const len = a / thick;
      out.push(w >= h ? { x, y: y + at, w: thick, h: len } : { x: x + at, y, w: len, h: thick });
      at += len;
    }
    if (w >= h) { x += thick; w -= thick; } else { y += thick; h -= thick; }
    i += row.length;
  }
  return out;
}

/** `node` is the parent folder when `tail` is set: the tile stands for the items from `tail` on */
export type Tile = Box & { node: Node; bytes: number; level: number; group: number; head: number; tail: number | null; fill: Swatch; bg: string };

export function treemap(root: Node, box: Box, depth: number): Tile[] {
  const out: Tile[] = [];
  const level = (parent: Node, area: Box, no: number, group: number, fill: Swatch | null) => {
    if (!parent.bytes || area.w < 2 || area.h < 2) return;
    const unit = (area.w * area.h) / parent.bytes;
    const values: number[] = [];
    let left = parent.bytes;
    for (const k of parent.kids.slice(0, 100)) {
      if (!k.bytes || k.bytes * unit < 165) break;
      values.push(k.bytes);
      left -= k.bytes;
    }
    const n = values.length;
    if (left > 0) values.push(left);
    const gap = no === 1 ? 3 : 1.5;
    squarify(values, area).forEach((r, rank) => {
      const b = { x: r.x + gap, y: r.y + gap, w: r.w - 2 * gap, h: r.h - 2 * gap };
      if (b.w < 1 || b.h < 1) return;
      const tail = rank === n ? n : null;
      const node = tail === null ? parent.kids[rank] : parent;
      const g = no === 1 ? rank : group;
      const sw = fill ?? swatch(rank);
      const bg = no === 1 ? sw.base : sw.tones[(rank + no - 2) % 4];
      const tile: Tile = { ...b, node, bytes: values[rank], level: no, group: g, head: 0, tail, fill: sw, bg };
      out.push(tile);
      if (no >= depth || tail !== null || !node.dir || !node.kids.length || b.w < 103 || b.h < 82) return;
      const [head, inset] = no === 1 ? [37, 4] : [29, 2];
      const inner = { x: b.x + inset, y: b.y + head, w: b.w - 2 * inset, h: b.h - head - inset };
      if (inner.w * inner.h * (node.kids[0].bytes / node.bytes) < 230) return;
      tile.head = head;
      level(node, inner, no + 1, g, sw);
    });
  };
  level(root, box, 1, 0, null);
  return out;
}
