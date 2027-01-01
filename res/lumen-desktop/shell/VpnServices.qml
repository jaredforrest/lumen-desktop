import QtQuick
import QtQuick.Controls

Rectangle {
    required property var panel

    width: parent.width
    height: services.height
    radius: 10
    color: Theme.colors.surface
    border.color: Theme.hairline
    clip: true
    Column {
        id: services
        width: parent.width
        Repeater {
            model: 2
            Item {
                required property int index
                readonly property bool isMullvad: index === 0
                readonly property bool connected: isMullvad ?
                    panel.service.mullvad.state === "connected" : panel.service.tailscale.online
                readonly property string label: isMullvad ? "Mullvad VPN" : "Tailscale"
                width: services.width
                height: 60
                AbstractButton {
                    id: toggle
                    anchors.fill: parent
                    enabled: !panel.service.busy && (parent.isMullvad ? panel.service.mullvad.installed &&
                            panel.service.mullvad.account : panel.service.tailscale.installed)
                    Accessible.name: parent.label + ", " + stateLabel.text + ", " + (!parent.isMullvad &&
                            panel.needsTailscaleLogin ? "sign in" : parent.connected ? "disconnect" : "connect")
                    onClicked: panel.service.run(parent.isMullvad ? (parent.connected ? "mullvad-disconnect" :
                            "mullvad-connect") : (parent.connected ? "tailscale-disconnect" :
                            panel.needsTailscaleLogin ? "tailscale-login" : "tailscale-connect"))
                    background: Rectangle {
                        color: toggle.hovered || toggle.activeFocus ? Theme.colors.hover : "transparent"
                    }
                    contentItem: Item {
                        Rectangle {
                            x: 14
                            anchors.verticalCenter: parent.verticalCenter
                            width: 28
                            height: 28
                            radius: 7
                            color: toggle.parent.isMullvad ? "#d74540" : "#77767d"
                            SystemGlyph {
                                anchors.centerIn: parent
                                name: "network"
                                width: 18
                                height: 18
                                ink: "white"
                            }
                        }
                        Column {
                            x: 52
                            width: parent.width - x - (!toggle.parent.isMullvad && panel.needsTailscaleLogin ? 108 : 66)
                            anchors.verticalCenter: parent.verticalCenter
                            spacing: 2
                            PanelLabel {
                                width: parent.width
                                text: toggle.parent.label
                                font.weight: Font.Medium
                                elide: Text.ElideRight
                            }
                            PanelLabel {
                                id: stateLabel
                                width: parent.width
                                elide: Text.ElideRight
                                color: Theme.colors.muted
                                font.pixelSize: 11
                                text: toggle.parent.isMullvad ? (!panel.service.mullvad.installed ?
                                        "Not installed" : !panel.service.mullvad.account ?
                                        "Sign-in required" : toggle.parent.connected ? "Connected" + (
                                        panel.service.mullvad.location ? " · " + panel.service.mullvad.location :
                                        "") : panel.service.mullvad.state === "connecting" ? "Connecting…" :
                                        panel.service.mullvad.state === "disconnecting" ? "Disconnecting…" :
                                        "Disconnected") : (!panel.service.tailscale.installed ?
                                        "Not installed" : toggle.parent.connected ? "Connected" + (
                                        panel.service.tailscale.tailnet ? " · " + panel.service.tailscale.tailnet :
                                        "") : panel.service.tailscale.state === "NeedsLogin" ?
                                        "Sign-in required" : panel.service.tailscale.state === "Stopped" ?
                                        "Disconnected" : panel.service.tailscale.state)
                            }
                        }
                        DialogButton {
                            objectName: toggle.parent.isMullvad ? "" : "tailscaleSignIn"
                            visible: !toggle.parent.isMullvad && panel.needsTailscaleLogin
                            anchors.right: parent.right
                            anchors.rightMargin: 12
                            anchors.verticalCenter: parent.verticalCenter
                            text: "Sign In…"
                            enabled: !panel.service.busy
                            onClicked: panel.service.run("tailscale-login")
                        }
                        Rectangle {
                            anchors.right: parent.right
                            anchors.rightMargin: 14
                            anchors.verticalCenter: parent.verticalCenter
                            width: 34
                            height: 21
                            radius: 11
                            color: toggle.parent.connected ? Theme.colors.accent : Theme.colors.field
                            visible: toggle.parent.isMullvad || !panel.needsTailscaleLogin
                            opacity: toggle.enabled ? 1 : 0.55
                            Rectangle {
                                x: toggle.parent.connected ? 15 : 2
                                y: 2
                                width: 17
                                height: 17
                                radius: 9
                                color: "white"
                                border.color: Theme.dark ? "#33000000" : "#22000000"
                            }
                        }
                    }
                }
                Rectangle {
                    visible: index === 0
                    x: 52
                    y: 59
                    width: parent.width - x
                    height: 1
                    color: Theme.hairline
                }
            }
        }
    }
}
