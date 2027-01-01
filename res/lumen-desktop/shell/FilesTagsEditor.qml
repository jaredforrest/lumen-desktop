import QtQuick
import QtQuick.Controls

Popup {
    id: tagsEditor
    required property var hostWindow
    width: Math.min(330, hostWindow.width - 40)
    height: Math.min(430, hostWindow.height - 40)
    x: (hostWindow.width - width) / 2
    y: (hostWindow.height - height) / 2
    modal: true
    focus: true
    padding: 16
    background: Rectangle {
        radius: 12
        color: Theme.colors.background
        border.color: Theme.outline
    }
    contentItem: ScrollView {
        id: tagsEditorScroll
        clip: true
        ScrollBar.vertical: DesktopScrollBar {}
        Column {
            width: tagsEditorScroll.availableWidth
            spacing: 7
            PanelLabel {
                text: "Colour Tags"
                font.weight: Font.DemiBold
            }
            PanelLabel {
                width: parent.width
                wrapMode: Text.WordWrap
                text: hostWindow.tagsError ? hostWindow.tagsError :
                    "Stored in file metadata; filter with tag:red or another colour. Links are not followed."
                font.pixelSize: Theme.textRole("metadata")
                color: Theme.colors.muted
            }
            Repeater {
                model: hostWindow.colourTags
                CheckBox {
                    required property var modelData
                    text: modelData.label
                    checked: hostWindow.selectedTags.includes(modelData.id)
                    enabled: hostWindow.tagsSupported
                    palette.windowText: Theme.colors.text
                    onToggled: hostWindow.selectedTags = checked ? hostWindow.selectedTags.concat(
                        [modelData.id]) : hostWindow.selectedTags.filter(tag => tag !== modelData.id)
                    indicator: Rectangle {
                        width: 16
                        height: 16
                        radius: 8
                        color: parent.modelData.color
                        border.color: parent.checked ? Theme.colors.text : "transparent"
                        border.width: 2
                    }
                    contentItem: PanelLabel {
                        text: parent.text
                        leftPadding: 24
                        verticalAlignment: Text.AlignVCenter
                    }
                }
            }
            Row {
                spacing: 8
                DialogButton {
                    width: 100
                    text: "Cancel"
                    onClicked: tagsEditor.close()
                }
                DialogButton {
                    width: 100
                    text: "Apply"
                    primary: true
                    enabled: hostWindow.tagsSupported
                    onClicked: {
                        tagsEditor.close();
                        hostWindow.service.act("set-tags", {
                            path: hostWindow.tagsTarget,
                            identity: hostWindow.tagsIdentity,
                            tags: hostWindow.selectedTags
                        });
                    }
                }
            }
        }
    }
}
