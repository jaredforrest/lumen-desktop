// .pragma library
type LinkRow = { name: string; link?: boolean; linkStatus?: string };
function status(row: LinkRow) {
  return (
    {
      broken: "broken",
      "chain-limit": "unresolved",
      "permission-denied": "permission denied",
      unavailable: "unavailable",
    }[row.linkStatus] || ""
  );
}
function label(row: LinkRow) {
  const value = status(row);
  return row.name + (row.link && value ? " (" + value + " link)" : "");
}
function markedLabel(row: LinkRow) {
  const value = badge(row);
  return (value ? value + " " : "") + label(row);
}
function badge(row: LinkRow) {
  return row.link ? (status(row) ? "↗ !" : "↗") : "";
}
function accessible(row: LinkRow) {
  return label(row) + (row.link ? ", symbolic link" : "");
}
