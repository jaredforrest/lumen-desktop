import QtQuick
import Quickshell

ShellRoot {
    id: root
    property var jobs: JSON.parse(Quickshell.env("LUMEN_ICON_RENDER_JOBS"))
    property int index: -1
    function next() {
        index++;
        if (index === jobs.length) { console.log("ICON_RENDER_PASS " + index); Qt.quit(); return; }
        picture.source = jobs[index].source;
    }
    FloatingWindow {
        visible: true
        implicitWidth: 192
        implicitHeight: 192
        color: "transparent"
        Item {
            id: surface
            anchors.fill: parent
            Image {
                id: picture
                anchors.fill: parent
                sourceSize: Qt.size(192, 192)
                fillMode: Image.PreserveAspectFit
                onStatusChanged: {
                    if (status === Image.Error) {console.error("ICON_RENDER_FAIL " + source); Qt.quit();}
                    if (status === Image.Ready) Qt.callLater(() => {
                        if (!surface.grabToImage(result => {
                            if (!result.saveToFile(root.jobs[root.index].target)) {
                                console.error("ICON_RENDER_FAIL save");Qt.quit();return;}
                            Qt.callLater(root.next);
                        }, Qt.size(192,192))) {console.error("ICON_RENDER_FAIL grab");Qt.quit();}
                    });
                }
            }
        }
    }
    Component.onCompleted: Qt.callLater(next)
}
