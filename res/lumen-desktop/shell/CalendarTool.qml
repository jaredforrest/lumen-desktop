import QtQuick
import QtQuick.Controls

AbstractButton {
    id:button;property string label;implicitWidth:Math.max(30,caption.implicitWidth+20);
    implicitHeight:Math.max(28,caption.implicitHeight+10)
    Accessible.name:label
    background:Rectangle {radius:6;color:button.pressed?Theme.colors.field:button.hovered?Theme.colors.hover:
            "transparent"}
    contentItem:PanelLabel {id:caption;text:button.label;horizontalAlignment:Text.AlignHCenter;
        verticalAlignment:Text.AlignVCenter;font.pixelSize:Theme.textRole("label")}
}
