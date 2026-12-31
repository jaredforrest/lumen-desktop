import QtQuick
import QtQuick.Controls

AbstractButton {
    id: tile
    required property Item surface
    required property var modelData
    required property int index
    readonly property var fileRow: modelData.row || ({
            path: "",
            name: modelData.label,
            directory: false
        })
    readonly property var draggedPoint: tile.surface.desktop.dragPreview.find(item => item.key === modelData.key) ||
        null
    x: draggedPoint ? draggedPoint.x : modelData.x
    y: draggedPoint ? draggedPoint.y : modelData.y
    width: modelData.width
    height: modelData.height
    visible: !modelData.overflow
    Accessible.name: modelData.stack ? modelData.label + " stack, " + modelData.children.length + " items" :
        fileRow.name
    onClicked: {
        if (modelData.stack) {
            tile.surface.desktop.currentLayoutKey = modelData.key;
            tile.surface.desktop.currentPath = "";
            tile.surface.desktop.selectedPaths = [];
            tile.surface.desktop.focusContents();
            tile.surface.layoutState.toggle(modelData.key);
        } else
            tile.surface.desktop.choose(modelData.sourceIndex, 0);
    }
    Keys.onPressed: event => {
        const directions = ({
                [Qt.Key_Left]: "left",
                [Qt.Key_Right]: "right",
                [Qt.Key_Up]: "up",
                [Qt.Key_Down]: "down"
            });
        if (directions[event.key]) {
            tile.surface.desktop.currentLayoutKey = modelData.key;
            tile.surface.desktop.navigateVisible(directions[event.key], event.modifiers);
            event.accepted = true;
        } else if (modelData.stack && [Qt.Key_Return, Qt.Key_Enter, Qt.Key_Space].includes(event.key)) {
            tile.surface.desktop.currentLayoutKey = modelData.key;
            tile.surface.layoutState.toggle(modelData.key);
            event.accepted = true;
        } else
            event.accepted = false;
    }
    Accessible.role: Accessible.ListItem
    Accessible.selected: !modelData.stack && tile.surface.desktop.selectedPaths.includes(fileRow.path)
    background: Rectangle {
        radius: 7
        color: tile.surface.desktop.selectedPaths.includes(tile.fileRow.path) ? Theme.colors.accent : tile.hovered ?
            "#30303030" : "transparent"
        border.color: tile.activeFocus ? Theme.colors.text : "transparent"
    }
    contentItem: Item {
        SystemGlyph {
            anchors.horizontalCenter: parent.horizontalCenter
            y: 8
            width: 46
            height: 46
            name: tile.modelData.stack || tile.fileRow.directory ? "folder" : "document"
            ink: tile.surface.desktop.selectedPaths.includes(tile.fileRow.path) ? Theme.colors.selectedText :
                Theme.colors.accent
        }
        PanelLabel {
            x: 5
            y: 61
            width: tile.surface.metrics.captionWidth
            height: tile.surface.metrics.captionHeight
            text: tile.modelData.stack ? tile.modelData.label + " (" + tile.modelData.children.length + ")" :
                (tile.fileRow.link ? "↗ " : "") + tile.fileRow.name
            textFormat: Text.PlainText
            wrapMode: Text.Wrap
            maximumLineCount: 2
            elide: Text.ElideRight
            horizontalAlignment: Text.AlignHCenter
            font.pixelSize: Theme.textRole("metadata")
            color: tile.surface.desktop.selectedPaths.includes(tile.fileRow.path) ? Theme.colors.selectedText : "white"
            style: Text.Outline
            styleColor: "#66000000"
        }
    }
    DropArea {
        anchors.fill: parent
        enabled: tile.fileRow.directory && !tile.modelData.stack
        onEntered: drag => {
            drag.accepted = !tile.surface.desktop.nativeDragActive && drag.hasUrls &&
                (drag.supportedActions & Qt.CopyAction);
        }
        onDropped: drop => {
            if (!tile.surface.desktop.nativeDragActive && drop.hasUrls && (drop.supportedActions & Qt.CopyAction) &&
                    tile.surface.desktop.proposeCopy(drop.urls.map(url => url.toString()), tile.fileRow.path))
                drop.accept(Qt.CopyAction);
        }
    }
    MouseArea {
        anchors.fill: parent
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        drag.target: pressedButtons & Qt.LeftButton ? tile.surface.dragProxy : null
        drag.threshold: 8
        property bool wasDragged: false
        onPositionChanged: if (drag.active) {
            wasDragged = true;
            tile.surface.desktop.previewDrag();
        }
        drag.onActiveChanged: if (drag.active) {
            wasDragged = true;
            tile.surface.desktop.previewDrag();
            tile.surface.desktop.beginNativeDrag();
        }
        onPressed: event => {
            wasDragged = false;
            tile.surface.desktop.currentLayoutKey = tile.modelData.key;
            if (!tile.modelData.stack) {
                if (!tile.surface.desktop.selectedPaths.includes(tile.fileRow.path) || event.modifiers)
                    tile.surface.desktop.choose(tile.modelData.sourceIndex, event.modifiers);
                else {
                    tile.surface.desktop.currentPath = tile.fileRow.path;
                    tile.surface.desktop.focusContents();
                }
            }
            tile.surface.desktop.startDrag(tile.modelData.key, mapToItem(tile.surface, event.x, event.y));
        }
        onReleased: event => {
            if (!tile.surface.desktop.nativeDragActive) {
                if (wasDragged)
                    tile.surface.desktop.finishDrag();
                else
                    tile.surface.desktop.cancelDrag();
            }
        }
        onCanceled: if (!tile.surface.desktop.nativeDragActive)
            tile.surface.desktop.cancelDrag()
        onClicked: event => {
            if (wasDragged)
                return;
            if (tile.modelData.stack) {
                if (event.button === Qt.RightButton)
                    tile.surface.desktop.desktopActions();
                else {
                    tile.surface.desktop.currentLayoutKey = tile.modelData.key;
                    tile.surface.desktop.currentPath = "";
                    tile.surface.desktop.selectedPaths = [];
                    tile.surface.desktop.focusContents();
                    tile.surface.layoutState.toggle(tile.modelData.key);
                }
            } else if (event.button === Qt.RightButton) {
                tile.surface.desktop.currentPath = tile.fileRow.path;
                tile.surface.desktop.context();
            }
        }
        onDoubleClicked: event => {
            if (!tile.modelData.stack && event.button === Qt.LeftButton)
                tile.surface.desktop.openCurrent();
        }
    }
}
