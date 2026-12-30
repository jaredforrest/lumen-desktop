import * as Desktop from "./DesktopSearchControls.js";
import * as Preferences from "./PreferenceSearchControls.js";

// Authored controls have stable identifiers; provider-owned dynamic rows remain
// discoverable within their page rather than receiving fabricated static IDs.
type Page = { name: string; terms?: string; icon?: string; color?: string };
type Control = { id: string; label: string; page: string; target: string; terms?: string };
type Result = { page: string; control: string; label: string; name: string; icon?: string; color?: string };
const controls: Control[] = Desktop.controls.concat(Preferences.controls);
function control(id: string) {
  return controls.find((row) => row.id === id) || null;
}
function destination(page: string, id: string, pages: Page[]) {
  if (!pages.some((row) => row.name === page)) return null;
  const entry = id ? control(id) : null;
  if (id && (!entry || entry.page !== page)) return null;
  return { page: page, control: id || "" };
}
function results(query: string, pages: Page[]) {
  const terms = String(query || "")
    .trim()
    .toLowerCase()
    .split(/\s+/)
    .filter(Boolean);
  if (!terms.length) return [];
  const matches = (text) => terms.every((term) => text.toLowerCase().includes(term));
  const found: Result[] = controls
    .filter((row) => matches(row.label + " " + row.page + " " + (row.terms || "")))
    .map((row) => ({ page: row.page, control: row.id, label: row.label, name: row.page }));
  for (const page of pages)
    if (matches(page.name + " " + page.terms))
      found.push({
        page: page.name,
        control: "",
        label: page.name,
        name: page.name,
        icon: page.icon,
        color: page.color,
      });
  const exact = String(query).trim().toLowerCase();
  return found.sort((a, b) => Number(b.label.toLowerCase() === exact) - Number(a.label.toLowerCase() === exact));
}
