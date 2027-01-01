import QtQuick
import QtQuick.Controls

Popup {
    id: networkPopup
    required property var hostWindow
    modal: true
    focus: true
    width: Math.min(620, hostWindow.width - 32)
    height: Math.min(760, hostWindow.height - 32)
    x: (hostWindow.width - width) / 2
    y: 16
    padding: 16
    background: Rectangle {
        radius: 14
        color: Theme.colors.background
        border.color: Theme.outline
    }
    contentItem: Column {
        spacing: 9
        ScrollView {
            id: networkScroll
            width: parent.width
            height: parent.height - 42
            clip: true
            ScrollBar.vertical: DesktopScrollBar {}
            NetworkLocationsPane {
                width: networkScroll.availableWidth
                service: hostWindow.locations
                onOpenLocalFolder: path => {
                    networkPopup.close();
                    hostWindow.navigate(path);
                }
            }
        }
        DialogButton {
            width: parent.width
            height: 32
            text: "Done"
            onClicked: networkPopup.close()
        }
    }
}
