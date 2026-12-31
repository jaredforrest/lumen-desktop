"use strict";
type Job = { id: string; status: string; pending: boolean };
const $ = (id: string) => document.getElementById(id)!,
  cards = $("cards"),
  notice = $("notice");
let busy = false,
  opened = "",
  previous = "";
function element<K extends keyof HTMLElementTagNameMap>(parent: HTMLElement, tag: K, value = "") {
  const e = document.createElement(tag);
  e.textContent = value;
  parent.append(e);
  return e;
}
async function call(id: string, action: string, credential?: unknown) {
  const response = await fetch("/decision", {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ id, action, credential }),
  });
  if (!response.ok) throw Error("Request unavailable or expired. Refresh to check its status.");
  return response.json();
}
function button(parent: HTMLElement, label: string, task: () => Promise<void> | void) {
  const b = element(parent, "button", label);
  b.onclick = async () => {
    if (busy) return;
    busy = true;
    b.disabled = true;
    try {
      await task();
    } catch (e) {
      notice.textContent = e instanceof Error ? e.message : "Request unavailable";
      window.scrollTo(0, 0);
    } finally {
      busy = false;
      b.disabled = false;
    }
  };
  return b;
}
async function review(box: HTMLElement, j: Job) {
  const raw = await call(j.id, "review");
  const options = raw.workerOptions;
  const d = await reviewedRequest(raw.review, options);
  opened = j.id;
  box.replaceChildren();
  element(box, "h2", d.title);
  element(box, "p", d.detail);
  element(box, "small", "jalio-desk · One use only");
  if (d.rows) {
    for (const [name, value] of d.rows) {
      element(box, "small", name);
      element(box, "pre", value);
    }
    element(
      box,
      "p",
      "Approval authenticates this prompt once. A shell, script or service can perform further actions.",
    );
  }
  if (d.argv) {
    element(box, "pre", JSON.stringify(d.argv, null, 2));
    if (d.argv.includes("restart")) element(box, "p", "Restarting interrupts the service.");
  }
  if (d.digest) element(box, "small", "SHA-256 · " + d.digest);
  if (d.files) {
    const files = d.files;
    const search = element(box, "input");
    search.placeholder = "Filter paths";
    const total = element(box, "small"),
      list = element(box, "ol");
    const more = button(box, "Show more", () => render(false));
    let rows: [string, number][] = [],
      limit = 0;
    function render(reset: boolean) {
      if (reset) {
        limit = 0;
        list.replaceChildren();
        rows = files.filter((r) => r[0].toLowerCase().includes(search.value.toLowerCase()));
      }
      for (const [name, n] of rows.slice(limit, limit + 100))
        element(list, "li", name + " · " + n.toLocaleString() + " B");
      limit += 100;
      total.textContent =
        rows.length.toLocaleString() +
        " matches · decision covers all " +
        files.length.toLocaleString() +
        " files";
      more.hidden = limit >= rows.length;
    }
    search.oninput = () => render(true);
    render(true);
  }
  const actions = element(box, "div");
  actions.className = "actions";
  button(actions, "Deny", () => sign(j.id, "deny")).className = "deny";
  button(actions, "Approve", () => sign(j.id, "approve", options));
}
async function refresh(force = false) {
  const result = await fetch("/requests", { cache: "no-store" });
  if (!result.ok) throw Error("Connection unavailable. Check Tailscale.");
  const state: { paired: boolean; enroll: boolean; jobs: Job[] } = await result.json();
  const stamp = JSON.stringify([
    state.paired,
    state.enroll,
    state.jobs.map((j) => [j.id, j.status, j.pending]),
  ]);
  if (!force && (busy || previous === stamp)) return;
  previous = stamp;
  opened = "";
  cards.replaceChildren();
  $("device").textContent = "jalio-desk · jalio";
  if (!state.paired) {
    notice.textContent = state.enroll
      ? "Confirm with your phone to enroll this device."
      : "Enrollment is closed. Start setup on the desktop.";
    if (state.enroll) button(cards, "Set up passkey", () => sign("", "enroll"));
    return;
  }
  notice.textContent = state.jobs.length ? "Review each request before approving." : "No pending requests.";
  for (const j of state.jobs) {
    const box = element(cards, "section");
    element(box, "h2", j.pending ? "Pending request" : "Request history");
    element(box, "p", j.status);
    if (j.pending) button(box, "Review request", () => review(box, j));
  }
}
function update(force: boolean) {
  refresh(force).catch(() => {
    notice.textContent = "Disconnected. Check Tailscale and refresh.";
    previous = "";
    cards.replaceChildren();
  });
}
$("refresh").onclick = () => {
  if (!busy) update(true);
};
setInterval(() => {
  if (!document.hidden && !busy) update(false);
}, 5000);
update(true);
