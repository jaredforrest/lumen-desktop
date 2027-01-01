import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell

Item {
    id: toolbar
    required property var controller
    readonly property var calendar: controller.calendarState
    property alias searchField: search
    width: parent.width
    height: controller.toolbarHeight
    function handleKey(event) {
        if (InputOwnership.textOwns(event, toolbar.Window.window)) {
            event.accepted = false;
            return;
        }
        if (event.key === Qt.Key_Escape) {
            controller.inspector = false;
            calendar.editing = false;
            event.accepted = true;
            return;
        }
        if (!(event.modifiers & Qt.ControlModifier))
            return;
        switch (event.key) {
        case Qt.Key_T:
            controller.choose(new Date());
            break;
        case Qt.Key_1:
        case Qt.Key_2:
        case Qt.Key_3:
        case Qt.Key_4:
            controller.view = ["Day", "Week", "Month", "Year"][event.key - Qt.Key_1];
            break;
        case Qt.Key_N:
            controller.create(controller.selected);
            break;
        case Qt.Key_R:
            calendar.send({
                action: "sync"
            });
            break;
        case Qt.Key_F:
            search.forceActiveFocus();
            break;
        case Qt.Key_W:
            controller.visible = false;
            break;
        default:
            return;
        }
        event.accepted = true;
    }
    Rectangle {
        x: controller.sidebarWidth
        width: parent.width - x
        height: controller.toolbarHeight
        color: Theme.black ? "#000000" : Theme.dark ? "#29292c" : "#f7f7f8"
    }
    MouseArea {
        x: 0
        y: 0
        width: parent.width
        height: controller.toolbarHeight
        onPressed: if (toolbar.Window.window)
            toolbar.Window.window.startSystemMove()
    }
    WindowControls {
        windowName: "Calendar"
        windowActive: toolbar.Window.window ? toolbar.Window.window.active : false
        onTriggered: action => {
            const w = toolbar.Window.window;
            if (action === 0) {
                controller.visible = false;
                return;
            }
            if (!w)
                return;
            if (action === 1) {
                if (Quickshell.env("SWAYSOCK")) {
                    controller.minimized = true;
                    Quickshell.execDetached(["swaymsg",
                            '[app_id="org.quickshell" title="^Calendar$"] move scratchpad']);
                } else
                    w.showMinimized();
            } else {
                if (w.visibility === Window.FullScreen)
                    w.showNormal();
                else
                    w.showFullScreen();
            }
        }
    }
    CalendarTool {
        x: 94
        y: 12
        label: "☷"
        Accessible.name: "Show or hide calendars"
        onClicked: controller.sidebar = !controller.sidebar
    }
    CalendarTool {
        x: 134
        y: 12
        label: "+"
        Accessible.name: "New event"
        Accessible.description: calendar.busy ? "Loading calendars" : calendar.writableCalendars.length ?
            "Create an event" : "Connect an editable Google calendar to create events"
        enabled: calendar.writableCalendars.length > 0 && !calendar.busy
        onClicked: controller.create(controller.selected)
    }
    Row {
        id: viewTabs
        x: controller.compactToolbar ? (parent.width - width) / 2 : controller.sidebarWidth + (
            parent.width - controller.sidebarWidth - width) / 2
        y: controller.compactToolbar ? 52 : 12
        spacing: 1
        Repeater {
            model: ["Day", "Week", "Month", "Year"]
            delegate: CalendarTool {
                required property string modelData
                label: modelData
                width: Math.max(60, implicitWidth)
                background: Rectangle {
                    radius: 6
                    color: controller.view === parent.modelData ? (
                        Theme.dark ? "#555559" : "#dedee1") : parent.hovered ? Theme.colors.hover : "transparent"
                }
                onClicked: controller.view = modelData
            }
        }
    }
    DesktopTextField {
        id: search
        width: controller.width < 900 ? 100 + (Theme.textRole("label") - 12) * 5 : 155
        height: Math.max(28, Theme.textRole("label") + 14)
        anchors.right: parent.right
        anchors.rightMargin: 16
        y: 12
        placeholderText: "Search"
        font.family: Theme.font
        font.pixelSize: Theme.textRole("label")
        color: Theme.colors.text
        placeholderTextColor: Theme.colors.muted
        selectByMouse: true
        Accessible.name: "Search this month's events"
        background: Rectangle {
            radius: 6
            color: Theme.colors.field
            border.color: parent.activeFocus ? Theme.colors.accent : Theme.hairline
        }
    }
}
