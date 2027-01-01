import QtQuick
import QtQuick.Controls

Column {
    id: root
    required property var service
    property bool compact: false
    readonly property bool needsTailscaleLogin: service.tailscale.state === "NeedsLogin" ||
        service.tailscale.state === "NoState"
    signal backRequested()
    signal settingsRequested()
    width: compact ? 300 : parent.width
    spacing: compact ? 10 : 13

    function expiryLabel(value) {
        if (!value || !/^\d{4}-\d{2}-\d{2}$/.test(value)) return "Signed in"
        const parts = value.split("-")
        return "Expires " + Qt.formatDate(new Date(Number(parts[0]), Number(parts[1]) - 1,
                Number(parts[2])), "d MMM yyyy")
    }

    ControlRow { visible: root.compact; width: parent.width; text: "‹  Control Centre";
        onClicked: root.backRequested() }
    PanelLabel { width: parent.width; text: "VPN"; font.pixelSize: root.compact ? 15 : 22; font.weight: Font.DemiBold }
    PanelLabel { visible: !root.compact; text: "VPN services"; color: Theme.colors.muted; font.pixelSize: 11 }
    VpnServices { panel: root }

    PanelLabel { visible: !root.compact; text: "Mullvad VPN"; color: Theme.colors.muted; font.pixelSize: 11 }
    Rectangle {
        visible: !root.compact; width: parent.width; height: mullvadDetails.height
        radius: 10; color: Theme.colors.surface; border.color: Theme.hairline; clip: true
        Column {
            id: mullvadDetails; width: parent.width
            Item {
                width: parent.width; height: 44
                PanelLabel { x: 14; anchors.verticalCenter: parent.verticalCenter; text: "Account" }
                PanelLabel {
                    anchors.right: signInButton.visible ? signInButton.left : parent.right
                    anchors.rightMargin: 14; anchors.verticalCenter: parent.verticalCenter
                    text: root.service.mullvad.account ? root.expiryLabel(
                        root.service.mullvad.expires) : "Not signed in"
                    color: Theme.colors.muted; font.pixelSize: 11
                }
                DialogButton {
                    id: signInButton; visible: !root.service.mullvad.account && root.service.mullvad.installed
                    anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
                    text: "Sign In…"; enabled: !root.service.busy; onClicked: loginDialog.open()
                }
            }
            Rectangle { x: 14; width: parent.width - x; height: 1; color: Theme.hairline }
            Item {
                width: parent.width; height: 44
                PanelLabel { x: 14; anchors.verticalCenter: parent.verticalCenter; text: "Location" }
                DesktopComboBox {
                    anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(225, parent.width - 105)
                    model: ["Automatic", "United Kingdom", "United States", "Sweden",
                        "Germany", "Netherlands", "Switzerland"]
                    currentIndex: Math.max(0, ["any", "gb", "us", "se", "de", "nl",
                            "ch"].indexOf((root.service.mullvad.relay || "").split(" ").slice(-1)[0]))
                    Accessible.name: "Mullvad country"; enabled: root.service.mullvad.account && !root.service.busy
                    onActivated: index => root.service.run("mullvad-location", {
                            country: ["any", "gb", "us", "se", "de", "nl", "ch"][index]})
                }
            }
        }
    }

    PanelLabel { visible: !root.compact; text: "Tailscale"; color: Theme.colors.muted; font.pixelSize: 11 }
    Rectangle {
        visible: !root.compact; width: parent.width; height: tailscaleDetails.height
        radius: 10; color: Theme.colors.surface; border.color: Theme.hairline; clip: true
        Column {
            id: tailscaleDetails; width: parent.width
            Item {
                width: parent.width; height: 44
                PanelLabel { x: 14; anchors.verticalCenter: parent.verticalCenter; text: "Devices Online" }
                PanelLabel { anchors.right: parent.right; anchors.rightMargin: 14;
                    anchors.verticalCenter: parent.verticalCenter
                    text: root.service.tailscale.online ? String(root.service.tailscale.peers) : "—";
                    color: Theme.colors.muted }
            }
            Rectangle { x: 14; width: parent.width - x; height: 1; color: Theme.hairline }
            Item {
                width: parent.width; height: 44
                PanelLabel { x: 14; anchors.verticalCenter: parent.verticalCenter; text: "Exit Node" }
                DesktopComboBox {
                    id: exitChoice
                    anchors.right: parent.right; anchors.rightMargin: 12; anchors.verticalCenter: parent.verticalCenter
                    width: Math.min(225, parent.width - 105)
                    model: [{id: "", name: "None"}].concat(root.service.tailscale.exitNodes || [])
                    textRole: "name"
                    currentIndex: Math.max(0, model.findIndex(node => node.id === root.service.tailscale.exitNode))
                    Accessible.name: "Tailscale exit node"; enabled: root.service.tailscale.online && !root.service.busy
                    onActivated: index => root.service.run("tailscale-exit", {id: model[index].id})
                }
            }
        }
    }
    PanelLabel {
        visible: !root.compact && root.service.tailscale.exitNodes.length === 0
        width: parent.width; wrapMode: Text.WordWrap
        text: "No exit nodes available. Mullvad exit nodes require a separate Tailscale add-on."
        font.pixelSize: 11; color: Theme.colors.muted
    }
    PanelLabel {
        visible: !root.compact && root.service.mullvad.state === "connected" && root.service.tailscale.online
        width: parent.width; wrapMode: Text.WordWrap
        text: "Both services are connected. Check routing and DNS if internet access changes."
        font.pixelSize: 11; color: Theme.colors.muted
    }
    StatusMessage { width: parent.width;
        text: root.service.error || root.service.mullvad.error || root.service.tailscale.error || "";
        severity: "error" }
    ControlRow { visible: root.compact; width: parent.width; text: "VPN Settings…";
        onClicked: root.settingsRequested() }

    Dialog {
        id: loginDialog; modal: true; title: "Sign in to Mullvad"; standardButtons: Dialog.Ok | Dialog.Cancel
        anchors.centerIn: Overlay.overlay
        width: Math.min(380, Overlay.overlay ? Overlay.overlay.width - 32 : 380)
        onAccepted: { root.service.run("mullvad-login", {account: accountNumber.text.trim()}); accountNumber.text = "" }
        onRejected: accountNumber.text = ""
        contentItem: Column {
            spacing: 10
            PanelLabel { width: parent.width; wrapMode: Text.WordWrap
                text: "Enter your 16-digit Mullvad account number. It is sent to the local Mullvad client." }
            DesktopTextField { id: accountNumber; width: parent.width; echoMode: TextInput.Password
                inputMethodHints: Qt.ImhDigitsOnly; maximumLength: 16; Accessible.name: "Mullvad account number" }
        }
    }
}
