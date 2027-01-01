import QtQuick

Column {
    required property var preview

    visible: !preview.isFiles
    x: preview.contentX
    y: 76
    width: parent.width - x - 24
    spacing: 18
    PanelLabel {
        text: preview.page
        font.pixelSize: 24
        font.weight: Font.DemiBold
    }
    Rectangle {
        visible: preview.page === "Appearance"
        width: parent.width
        height: 151
        radius: 12
        color: Theme.colors.surface
        border.color: Theme.hairline
        Row {
            x: 18
            y: 18
            spacing: 16
            Repeater {
                model: ["Light", "Dark", "Auto"]
                Column {
                    required property string modelData
                    spacing: 9
                    width: (preview.width - preview.contentX - 92) / 3
                    Rectangle {
                        width: parent.width
                        height: 86
                        radius: 8
                        color: modelData === "Dark" ? "#27272a" : "#f1f1f4"
                        border.width: modelData === "Auto" ? 3 : 1
                        border.color: modelData === "Auto" ? Theme.colors.accent : Theme.outline
                        clip: true
                        Rectangle {
                            visible: modelData === "Auto"
                            x: parent.width / 2
                            width: parent.width / 2
                            height: parent.height
                            radius: 8
                            color: "#27272a"
                        }
                        Rectangle {
                            x: 8
                            y: 10
                            width: parent.width - 16
                            height: 8
                            radius: 3
                            color: modelData === "Dark" ? "#636368" : "#c6c6cd"
                        }
                        Rectangle {
                            x: 8
                            y: 26
                            width: parent.width * .27
                            height: 51
                            radius: 4
                            color: modelData === "Dark" ? "#424248" : "#d8d8df"
                        }
                        Rectangle {
                            x: parent.width * .4
                            y: 28
                            width: parent.width * .5
                            height: 6
                            radius: 2
                            color: modelData === "Dark" ? "#53535a" : "#d8d8df"
                        }
                        Rectangle {
                            x: parent.width * .4
                            y: 40
                            width: parent.width * .4
                            height: 6
                            radius: 2
                            color: modelData === "Dark" ? "#53535a" : "#d8d8df"
                        }
                        Rectangle {
                            visible: modelData === "Auto"
                            anchors.fill: parent
                            radius: 8
                            color: "transparent"
                            border.width: 3
                            border.color: Theme.colors.accent
                        }
                    }
                    PanelLabel {
                        width: parent.width
                        text: modelData
                        horizontalAlignment: Text.AlignHCenter
                        font.pixelSize: 12
                    }
                }
            }
        }
    }
    Rectangle {
        visible: preview.page === "Appearance"
        width: parent.width
        height: 54
        radius: 11
        color: Theme.colors.surface
        border.color: Theme.hairline
        PanelLabel {
            x: 14
            anchors.verticalCenter: parent.verticalCenter
            text: "Accent colour"
        }
        Row {
            anchors.right: parent.right
            anchors.rightMargin: 16
            anchors.verticalCenter: parent.verticalCenter
            spacing: 8
            Repeater {
                model: ["#8e8e93", "#007aff", "#a855c7", "#ee5d9b", "#ff453a", "#ff9f0a", "#ffd60a", "#30b65c"]
                Rectangle {
                    required property string modelData
                    width: 18
                    height: 18
                    radius: 9
                    color: modelData
                    border.width: modelData === "#007aff" ? 3 : 0
                    border.color: Theme.colors.text
                }
            }
        }
    }
    Repeater {
        model: preview.page === "Appearance" ? [
            {
                name: "Appearance schedule",
                value: "Sunrise / sunset · London"
            }
        ] : preview.page === "General" ? [
            {
                name: "Operating system",
                value: "NixOS"
            },
            {
                name: "Desktop",
                value: "Sway"
            }
        ] : [
            {
                name: "Output device",
                value: "Manage in audio settings"
            }
        ]
        Rectangle {
            required property var modelData
            width: parent.width
            height: 46
            radius: 10
            color: Theme.colors.surface
            border.color: Theme.hairline
            PanelLabel {
                x: 14
                anchors.verticalCenter: parent.verticalCenter
                text: modelData.name
                font.pixelSize: 12
            }
            PanelLabel {
                anchors.right: parent.right
                anchors.rightMargin: 14
                anchors.verticalCenter: parent.verticalCenter
                text: modelData.value
                color: Theme.colors.muted
                font.pixelSize: 11
            }
        }
    }
    Rectangle {
        visible: preview.page === "Sound"
        width: 180
        height: 30
        radius: 8
        color: Theme.colors.surface
        border.color: Theme.hairline
        PanelLabel {
            anchors.centerIn: parent
            text: "Open Sound Settings…"
            font.pixelSize: 12
        }
        MouseArea {
            anchors.fill: parent
            onClicked: AppLaunch.run(["pavucontrol"])
        }
    }
}
