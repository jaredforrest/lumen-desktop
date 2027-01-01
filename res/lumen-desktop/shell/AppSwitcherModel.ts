// .pragma library
// Window roles affect presentation only. Never infer authority from a client label.
function dialogLabel(id: string, title: string) {
  if (id === "org.quickshell" && title === "Desktop authentication") return title;
  if (id === "polkit-gnome-authentication-agent-1") return "Authentication";
  if (id === "xdg-desktop-portal-gtk") return title || "File Picker";
  return "";
}
function validWitness(w) {
  if (!w || Object.keys(w).sort().join(",") !== "count,digest,epoch,observer,revision,version" || w.version !== 1)
    return false;
  if (!/^[0-9a-f]{64}$/.test(w.observer) || !/^[0-9a-f]{64}$/.test(w.digest) || !/^[0-9a-f]{24}$/.test(w.epoch))
    return false;
  if (
    !Number.isSafeInteger(w.count) ||
    w.count < 0 ||
    w.count > 1024 ||
    !Number.isSafeInteger(w.revision) ||
    w.revision < 0
  )
    return false;
  return true;
}

// This witness describes one sampled broker observation, not compositor authority.
function nativeObservation(value) {
  if (!value || value.version !== 1 || !Array.isArray(value.captures) || value.captures.length > 1024) return null;
  const w = value.inventoryWitness,
    s = value.source;
  if (!validWitness(w)) return null;
  if (value.epoch !== w.epoch || !s || s.epoch !== w.epoch || !["native", "none"].includes(s.kind)) return null;
  return JSON.parse(JSON.stringify(value));
}
// Freeze application membership at invocation; preview never changes focus/MRU.
function snapshot(windows, history, identity) {
  const ordered = history.filter((w) => windows.includes(w)).concat(windows.filter((w) => !history.includes(w)));
  const seen = Object.create(null);
  return ordered
    .filter((w) => {
      const key = identity(w);
      if (!key || seen[key]) return false;
      seen[key] = true;
      return true;
    })
    .map((w) => ({ key: identity(w), window: w }));
}
// App keys partition presentation groups; only the optional exact compositor
// identifier may join a QObject to a captured native activation witness.
function nativeGroupPairs(windows, captures, identity, key) {
  if (
    !Array.isArray(windows) ||
    !Array.isArray(captures) ||
    captures.some((capture) => !capture || typeof capture.foreignId !== "string")
  )
    return null;
  const members = windows.filter((window) => identity(window) === key);
  const records = captures.filter((capture) => identity({ appId: capture.appId, title: "" }) === key);
  if (!members.length || members.length !== records.length) return null;
  const pairs = [];
  for (const capture of records) {
    const id = capture.foreignId;
    if (typeof id !== "string" || !id || captures.filter((other) => other.foreignId === id).length !== 1)
      return null;
    const matches = windows.filter(
      (window) => typeof window.foreignToplevelIdentifier === "string" && window.foreignToplevelIdentifier === id,
    );
    if (matches.length !== 1 || !members.includes(matches[0])) return null;
    pairs.push({ window: matches[0], capture: capture });
  }
  if (members.some((window) => pairs.filter((pair) => pair.window === window).length !== 1)) return null;
  return pairs;
}
function step(index: number, count: number, delta: number) {
  return count ? (index + delta + count) % count : -1;
}
function validSelection(items, index, windows, identity) {
  if (index < 0 || index >= items.length) return null;
  // A replacement window of the same application may be activated; a new
  // application can never inherit a vanished application's snapshot slot.
  return windows.some((w) => identity(w) === items[index].key) ? items[index] : null;
}
function creationOrder(previous, windows) {
  return previous.filter((w) => windows.includes(w)).concat(windows.filter((w) => !previous.includes(w)));
}
function cycleWindow(order, windows, active, identity, delta) {
  if (!active) return null;
  const candidates = creationOrder(order, windows).filter((w) => identity(w) === identity(active));
  const current = candidates.indexOf(active);
  return current < 0 ? null : candidates[step(current, candidates.length, delta)];
}

// Retained zero-window applications keep their application-level MRU slot.
function applicationOrder(items, history) {
  const result = [];
  for (const key of history || []) {
    const item = items.find((item) => item.key === key);
    if (item && !result.includes(item)) result.push(item);
  }
  return result.concat(items.filter((item) => !result.includes(item)));
}

// Recovery is ordering preference data, never a captured activation request.
type Recovery = {
  previous: Record<string, string[]>;
  current: Record<string, string[]>;
  changedEpoch: boolean;
  liveLocal: string[];
};
function recoverApplicationOrder(local: string[], recovered: string[], active: string, session: Recovery) {
  const { previous, current, changedEpoch, liveLocal } = session;
  const kept = changedEpoch
    ? []
    : (local || []).filter((id) => {
        const old = previous[id],
          now = current[id];
        return (
          id === active ||
          (liveLocal || []).includes(id) ||
          (Array.isArray(old) && Array.isArray(now) && old.some((instance) => now.includes(instance)))
        );
      });
  const result = [];
  for (const id of (active ? [active] : []).concat(kept, recovered || [])) {
    if (typeof id === "string" && id && !result.includes(id)) result.push(id);
  }
  return result.slice(0, 512);
}
