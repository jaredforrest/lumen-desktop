import QtQuick
import QtQuick.Controls
import QtQuick.Window

Column {
    required property var tools
    visible: tools.page === "Shortcuts"
    width: parent.width
    spacing: 10
    PanelLabel {
        width: parent.width
        text: "Application: " + tools.targetApp
        wrapMode: Text.WordWrap
    }
    DesktopComboBox {
        id: slot
        width: parent.width
        model: Array.from({
            length: 12
        }, (_, i) => "⌘⌥F" + (i + 1))
        Accessible.name: "Menu shortcut slot"
    }
    DesktopTextField {
        width: parent.width
        height: Math.max(32, Theme.textRole("body") + 16)
        readOnly: true
        placeholderText: "Click here, then press ⌘⌥F1–F12"
        placeholderTextColor: Theme.colors.muted
        Accessible.name: "Capture application shortcut"
        color: Theme.colors.text
        font.family: Theme.font
        font.pixelSize: Theme.textRole("body")
        background: Rectangle {
            radius: 6
            color: Theme.colors.field
            border.color: parent.activeFocus ? Theme.colors.accent : Theme.hairline
        }
        Keys.onPressed: event => {
            if (InputOwnership.textOwns(event, tools.contentItem.Window.window)) {
                event.accepted = false;
                return;
            }
            if ((event.modifiers & Qt.MetaModifier) && (
                    event.modifiers & Qt.AltModifier) && event.key >= Qt.Key_F1 && event.key <= Qt.Key_F12) {
                slot.currentIndex = event.key - Qt.Key_F1;
                text = "⌘⌥F" + (slot.currentIndex + 1);
                event.accepted = true;
            }
        }
    }
    DesktopComboBox {
        width: parent.width
        model: ["Choose an application command…"].concat(tools.menuCommands)
        enabled: tools.menuCommands.length > 0
        Accessible.name: "Application command"
        onActivated: index => {
            if (index > 0)
                menuPath.text = tools.menuCommands[index - 1];
        }
    }
    PanelLabel {
        width: parent.width
        text: tools.menuCommands.length ? "Choose a command above or enter its menu path below." :
            "This app does not export menu commands. Shortcuts need an app with an exported menu."
        wrapMode: Text.WordWrap
        font.pixelSize: Theme.textRole("metadata")
        color: Theme.colors.muted
    }
    DesktopTextField {
        id: menuPath
        width: parent.width
        height: Math.max(32, Theme.textRole("body") + 16)
        color: Theme.colors.text
        font.family: Theme.font
        font.pixelSize: Theme.textRole("body")
        placeholderText: "Exact menu path, e.g. File/Save"
        placeholderTextColor: Theme.colors.muted
        Accessible.name: "Menu command path"
        background: Rectangle {
            radius: 6
            color: Theme.colors.field
            border.color: parent.activeFocus ? Theme.colors.accent : Theme.hairline
        }
    }
    DialogButton {
        width: parent.width
        text: "Save Application Shortcut"
        enabled: !!menuPath.text
        onClicked: tools.send({
            action: "save-shortcut",
            slot: slot.currentIndex + 1,
            app: tools.targetApp,
            path: menuPath.text
        })
    }
}
