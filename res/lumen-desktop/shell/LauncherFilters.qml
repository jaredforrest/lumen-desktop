import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell

Item {
    required property var launcher
    width: parent.width
    height: Math.max(40, filterFlow.implicitHeight + 15)
    Flow {id:filterFlow;x:16;width:parent.width-104;spacing:3
        Repeater {
            model:launcher.providerChoices
            AbstractButton {
                id:filterButton
                required property string modelData
                width:filterLabel.implicitWidth+18;height:Math.max(25,filterLabel.implicitHeight+10)
                contentItem:PanelLabel {id:filterLabel;text:filterButton.modelData;font.pixelSize:Theme.textSize(11);
                    horizontalAlignment:Text.AlignHCenter;verticalAlignment:Text.AlignVCenter}
                background:Rectangle {radius:12;
                    color:filterButton.modelData===launcher.provider?Theme.selection:filterButton.activeFocus?
                        Theme.colors.hover:"transparent"}
                onClicked:launcher.setProvider(modelData)
                Accessible.name:modelData+(modelData===launcher.provider?", selected":"")
            }
        }
    }
    Row {anchors.right:parent.right;anchors.rightMargin:18;spacing:4
        AbstractButton {
            width:28;height:25;leftPadding:6;rightPadding:6;topPadding:4.5;bottomPadding:4.5;checkable:true;
            checked:launcher.previewOpen
            contentItem:SystemGlyph {name:"info";width:16;height:16;Accessible.ignored:true}
            background:Rectangle {radius:6;color:launcher.previewOpen?Theme.selection:"transparent";
                border.width:parent.activeFocus?2:0;border.color:Theme.colors.accent}
            onClicked:launcher.previewOpen=!launcher.previewOpen
            Accessible.name:"Toggle preview";Accessible.role:Accessible.CheckBox
        }
        AbstractButton {
            width:28;height:25;leftPadding:6;rightPadding:6;topPadding:4.5;bottomPadding:4.5;checkable:true;
            checked:launcher.gridMode;enabled:launcher.providerEnabled("Applications")
            contentItem:SystemGlyph {name:launcher.gridMode?"list":"grid";width:16;height:16;Accessible.ignored:true}
            background:Rectangle {radius:6;color:launcher.gridMode?Theme.selection:"transparent";
                border.width:parent.activeFocus?2:0;border.color:Theme.colors.accent}
            onClicked:{if(launcher.providerEnabled("Applications")){launcher.provider="Applications";
                    launcher.gridMode=!launcher.gridMode;}}
            Accessible.name:"Application grid";Accessible.role:Accessible.CheckBox
        }
    }
}
