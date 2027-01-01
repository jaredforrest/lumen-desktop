import QtQuick
import Quickshell
Item {
    id: tile
    required property var controller
    required property real shelfRotation
    readonly property var shell: controller.shell
    readonly property var itemData: shell.referenceDock[index] || ({
            key: "",
            canvas: 0,
            name: "",
            entry: null
        })
    required property int index
    x: 12 + (controller.position === "right" ? shell.referenceDock.length - 1 - index : index) * controller.slot
    width: controller.slot
    height: controller.shelfThickness
    readonly property var appWindows: shell.dockWindows(itemData)
    Rectangle {
        visible: tile.itemData.separatorBefore === true || (
            tile.itemData.key === "downloads" && tile.itemData.separatorBefore === undefined)
        x: -5
        y: 15
        width: 1
        height: 42
        color: Theme.outline
    }
    readonly property real magnification: !Theme.preferences.dockMagnification || controller.hovered < 0 ? 0 : Math.max(
        0,
        1 - Math.abs(index - controller.pointerSlot) * 0.48)
    Rectangle {
        anchors.fill: parent
        anchors.margins: 2
        radius: 10
        color: "transparent"
        border.width: 2
        border.color: Theme.colors.accent
        visible: controller.keyboardMode && controller.keyboardIndex === tile.index
    }
    AppIcon {
        id: icon
        rotation: -shelfRotation
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 13
        width: tile.itemData.canvas * controller.artworkScale + 18 * tile.magnification
        height: width
        iconSource: (tile.itemData.key === "downloads" || tile.itemData.action === "folder") ? Qt.resolvedUrl(
            "icons/folder.svg") : tile.itemData.action === "file" ? Quickshell.iconPath("text-x-generic",
            true) : tile.itemData.image ? Qt.resolvedUrl("reference-icons/" + tile.itemData.image) : (
            tile.itemData.entry ? shell.dockIcon(tile.itemData.entry) : Qt.resolvedUrl("icons/application.svg"))
        fallbackName: tile.itemData.entry ? tile.itemData.entry.name : ""
        calendarDate: shell.currentDate

        Behavior on width {
            NumberAnimation {
                duration: Theme.preferences.reduceMotion ? 0 : 150
                easing.type: Easing.OutCubic
            }
        }
    }
    Rectangle {
        visible: tile.itemData.action === "minimized-window"
        x: icon.x + icon.width - 18
        y: icon.y + icon.height - 16
        width: 18
        height: 14
        radius: 3
        color: Theme.colors.background
        border.color: Theme.colors.text
        border.width: 1
        Accessible.ignored: true
        Rectangle {
            x: 2
            y: 3
            width: 14
            height: 1
            color: Theme.colors.text
        }
    }
    Rectangle {
        anchors.horizontalCenter: parent.horizontalCenter
        y: controller.shelfThickness - 8
        width: 4
        height: 4
        radius: 2
        color: Theme.colors.text
        visible: tile.itemData.action !== "minimized-window" && Theme.preferences.dockIndicators !== false && (
            tile.appWindows.length > 0 || (!!tile.itemData.entry && controller.applicationRunning(tile.itemData.entry)))
    }
    Accessible.role: Accessible.Button
    Accessible.name: shell.dockLabel(itemData) || itemData.key || ""
    Accessible.onPressAction: shell.activateDock(itemData, false, controller.outputName)
}
