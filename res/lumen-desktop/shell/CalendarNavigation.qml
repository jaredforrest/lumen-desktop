import QtQuick

Row {
    required property var controller
    anchors.right: parent.right
    y: controller.navigationY
    spacing: 3
    CalendarTool {
        label: "‹"
        Accessible.name: "Previous " + controller.view.toLowerCase()
        onClicked: controller.step(-1)
    }
    CalendarTool {
        label: "Today"
        onClicked: controller.choose(new Date())
    }
    CalendarTool {
        label: "›"
        Accessible.name: "Next " + controller.view.toLowerCase()
        onClicked: controller.step(1)
    }
}
