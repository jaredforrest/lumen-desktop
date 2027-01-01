import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell

Column {
    required property var controller
    width: parent.width
    spacing: 12
    PanelLabel {
        text: "Windows"
        font.weight: Font.DemiBold
    }
    PanelLabel {
        text: "Application windows in a group"
    }
    DesktopComboBox {
        objectName:"settings-control-group-window-presentation"
        width: parent.width
        model: ["All together", "One at a time"]
        currentIndex: ["all_together",
            "one_at_a_time"].indexOf(controller.service.windowsPreferences.groupWindowMode || "all_together")
        enabled: controller.service.available && !controller.interactionBusy &&
            !!controller.shell.windowGroupPresentation && controller.shell.windowGroupPresentation.available === true &&
            controller.shell.windowGroupPresentation.presentationSupported === true &&
            controller.shell.windowGroupPresentation.locked === false
        Accessible.name: "Application windows in a group"
        Accessible.description: "Show each application's windows all together or one at a time in the selected group"
        onActivated: index => controller.service.setWindowPreference("groupWindowMode",
            ["all_together", "one_at_a_time"][index])
    }
    PanelLabel {
        width: parent.width
        wrapMode: Text.WordWrap
        color: Theme.colors.muted
        font.pixelSize: Theme.textSize(11)
        text: !controller.shell.windowGroupPresentation ||
            controller.shell.windowGroupPresentation.presentationSupported !== true ?
            "This desktop session does not support group window presentation." :
            controller.shell.windowGroupPresentation.locked ? "Group window presentation is unavailable while locked." :
            "One at a time keeps the most recently focused window of each application " +
            "and its dialogs visible. Other windows retain their placement."
    }
    PanelLabel {
        width: parent.width
        wrapMode: Text.WordWrap
        visible: !!controller.shell.windowGroupPresentationError
        text: controller.shell.windowGroupPresentationError || ""
        color: Theme.errorText
    }
    Button {
        text: "Retry group presentation"
        visible: !!controller.shell.windowGroupPresentationError
        enabled: !!controller.shell.windowGroupPresentation &&
            controller.shell.windowGroupPresentation.available === true &&
            controller.shell.windowGroupPresentation.presentationSupported === true &&
            controller.shell.windowGroupPresentation.locked === false
        onClicked: controller.shell.retryGroupPresentation()
        Accessible.name: "Retry group presentation"
    }
}
