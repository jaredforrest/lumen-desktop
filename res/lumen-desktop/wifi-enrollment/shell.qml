import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import Quickshell

ShellRoot {
    id: root
    // Only the immutable Desktop adapter supplies this preview. The privileged
    // writer separately validates the request and authorizes the change.
    property var offer: null
    Component.onCompleted: {
        try {
            const item = JSON.parse(Quickshell.env("LUMEN_WIFI_REVIEW"))
            const uuid = /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/
            if (!["bind","reserve","revoke"].includes(item.action) ||
                !uuid.test(item.account) || !uuid.test(item.item) ||
                (item.action !== "reserve" && !uuid.test(item.profile)) ||
                ![item.ssid,item.email,item.origin].every(s=>typeof s==="string" && s.trim() && s.length<=160 &&
                        !/[\x00-\x1f\x7f\u2028-\u202e\u2066-\u2069]/.test(s)))
                throw Error()
            root.offer = item
        } catch (e) { Qt.callLater(() => Qt.exit(1)) }
    }
    Timer { running:true; interval:45000; onTriggered:Qt.exit(1) }
    Window {
        id: dialog
        visible: !!root.offer
        title: "Lumen Wi-Fi"
        width: 540; height: 520; minimumWidth: 460; minimumHeight: 460
        color: systemPalette.window
        SystemPalette { id: systemPalette }
        readonly property var info: root.offer || ({})
        readonly property bool removeLink: info.action==="revoke"
        onClosing: Qt.exit(1)
        Shortcut { sequence:"Escape"; onActivated:Qt.exit(1) }
        ColumnLayout {
            anchors.fill: parent
            anchors.margins: 24
            spacing: 12
            Label {
                text: dialog.removeLink ? "Unlink from Bitwarden?" : "Link Wi-Fi to Bitwarden?"
                font.pixelSize: 23; font.bold: true
            }
            Label {
                Layout.fillWidth:true; wrapMode:Text.Wrap; textFormat:Text.PlainText
                text: dialog.removeLink
                    ? "Stop future transfers for this network. The saved password and current connection will " +
                        "stay on this machine."
                    : "You’ll approve each password transfer in Bitwarden. Once saved, this machine can connect " +
                        "even before login."
            }
            ScrollView { id: scroller
                Layout.fillWidth:true; Layout.fillHeight:true
                contentWidth: availableWidth
                Column {
                    width: scroller.availableWidth; spacing:10
                    Repeater {
                        model: root.offer ? [
                            ["Network", JSON.stringify(dialog.info.ssid)],
                            ["Bitwarden account", dialog.info.email + "  ·  " + dialog.info.origin],
                            ["Local profile", dialog.info.profile || "New system profile on first save"],
                            ["Vault item ID", dialog.info.item],
                            ["Account ID", dialog.info.account]
                        ] : []
                        delegate: Column {
                            required property var modelData
                            width: parent.width; spacing:2
                            Label { text:modelData[0]; font.bold:true; font.pixelSize:12 }
                            Label { width:parent.width; text:modelData[1]; textFormat:Text.PlainText;
                                wrapMode:Text.Wrap; elide:Text.ElideNone }
                        }
                    }
                }
            }
            RowLayout {
                Layout.fillWidth:true
                Item { Layout.fillWidth:true }
                Button { text:"Cancel"; focus:true; onClicked:Qt.exit(1) }
                Button {
                    text: dialog.removeLink ? "Unlink network" : "Link network"
                    enabled:dialog.active && !!root.offer
                    onClicked:Qt.exit(42)
                }
            }
        }
    }
}
