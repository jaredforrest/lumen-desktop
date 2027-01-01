import QtQuick
import QtQuick.Controls
import QtQuick.Window

Dialog {
    id: groupsDialog
    required property var overview
    required property var manageGroups
    focus: true
    onOpened: groupChoice.forceActiveFocus()
    onClosed: if (overview.visible)
        manageGroups.forceActiveFocus()
    implicitWidth: 480
    title: "Window Groups"
    header: PanelLabel {
        text: "Window Groups"
        padding: 12
        font.weight: Font.DemiBold
        color: Theme.colors.text
    }
    modal: true
    anchors.centerIn: parent
    width: Math.min(480, parent.width - 32)
    closePolicy: Popup.CloseOnEscape
    background: Rectangle {
        radius: 12
        color: Theme.colors.background
        border.color: Theme.outline
    }
    contentItem: Column {
        spacing: 10
        SettingsToggle {
            objectName: "window-groups-toggle"
            property var captured: null
            width: parent.width
            text: "Window Groups"
            onPressed: captured = overview.captureGroupAction(checked ? "off" : "on", 0)
            checked: !!overview.windowGroups && overview.windowGroups.enabled
            enabled: !overview.busy && !!overview.windowGroups && !overview.windowGroups.locked && (
                overview.windowGroups.separate_displays || overview.windowGroups.enabled)
            onCanceled: captured = null
            onToggled: {
                const intent = captured || overview.captureGroupAction(checked ? "on" : "off", 0);
                captured = null;
                if (intent)
                    overview.send(intent);
            }
        }
        PanelLabel {
            width: parent.width
            wrapMode: Text.WordWrap
            font.pixelSize: Theme.textRole("metadata")
            color: Theme.colors.muted
            text: "Groups keep window placement intact. Full screen, " +
                "paired layout and Show Desktop suspend grouping. Hidden and minimised windows remain hidden."
        }
        PanelLabel {
            visible: !!overview.windowGroups && !overview.windowGroups.separate_displays
            width: parent.width
            wrapMode: Text.WordWrap
            text: "Window Groups require separate display spaces. Existing groups are retained and suspended."
        }
        DesktopComboBox {
            id: groupChoice
            readonly property var currentChoice: model[currentIndex] || null
            width: parent.width
            textRole: "label"
            Accessible.name: "Window group"
            model: overview.windowGroups ? overview.windowGroups.groups.map(g => ({
                        label: "Group " + g.id + " · " + g.members.length + (g.members.length === 1 ? " window" :
                                " windows") + (g.selected ? " · selected" : "") + (g.suspended ? " · suspended" : ""),
                        id: g.id,
                        suspended: g.suspended
                    })) : []
        }
        Row {
            spacing: 8
            DialogButton {
                objectName: "window-group-select"
                property var captured: null
                text: "Select"
                Accessible.name: "Select window group " + (
                    groupChoice.currentChoice ? groupChoice.currentChoice.id : "")
                enabled: !overview.busy && !!groupChoice.currentChoice && !groupChoice.currentChoice.suspended
                onPressed: captured = (groupChoice.currentChoice ? overview.captureGroupAction("select",
                        groupChoice.currentChoice.id) : null)
                onCanceled: captured = null
                onClicked: {
                    const intent = captured || (groupChoice.currentChoice ? overview.captureGroupAction("select",
                            groupChoice.currentChoice.id) : null);
                    captured = null;
                    if (intent)
                        overview.send(intent);
                }
            }
            DialogButton {
                objectName: "window-group-add"
                property var captured: null
                text: "Add Window"
                Accessible.name: "Add selected window to group " + (
                    groupChoice.currentChoice ? groupChoice.currentChoice.id : "")
                enabled: !overview.busy && groupChoice.count > 0 && !!overview.currentWindowGroup &&
                    !overview.currentWindowGroup.suspended && !groupChoice.model[groupChoice.currentIndex].suspended
                onPressed: captured = (groupChoice.currentChoice ? overview.captureGroupAction("add",
                        groupChoice.currentChoice.id) : null)
                onCanceled: captured = null
                onClicked: {
                    const intent = captured || (groupChoice.currentChoice ? overview.captureGroupAction("add",
                            groupChoice.currentChoice.id) : null);
                    captured = null;
                    if (intent)
                        overview.send(intent);
                }
            }
            DialogButton {
                objectName: "window-group-create"
                property var captured: null
                text: "New Group"
                Accessible.name: "Create group from selected window"
                enabled: !overview.busy && !!overview.currentWindowGroup &&
                    !overview.currentWindowGroup.suspended && overview.windowGroups.enabled
                onPressed: {
                    const g = overview.windowGroups.groups.find(g => g.members.some(
                            m => m.id === overview.current.id && m.pid === overview.current.pid));
                    captured = g ? overview.captureGroupAction("remove", g.id) : null;
                }
                onCanceled: captured = null
                onClicked: {
                    const intent = captured || (overview.currentWindowGroup ? overview.captureGroupAction("remove",
                            overview.currentWindowGroup.id) : null);
                    captured = null;
                    if (intent)
                        overview.send(intent);
                }
            }
        }
        PanelLabel {
            width: parent.width
            wrapMode: Text.WordWrap
            text: overview.current ? "Selected window: " + overview.current.title : "Select a window in Overview first"
            textFormat: Text.PlainText
            font.pixelSize: Theme.textRole("metadata")
        }
        DialogButton {
            text: "Done"
            Accessible.name: "Close window groups"
            onClicked: groupsDialog.close()
        }
    }
}
