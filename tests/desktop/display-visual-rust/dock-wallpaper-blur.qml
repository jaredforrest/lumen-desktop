import QtQuick
import Quickshell
import Quickshell.Io
import "assets/shell" as Desktop

ShellRoot {
    id: mock
    property string popupOwner: ""
    property bool dockPreferencesBusy: false
    property var currentDate: new Date(2026, 0, 1)
    property var referenceDock: [{key: "files", name: "Files", action: "files", canvas: 68, image: "files.svg"}]
    signal requestDockFocus(string name)
    signal dismissPopups(string owner)
    function claimPopup(owner) { popupOwner = owner; dismissPopups(owner); }
    function dockWindows(item) { return []; }
    function dockLabel(item) { return item.name; }
    function activateDock(item) {}
    function isDockPinned(entry) { return false; }
    function canConfigureDockEntry(entry) { return false; }
    function windowsFor(entry) { return []; }
    Desktop.Dock { id: dock; screen: Quickshell.screens[0]; shell: mock }
    function find(item) {
        if (item.objectName === "test-wallpaper-blur") return item;
        for (const child of item.children || []) {
            const found = find(child);
            if (found) return found;
        }
        return null;
    }
    IpcHandler {
        target: "blurAudit"
        function configure(position: string, reduced: bool, background: string, size: int): void {
            if (!["#000000", "#f2f2f4"].includes(background)) throw Error("Unexpected test background");
            Desktop.Theme.preferences = Object.assign({}, Desktop.Theme.preferences, {
                dockPosition: position, reduceTransparency: reduced, dockSize: size, reduceMotion: true
            });
            Desktop.Theme.colors = Object.assign({}, Desktop.Theme.colors, {background: background});
        }
        function status(): string {
            const loader = mock.find(dock.contentItem);
            const image = loader && loader.item ? Array.from(loader.item.children).find(child =>
                    child.fillMode !== undefined && child.source !== undefined) : null;
            return JSON.stringify({
                found: !!loader, active: loader ? loader.active : false, item: !!(loader && loader.item),
                loaded: loader ? loader.testLoaded : -1, imageReady: image ? image.status === Image.Ready : false,
                source: image ? image.source.toString() : "", width: loader && loader.item ? loader.item.width : 0,
                height: loader && loader.item ? loader.item.height : 0, dockWidth: dock.width,
                    shelf: dock.shelfThickness
            });
        }
    }
}
