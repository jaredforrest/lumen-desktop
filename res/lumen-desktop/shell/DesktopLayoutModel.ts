// .pragma library

function identities(rows) {
  const counts = {},
    result = [];
  for (const row of rows) {
    const value = row.identity || {},
      base = String(value.device) + ":" + String(value.inode);
    counts[base] = (counts[base] || 0) + 1;
    result.push(base);
  }
  // Hard links share an inode but remain separate desktop entries. Their path
  // suffix is deterministic; ordinary entries keep their identity on rename.
  return result.map((base, index) => (counts[base] > 1 ? base + "-" + pathHash(rows[index].name) : base));
}
function pathHash(value) {
  let a = 2166136261,
    b = 2246822507;
  for (let i = 0; i < value.length; i++) {
    a = Math.imul(a ^ value.charCodeAt(i), 16777619);
    b = Math.imul(b ^ value.charCodeAt(i), 3266489909);
  }
  return (a >>> 0).toString(16).padStart(8, "0") + (b >>> 0).toString(16).padStart(8, "0");
}
function kindLabel(row) {
  if (row.directory) return "Folders";
  const kind = String(row.kind);
  if (kind.startsWith("image/")) return "Images";
  if (kind.startsWith("audio/")) return "Audio";
  if (kind.startsWith("video/")) return "Video";
  return "Documents";
}
function category(row, mode, now) {
  if (mode === "kind") return kindLabel(row);
  if (mode === "tags")
    return row.tags && row.tags.length
      ? row.tags
          .map((tag) => tag.id)
          .slice()
          .sort()
          .join(", ")
      : "Untagged";
  if (mode === "modified") {
    const today = new Date(now);
    today.setHours(0, 0, 0, 0);
    const date = new Date(row.mtime * 1000);
    date.setHours(0, 0, 0, 0);
    const days = Math.round((today.getTime() - date.getTime()) / 86400000);
    if (days <= 0) return "Today";
    if (days === 1) return "Yesterday";
    if (days < 7) return "Previous 7 Days";
    if (days < 30) return "Previous 30 Days";
    return "Older";
  }
  return "";
}
function bounded(value: number) {
  return Math.max(0, Math.min(1, Number.isFinite(value) ? value : 0));
}
type Size = { width: number; height: number };
function point(x: number, y: number, geometry: Size & { itemWidth: number; itemHeight: number }) {
  const { width, height, itemWidth, itemHeight } = geometry;
  return [bounded(x / Math.max(1, width - itemWidth)), bounded(y / Math.max(1, height - itemHeight))];
}
function desktopItems(rows, mode, expanded, groups, now) {
  const ids = identities(rows),
    items = [];
  rows.forEach((row, index) => {
    const item = { key: ids[index], row: row, sourceIndex: index, stack: false };
    if (mode === "none" || row.directory) items.push(item);
    else {
      const label = category(row, mode, now);
      if (!groups[label]) {
        groups[label] = [];
        items.push({ key: "stack:" + mode + ":" + label, label: label, stack: true, children: groups[label] });
      }
      groups[label].push(item);
    }
  });
  const flattened = [];
  for (const item of items) {
    flattened.push(item);
    if (item.stack && expanded.includes(item.key))
      for (const child of item.children) flattened.push(Object.assign({}, child, { parentStack: item.key }));
  }
  return flattened;
}

function stackPosition(item, x: number, y: number, grid) {
  const { arranged, groups, layout, height, cellHeight, slots, cellWidth } = grid;
  if (item.parentStack && arranged[item.parentStack]) {
    const parent = arranged[item.parentStack],
      siblings = groups[parent.label] || [],
      index = siblings.findIndex((child) => child.key === item.key) + 1;
    if ((layout.stacks || {})[parent.key]) {
      const remaining = Math.max(1, Math.floor((height - parent.y) / cellHeight));
      if (index < remaining) {
        x = parent.x;
        y = parent.y + index * cellHeight;
      } else {
        const column = 1 + Math.floor((index - remaining) / slots);
        x = parent.x - column * cellWidth;
        y = ((index - remaining) % slots) * cellHeight;
      }
    }
  }
  return [x, y];
}

function makeGrid(width: number, height: number, metrics?: Size) {
  const cellWidth = metrics ? metrics.width : 108,
    cellHeight = metrics ? metrics.height : 100,
    columns = Math.max(1, Math.floor(width / cellWidth)),
    slots = Math.max(1, Math.floor(height / cellHeight)),
    occupied = new Set();
  function reserve(x, y) {
    const column = Math.max(0, Math.min(columns - 1, Math.floor(x / cellWidth))),
      row = Math.max(0, Math.min(slots - 1, Math.floor(y / cellHeight)));
    occupied.add(column + ":" + row);
  }
  return { cellWidth, cellHeight, columns, slots, occupied, reserve };
}

function build(rows, layout, expanded, view: Size & { now: number; metrics?: Size }) {
  const { width, height, now, metrics } = view;
  const groups = {},
    mode = layout.grouping || "none",
    positions = layout.positions || {};
  const flattened = desktopItems(rows, mode, expanded, groups, now);
  const { cellWidth, cellHeight, columns, slots, occupied, reserve } = makeGrid(width, height, metrics);
  // Saved placements claim their slots before automatic items are arranged.
  function savedPoint(item) {
    return item.stack ? (layout.stacks || {})[item.key] : mode === "none" ? positions[item.key] : null;
  }
  for (const item of flattened) {
    const saved = savedPoint(item);
    if (saved)
      reserve(
        bounded(saved[0]) * Math.max(0, width - cellWidth),
        bounded(saved[1]) * Math.max(0, height - cellHeight),
      );
  }
  let automatic = 0;
  const arranged = {};
  const grid = { arranged, groups, layout, height, cellHeight, slots, cellWidth };
  return flattened.map((item) => {
    let x, y;
    const saved = savedPoint(item);
    if (saved) {
      x = bounded(saved[0]) * Math.max(0, width - cellWidth);
      y = bounded(saved[1]) * Math.max(0, height - cellHeight);
    } else {
      while (
        occupied.has(columns - 1 - Math.floor(automatic / slots) + ":" + (automatic % slots)) &&
        automatic < columns * slots
      )
        automatic++;
      const column = columns - 1 - Math.floor(automatic / slots),
        row = automatic % slots;
      x = Math.max(0, column * cellWidth);
      y = row * cellHeight;
      reserve(x, y);
      automatic++;
    }
    [x, y] = stackPosition(item, x, y, grid);
    const result = Object.assign({}, item, {
      x: x,
      y: y,
      width: cellWidth,
      height: cellHeight,
      overflow: x < 0 || y + cellHeight > height || (!saved && automatic > columns * slots),
    });
    arranged[item.key] = result;
    return result;
  });
}
