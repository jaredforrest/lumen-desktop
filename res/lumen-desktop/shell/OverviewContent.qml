import QtQuick
import QtQuick.Controls
import QtQuick.Window

Rectangle {
    id: content
    required property var overview
    required property var desktopWindowDrag
    required property var activation
    required property real titleHeight
    property alias strip: controls.strip
    property alias searchField: search
    property alias desktopChoice: controls.desktopChoice
    property alias cards: grid
    property alias assignmentBox: footer.assignmentBox
    property alias removal: removeDialog
    property alias groupsButton: controls.groupsButton
    property alias groups: groupsDialog
    anchors.fill: parent
    radius: Theme.nativeWindowFrame ? 0 : 12
    color: Theme.colors.background
    border.color: Theme.outline
    focus: true
    Keys.onEscapePressed: event => {
        if (InputOwnership.textOwns(event, content.Window.window)) {
            event.accepted = false;
            return;
        }
        if (desktopWindowDrag.active)
            desktopWindowDrag.cancel();
        else if (overview.shell.groupMembershipDrag && overview.shell.groupMembershipDrag.active)
            overview.shell.groupMembershipDrag.cancel();
        else if (controls.strip.editing)
            controls.strip.cancel();
        else
            overview.visible = false;
    }
    Keys.onPressed: event => {
        if (InputOwnership.textOwns(event, content.Window.window)) {
            event.accepted = false;
            return;
        }
        const columns = Math.max(1, Math.floor(grid.width / grid.cellWidth));
        switch (event.key) {
        case Qt.Key_Down:
            overview.step(columns);
            break;
        case Qt.Key_Up:
            overview.step(-columns);
            break;
        case Qt.Key_Left:
            overview.step(-1);
            break;
        case Qt.Key_Right:
            overview.step(1);
            break;
        case Qt.Key_Return:
        case Qt.Key_Enter:
            overview.activate();
            break;
        default:
            return;
        }
        event.accepted = true;
    }
    MouseArea {
        width: parent.width
        height: 44
        onPressed: if (content.Window.window)
            content.Window.window.startSystemMove()
    }
    WindowControls {
        windowName: "Window Overview"
        canMinimize: false
        canFullscreen: false
        windowActive: content.Window.window ? content.Window.window.active : false
        onTriggered: index => {
            if (index === 0)
                overview.visible = false;
        }
    }
    PanelLabel {
        x: 100
        y: 14
        visible: !Theme.nativeWindowFrame
        text: overview.appFilter ? "Application Windows" : "Windows & Workspaces"
        font.weight: Font.DemiBold
    }
    DialogButton {
        objectName: "overview-management-toggle"
        anchors.right: parent.right
        anchors.rightMargin: 20
        y: 6
        height: 32
        text: overview.managementExpanded ? "Done" : "Manage Desktops…"
        Accessible.name: overview.managementExpanded ? "Hide desktop management" : "Show desktop management"
        onClicked: overview.managementExpanded = !overview.managementExpanded
    }
    FocusFlickable {
        id: bodyViewport
        objectName: "overview-body-scroll"
        x: 0
        y: 44
        width: parent.width
        height: parent.height - y
        clip: true
        contentWidth: width
        contentHeight: body.height
        ScrollBar.vertical: DesktopScrollBar {}
        Item {
            id: body
            width: bodyViewport.width
            height: Math.max(bodyViewport.height, grid.y + overview.cardHeight + footer.implicitHeight + 29)
            DesktopTextField {
                id: search
                x: 20
                y: 10
                width: parent.width - 40
                height: Math.max(32, contentItem.implicitHeight + 12)
                placeholderText: "Find a window"
                placeholderTextColor: Theme.colors.muted
                color: Theme.colors.text
                font.family: Theme.font
                font.pixelSize: Theme.textRole("label")
                selectByMouse: true
                Accessible.name: "Find a window"
                onTextChanged: {
                    overview.draggedId = 0;
                    overview.selected = 0;
                }
                onAccepted: overview.activate()
                background: Rectangle {
                    radius: 8
                    color: Theme.colors.field
                    border.color: search.activeFocus ? Theme.colors.accent : Theme.hairline
                }
            }
            OverviewDesktopControls {
                id: controls
                width: parent.width
                y: search.y + search.height + 12
                overview: content.overview
                desktopWindowDrag: content.desktopWindowDrag
                activation: content.activation
                groupsDialog: content.groups
            }
            GridView {
                id: grid
                objectName: "overview-window-grid"
                x: 20
                y: controls.y + controls.height + (
                    controls.strip.editing || content.overview.managementExpanded ? 9 : 12)
                width: parent.width - 40
                height: parent.height - y - footer.implicitHeight - 29
                clip: true
                cellWidth: Math.floor(width / Math.max(1, Math.floor(width / (250 * Theme.textScale))))
                cellHeight: overview.cardHeight + 8
                model: overview.matches
                ScrollBar.vertical: DesktopScrollBar {}
                delegate: OverviewWindowCard {
                    overview: content.overview
                    dragSession: desktopWindowDrag
                    titleHeight: content.titleHeight
                    cardWidth: grid.cellWidth - 8
                }
                PanelLabel {
                    visible: overview.matches.length === 0
                    anchors.centerIn: parent
                    text: "No matching windows"
                    color: Theme.colors.muted
                }
            }
            GroupMembershipStrip {
                x: 20
                y: footer.y + 10
                width: parent.width - 40
                z: 30
                controller: overview.shell.groupMembershipDrag
            }
            OverviewFooter {
                id: footer
                overview: content.overview
                x: 20
                y: grid.y + grid.height + 17
                width: parent.width - 40
            }
        }
    }
    OverviewGroupsDialog {
        id: groupsDialog
        overview: content.overview
        manageGroups: content.groupsButton
    }
    OverviewRemovalDialog {
        id: removeDialog
        overview: content.overview
    }
}
