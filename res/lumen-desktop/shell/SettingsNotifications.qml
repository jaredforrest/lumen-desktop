import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell

Column {
    required property var controller
    visible: controller.page === "Notifications"
    width: parent.width
    spacing: 12
    PanelLabel {
        text: "Show notification previews"
    }
    DesktopComboBox {
        objectName:"settings-control-show-notification-previews"
        width: parent.width
        model: ["Always", "When Unlocked", "Never"]
        currentIndex: ["always", "when_unlocked", "never"].indexOf(controller.service.notificationsPreferences.preview)
        enabled: controller.service.available && !controller.interactionBusy
        Accessible.name: "Show notification previews"
        onActivated: index => controller.service.setNotificationPreference("preview",
            ["always", "when_unlocked", "never"][index])
    }
    PanelLabel {
        width: parent.width
        wrapMode: Text.WordWrap
        text: "Never hides message content and actions while keeping the " +
            "source application and time visible. Previews while locked also require system permission."
        font.pixelSize: Theme.textSize(11)
        color: Theme.colors.muted
    }
    SettingsToggle {
        objectName:"settings-control-do-not-disturb"
        width: parent.width
        text: "Do Not Disturb"
        detail: "Silence banners while keeping notifications in Notification Centre"
        checked: controller.shell.notifications.dnd
        enabled: controller.shell.notifications.available
        onClicked: controller.shell.notifications.command({
            action: "dnd",
            enabled: checked
        })
    }
    Repeater {
        model: controller.shell.notifications.applications
        Column {
            required property var modelData
            width: parent.width
            spacing: 5
            PanelLabel {
                width: parent.width
                text: modelData.name
                textFormat: Text.PlainText
                font.weight: Font.DemiBold
            }
            DesktopComboBox {
                width: parent.width
                model: ["Banners and history", "History only", "Off"]
                currentIndex: ["banners", "silent",
                    "off"].indexOf(controller.shell.notifications.policies[parent.modelData.key] || "banners")
                Accessible.name: parent.modelData.name + " notification policy"
                onActivated: index => controller.shell.notifications.command({
                        action: "policy",
                        app: parent.modelData.key,
                        policy: ["banners", "silent", "off"][index]
                    })
            }
        }
    }
    ControlRow {
        objectName:"settings-control-open-notification-centre"
        width: parent.width
        text: "Open Notification Centre"
        detail: controller.shell.notifications.history.length + " saved notifications"
        onClicked: {
            controller.visible = false;
            controller.shell.showMenu("Date");
        }
    }
    PanelLabel {
        width: parent.width
        wrapMode: Text.WordWrap
        text: controller.shell.notifications.available ? "Notifications are available." : "Connecting to notifications…"
        color: Theme.colors.muted
    }
    PanelLabel {
        visible: controller.shell.notifications.error !== ""
        width: parent.width
        wrapMode: Text.WordWrap
        text: controller.shell.notifications.error
        color: Theme.colors.muted
    }
}
