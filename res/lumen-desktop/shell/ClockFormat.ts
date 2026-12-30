type ClockOptions = { hourCycle?: string; showSeconds?: boolean; showDate?: boolean; showWeekday?: boolean };
function timePattern(locale: QtLocale, prefs: ClockOptions) {
  let pattern = locale.timeFormat(Locale.ShortFormat);
  if (prefs.hourCycle === "12") pattern = "h:mm AP";
  else if (prefs.hourCycle === "24") pattern = "HH:mm";
  if (prefs.showSeconds) pattern = pattern.replace(/m+/, (match) => match + ":ss");
  return pattern;
}
function datePattern(locale: QtLocale, prefs: ClockOptions) {
  const order = locale
    .dateFormat(Locale.LongFormat)
    .replace(/d{3,4}/g, "")
    .replace(/'[^']*'/g, "");
  const day = order.indexOf("M") < order.indexOf("d") ? "MMM d" : "d MMM";
  return (prefs.showWeekday ? "ddd" : "") + (prefs.showDate ? (prefs.showWeekday ? " " : "") + day : "");
}
function localDate(date: Date, offsetSeconds?: number) {
  return typeof offsetSeconds === "number" && isFinite(offsetSeconds)
    ? new Date(date.getTime() + offsetSeconds * 1000 + date.getTimezoneOffset() * 60000)
    : date;
}
function text(date: Date, locale: QtLocale, prefs: ClockOptions, offsetSeconds?: number) {
  date = localDate(date, offsetSeconds);
  const pattern = datePattern(locale, prefs);
  return (
    (pattern ? date.toLocaleString(locale, pattern) + "  " : "") +
    date.toLocaleTimeString(locale, timePattern(locale, prefs))
  );
}
