pub(super) const MENU_PROBE: &str = r#"
 function captureProbe() {
  function scan(item, name, text) {
   if ((name && item.objectName === name)
       || (text && item.text === text && item.hovered !== undefined && item.visible)) return item;
   for (const child of item.children || []) {
    const found = scan(child, name, text);
    if (found) return found;
   }
   return null;
  }
  function rect(item, owner) {
   if (!item) return null;
   const point = item.mapToItem(owner, 0, 0);
   return {x: point.x, y: point.y, w: item.width, h: item.height, visible: item.visible,
           hovered: item.hovered === undefined ? false : item.hovered, focused: item.activeFocus};
  }
  const controls = scan(bar.contentItem, "status-item-controls", "");
  const row = scan(dismiss.contentItem, "", "Screen & audio access…");
  return {menu: menu, kind: systemMenu, indicator: rect(captureIndicator, bar.contentItem),
          controls: rect(controls, bar.contentItem), row: rect(row, dismiss.contentItem),
          layout: popupLayout(), headings: menuLayoutStatus(), popupFocused: popupContents.activeFocus};
 }
"#;

pub(super) const SHELL_PROBE: &str = r#"
 IpcHandler {
  target: "captureAudit"
  function state(): string {
   const bar = root.bars["HEADLESS-1"];
   return JSON.stringify({ready: !!bar, capture: root.capture.status, lastPublished: root.capture.lastPublished,
                          bar: bar ? bar.captureProbe() : null});
  }
 }
"#;
