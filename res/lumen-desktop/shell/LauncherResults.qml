import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell

Item {
    required property var launcher
    required property var clipboard

    function reveal(index) {
        if (launcher.gridMode) grid.positionViewAtIndex(index, GridView.Contain);
        else list.positionViewAtIndex(index, ListView.Contain);
    }
    id:rows;anchors.left:parent.left;anchors.top:parent.top;anchors.bottom:parent.bottom;
        width:launcher.splitPreview?parent.width-300:parent.width
    visible:!launcher.previewOpen || launcher.splitPreview
    PanelLabel {
        visible:launcher.showingResults && launcher.results.length===0 && launcher.provider!=="Clipboard";
            anchors.centerIn:parent
        text:launcher.service.searching && (launcher.provider==="Files" || launcher.provider==="All")?"Searching…":
            launcher.provider==="Files" && !launcher.queryText.trim()?"Type a filename to search":"No results found"
        color:Theme.colors.muted
    }
    Column {
        visible:launcher.provider==="Clipboard" && !clipboard.enabled
        x:20;y:10;width:parent.width-40;spacing:6
        PanelLabel {width:parent.width;wrapMode:Text.WordWrap;text:
                "Clipboard history is off. Enabling it saves future supported copied text on this computer. " +
                    "Sensitive text may be included unless its source marks it secret.";
            font.pixelSize:Theme.textSize(12)}
        DialogButton {text:"Enable Clipboard History";enabled:!clipboard.busy;onClicked:clipboard.enable()}
    }
    component ResultTile: Rectangle {
        required property var controller
        required property var modelData
        required property int index
        property string focusKey: ""
        activeFocusOnTab: true
        enabled: !controller.service.opening
        Accessible.role: Accessible.Button
        Accessible.name: modelData.title
        Accessible.description: controller.resultDescription(modelData)
        Accessible.selected: index === controller.selectedIndex
        Accessible.onPressAction: if (enabled && visible) controller.activateResult(controller.resultKey(modelData))
        onActiveFocusChanged: {
            if (activeFocus) {
                focusKey = controller.resultKey(modelData)
                controller.selectedIndex = index
            }
        }
        onModelDataChanged: {
            if (activeFocus && focusKey && focusKey !== controller.resultKey(modelData)) controller.focusSearch()
        }
        Component.onDestruction: if (activeFocus) controller.focusSearch()
        Keys.onReturnPressed: controller.activateResult(focusKey)
        Keys.onSpacePressed: controller.activateResult(focusKey)
        border.width: activeFocus ? 2 : 0
        border.color: Theme.colors.accent
    }
    ListView {
        id:list;visible:launcher.showingResults && !launcher.gridMode && (launcher.provider!=="Clipboard" ||
                clipboard.enabled);anchors.fill:parent;anchors.leftMargin:10;anchors.rightMargin:10;clip:true;
            model:launcher.results
        delegate: ResultTile {
            controller: rows.launcher
            width:list.width;height:launcher.listRowHeight;radius:9;
                color:launcher.selectedIndex===index?Theme.selection:"transparent"
            AppIcon {visible:modelData.kind==="app";x:12;anchors.verticalCenter:parent.verticalCenter;width:28;
                height:28;fallbackName:modelData.entry ? modelData.entry.name : "";
                iconSource:launcher.icon(modelData);calendarDate:launcher.shell.currentDate;
                sourceSize.width:64;sourceSize.height:64}
            SystemGlyph {visible:modelData.kind!=="app";x:14;anchors.verticalCenter:parent.verticalCenter;width:24;
                height:24;name:modelData.kind==="file"?(modelData.folder?"folder":"document"):modelData.glyph || "info";
                ink:modelData.kind==="file" && modelData.folder?Theme.colors.accent:Theme.colors.text}
            PanelLabel {id:resultTitle;x:52;y:6;width:parent.width-80;text:modelData.title;textFormat:Text.PlainText;
                font.pixelSize:Theme.textSize(14)}
            PanelLabel {x:52;y:Math.max(28,6+resultTitle.implicitHeight+4);width:parent.width-80;
                text:modelData.kind==="file"?modelData.subtitle.replace(Quickshell.env("HOME"),"~"):modelData.subtitle;
                textFormat:Text.PlainText;font.pixelSize:Theme.textSize(10);color:Theme.colors.muted}
            MouseArea {anchors.fill:parent;hoverEnabled:true;property string pressedKey:"";
                onEntered:launcher.selectedIndex=index;onPressed:pressedKey=launcher.resultKey(modelData);
                onCanceled:pressedKey="";onClicked:{launcher.launchKey(pressedKey,false);pressedKey="";}}
        }
    }
    GridView {
        id:grid;visible:launcher.gridMode;anchors.fill:parent;anchors.leftMargin:12;anchors.rightMargin:12;clip:true;
            model:launcher.results
        cellWidth:width/5;cellHeight:launcher.gridRowHeight
        delegate: ResultTile {
            controller: rows.launcher
            width:grid.cellWidth-4;height:launcher.gridRowHeight-4;radius:10;
                color:launcher.selectedIndex===index?Theme.selection:"transparent"
            AppIcon {anchors.horizontalCenter:parent.horizontalCenter;y:8;width:52;height:52;
                fallbackName:modelData.entry ? modelData.entry.name : "";
                iconSource:launcher.icon(modelData);calendarDate:launcher.shell.currentDate;sourceSize.width:128;
                sourceSize.height:128}
            PanelLabel {x:5;y:67;width:parent.width-10;text:modelData.title;textFormat:Text.PlainText;
                font.pixelSize:Theme.textSize(11);horizontalAlignment:Text.AlignHCenter}
            MouseArea {anchors.fill:parent;hoverEnabled:true;property string pressedKey:"";
                onEntered:launcher.selectedIndex=index;onPressed:pressedKey=launcher.resultKey(modelData);
                onCanceled:pressedKey="";onClicked:{launcher.launchKey(pressedKey,false);pressedKey="";}}
        }
    }
}
