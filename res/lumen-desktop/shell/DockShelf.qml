import QtQuick

Rectangle {
    required property var controller

    anchors.bottom: parent.bottom
    width: parent.width
    height: controller.shelfThickness
    radius: 22
    color: Theme.black || Theme.preferences.reduceTransparency ? Theme.colors.background : Theme.compositorEffects ? (
        Theme.dark ? "#b8323236" : "#c8dedee3") : (Theme.dark ? "#e6323236" : "#e6dedee3")
    border.color: Theme.outline
    border.width: 1
}
