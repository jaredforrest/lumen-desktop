type CalendarEvent = { color?: string; provider?: string; calendar?: string };
function iso(d: Date) {
  return (
    d.getFullYear() + "-" + String(d.getMonth() + 1).padStart(2, "0") + "-" + String(d.getDate()).padStart(2, "0")
  );
}
function monthShift(d: Date, delta: number) {
  const last = new Date(d.getFullYear(), d.getMonth() + delta + 1, 0).getDate();
  return new Date(d.getFullYear(), d.getMonth() + delta, Math.min(d.getDate(), last));
}
function offset(month: Date, firstDay: number) {
  return (month.getDay() - (firstDay % 7) + 7) % 7;
}
function tint(event: CalendarEvent, dark: boolean) {
  // Keep valid provider colours; generate stable identities for older caches.
  if (/^#[0-9a-fA-F]{6}$/.test(event.color || "")) return event.color;
  const colors = dark
    ? ["#ba8ce0", "#e8b968", "#76ace0", "#70c68a", "#e995b0"]
    : ["#8256a7", "#986900", "#2868a8", "#2d7a42", "#a8476a"];
  let hash = 0;
  for (const c of (event.provider || "") + " / " + (event.calendar || ""))
    hash = (hash * 31 + c.charCodeAt(0)) >>> 0;
  return colors[hash % colors.length];
}

function weekdayNames(locale: QtLocale, firstDay: number, format: number) {
  return Array.from({ length: 7 }, (_, i) => locale.standaloneDayName((firstDay + i) % 7, format));
}

function clockDatePattern(locale: QtLocale, longFormat: number) {
  const order = locale
    .dateFormat(longFormat)
    .replace(/d{3,4}/g, "")
    .replace(/'[^']*'/g, "");
  return order.indexOf("M") < order.indexOf("d") ? "ddd MMM d" : "ddd d MMM";
}
