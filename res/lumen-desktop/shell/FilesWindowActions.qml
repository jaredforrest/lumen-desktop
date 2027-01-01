import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell

FilesWindowBase {
    id: root
    readonly property bool contextMenuOpen: browser.dialogs.actionsItem.visible
    readonly property var contextMenuRect: ({
            x: browser.dialogs.actionsAnchorItem.x + browser.dialogs.actionsItem.x,
            y: browser.dialogs.actionsAnchorItem.y + browser.dialogs.actionsItem.y,
            width: browser.dialogs.actionsItem.width,
            height: browser.dialogs.actionsItem.height,
            windowWidth: width,
            windowHeight: height
        })
    function openActionsAt(x, y) {
        browser.dialogs.actionsAnchorItem.x = x;
        browser.dialogs.actionsAnchorItem.y = y;
        browser.dialogs.actionsItem.x = 0;
        browser.dialogs.actionsItem.y = 0;
        browser.dialogs.actionsItem.open();
    }
    function openSelectionActions() {
        const view = service.viewMode === "list" ? browser.views.listItem :
            root.galleryMode ? browser.views.galleryStripItem : browser.views.gridItem;
        const item = root.columnsMode ? browser.views.columnViewItem.currentItem() : view.itemAtIndex(selected);
        const point = item ? item.mapToItem(browser, Math.min(100, item.width / 2),
            Math.min(18, item.height / 2)) : Qt.point(sidebarWidth + 40, 100);
        openActionsAt(Math.max(8, Math.min(browser.width - 12, point.x)), Math.max(8,
                Math.min(browser.height - 12, point.y)));
    }
    function groupCollapsed(name) {
        return Array.isArray(service.collapsedSidebarGroups) && service.collapsedSidebarGroups.includes(name);
    }
    function collapseSidebar(name, value) {
        let groups = Array.isArray(service.collapsedSidebarGroups) ? service.collapsedSidebarGroups.slice() : [];
        groups = groups.filter(group => group !== name);
        if (value)
            groups.push(name);
        service.collapsedSidebarGroups = groups;
    }
}
