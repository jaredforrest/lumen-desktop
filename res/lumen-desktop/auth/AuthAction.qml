import QtQuick
import QtQuick.Controls

Button {
    focusPolicy: Qt.StrongFocus
    background: Rectangle {
        radius: height / 2
        color: parent.down ? "#60ffffff" : parent.hovered ? "#45ffffff" : "#25ffffff"
        border.width: parent.activeFocus ? 2 : 0
        border.color: "white"
    }
}
