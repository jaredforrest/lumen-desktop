import QtQuick
import QtQuick.Controls
import QtQuick.Window

AbstractButton {
    id: builtinRow
    required property var bar
    required property var actions
    required property var modelData
    required property int index
    property var initialRow: null
    property var pressedIntent: null
    Component.onCompleted: initialRow = modelData
    objectName: "builtin-menu-row-" + index
    enabled: actions.builtinEnabled(modelData)
    activeFocusOnTab: enabled
    Accessible.role: modelData.separator ? Accessible.Separator : Accessible.MenuItem
    Accessible.name: modelData.label || ""
    Accessible.selected: bar.builtinIndex === index
    Accessible.onPressAction: trigger()
    function trigger() {
        const intent = pressedIntent || actions.captureBuiltin(initialRow);
        pressedIntent = null;
        if (intent)
            actions.activateBuiltin(intent.row, intent);
    }
    onPressed: pressedIntent = actions.captureBuiltin(initialRow)
    onCanceled: pressedIntent = null
    onClicked: trigger()
    onActiveFocusChanged: if (activeFocus && !bar.builtinResetting)
        actions.selectBuiltin(index)
    onHoveredChanged: if (hovered && enabled) {
        bar.builtinIndex = index;
        bar.builtinSelection = null;
    }
    Keys.onPressed: event => {
        switch (event.key) {
        case Qt.Key_Escape:
            bar.menu = "";
            break;
        case Qt.Key_Down:
        case Qt.Key_Tab:
            actions.stepBuiltin(event.modifiers & Qt.ShiftModifier ? -1 : 1);
            break;
        case Qt.Key_Up:
        case Qt.Key_Backtab:
            actions.stepBuiltin(-1);
            break;
        case Qt.Key_Left:
        case Qt.Key_Right:
            bar.switchHeading(event.key === Qt.Key_Right ? 1 : -1);
            break;
        case Qt.Key_Home:
        case Qt.Key_End:
            actions.edgeBuiltin(event.key === Qt.Key_End);
            break;
        case Qt.Key_Return:
        case Qt.Key_Enter:
            if (!event.isAutoRepeat)
                actions.activateSelection();
            break;
        default:
            event.accepted = false;
            return;
        }
        event.accepted = true;
    }
    width: parent.width
    height: modelData.separator ? 9 : Theme.menuRowHeight
    background: Rectangle {
        radius: 5
        color: bar.builtinIndex === builtinRow.index && builtinRow.enabled ? Theme.colors.accent : "transparent"
    }
    readonly property string shortcutHint: bar.shortcutHint(modelData)
    Accessible.description: shortcutHint ? "Shortcut: " + shortcutHint : ""
    contentItem: Item {
        SystemGlyph {
            visible: !builtinRow.modelData.separator && name !== ""
            x: 7
            anchors.verticalCenter: parent.verticalCenter
            width: 14
            height: 14
            name: (builtinRow.modelData.label || "").startsWith(
                "About") ? "info" : builtinRow.modelData.action === "settings" ? "gear" :
                builtinRow.modelData.action === "apps" ? "grid" : builtinRow.modelData.action === "terminal" ?
                "screen" : builtinRow.modelData.action === "lock" ? "lock" : ""
            ink: bar.builtinIndex === builtinRow.index && builtinRow.enabled ?
                Theme.colors.selectedText : Theme.colors.text
        }
        Text {
            anchors.left: parent.left
            anchors.leftMargin: 28
            anchors.right: parent.right
            anchors.rightMargin: shortcutText.visible ? shortcutText.width + 20 : 8
            anchors.verticalCenter: parent.verticalCenter
            visible: !builtinRow.modelData.separator
            text: builtinRow.modelData.label || ""
            elide: Text.ElideRight
            color: builtinRow.enabled ? (bar.builtinIndex === builtinRow.index ?
                    Theme.colors.selectedText : Theme.colors.text) : Theme.colors.muted
            font.family: Theme.font
            font.pixelSize: Theme.textRole("body")
        }
        Text {
            id: shortcutText
            width: Math.min(200, implicitWidth)
            elide: Text.ElideRight
            horizontalAlignment: Text.AlignRight
            anchors.right: parent.right
            anchors.rightMargin: 8
            anchors.verticalCenter: parent.verticalCenter
            text: builtinRow.shortcutHint
            visible: text !== "" && !builtinRow.modelData.separator
            color: builtinRow.enabled ? (bar.builtinIndex === builtinRow.index ?
                    Theme.colors.selectedText : Theme.colors.muted) : Theme.colors.muted
            font.family: Theme.font
            font.pixelSize: Theme.textRole("label")
        }
        Rectangle {
            visible: !!builtinRow.modelData.separator
            anchors.centerIn: parent
            width: parent.width - 12
            height: 1
            color: Theme.colors.border
            opacity: 0.5
        }
    }
}
