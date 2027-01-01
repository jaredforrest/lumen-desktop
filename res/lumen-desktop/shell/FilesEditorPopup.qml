import QtQuick
import QtQuick.Controls

Popup {
    id: editor
    required property var hostWindow
    property alias entryItem: entry
    property alias cancelItem: cancelEditor
    property string action: ""
    property string target: ""
    property string label: ""
    modal: true
    focus: true
    width: Math.min(430, hostWindow.width - 40)
    x: (hostWindow.width - width) / 2
    y: Math.max(30, (hostWindow.height - height) / 2)
    padding: 20
    background: Rectangle {
        radius: 14
        color: Theme.colors.background
        border.color: Theme.outline
    }
    contentItem: Column {
        spacing: 14
        PanelLabel {
            width: parent.width
            text: editor.action === "trash" ? "Move to Trash?" : editor.action === "rename" ?
                "Rename" : editor.action === "goto" ? "Go to Folder" : "New Folder"
            font.pixelSize: Theme.textRole("heading")
            font.weight: Font.DemiBold
        }
        PanelLabel {
            visible: editor.action === "trash"
            width: parent.width
            text: editor.label + " will be moved to Trash."
            textFormat: Text.PlainText
            wrapMode: Text.WrapAnywhere
        }
        DesktopTextField {
            id: entry
            placeholderTextColor: Theme.colors.muted
            selectionColor: Theme.colors.accent
            selectedTextColor: Theme.colors.selectedText
            visible: editor.action !== "trash"
            width: parent.width
            height: Math.max(34, Theme.textRole("body") + 16)
            font.pixelSize: Theme.textRole("body")
            color: Theme.colors.text
            font.family: Theme.font
            selectByMouse: true
            placeholderText: editor.action === "goto" ? "Folder path" : "Name"
            Accessible.name: placeholderText
            background: Rectangle {
                radius: 6
                color: Theme.colors.field
                border.color: Theme.colors.accent
            }
            onAccepted: if (text)
                hostWindow.submit()
        }
        Row {
            spacing: 8
            DialogButton {
                id: cancelEditor
                width: 110
                text: "Cancel"
                defaultAction: editor.action === "trash"
                onClicked: editor.close()
            }
            DialogButton {
                width: 160
                destructive: editor.action === "trash"
                primary: editor.action !== "trash"
                text: editor.action === "trash" ? "Move to Trash" : editor.action === "goto" ?
                    "Go" : editor.action === "mkdir" ? "Create" : "Rename"
                enabled: editor.action === "trash" || entry.text.length > 0
                onClicked: hostWindow.submit()
            }
        }
    }
}
