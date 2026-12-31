import QtQuick
import QtQuick.Controls

ScrollView {
    id: calendarSidebarScroll
    required property var controller
    readonly property var calendar: controller.calendarState
    required property real statusHeight
    objectName:"calendar-sidebar-viewport";visible:controller.sidebar;x:12;y:controller.toolbarHeight+20;
    width:controller.sidebarWidth-24;height:Math.max(1,parent.height-y-45-statusHeight);clip:true
    FocusFlickable {id:calendarSidebarContent;clip:true;contentWidth:width;contentHeight:calendarSidebarColumn.height
    Column {id:calendarSidebarColumn;width:calendarSidebarScroll.availableWidth;spacing:6;
        onPositioningComplete:Qt.callLater(calendarSidebarContent.revealFocus)
        PanelLabel {text:"Calendars";font.pixelSize:Theme.textRole("metadata");font.weight:Font.DemiBold;
            color:Theme.colors.muted;bottomPadding:8}
        Repeater {model:controller.calendars
            delegate:AbstractButton {id:calButton;required property var modelData;width:controller.sidebarWidth-24;
                height:31+(Theme.textRole("label")-12)
                onClicked:{let keys=controller.hiddenCalendars.slice();const i=keys.indexOf(modelData.key);
                    if(i<0)keys.push(modelData.key);else keys.splice(i,1);controller.hiddenCalendars=keys;}
                Accessible.name:modelData.provider+" "+modelData.name;checkable:true;
                checked:!controller.hiddenCalendars.includes(modelData.key)
                background:Rectangle {radius:5;color:calButton.hovered?Theme.colors.hover:"transparent"}
                contentItem:Item {Rectangle {id:calendarMark;x:5;y:8;width:13;height:13;radius:3;
                        color:calButton.checked?controller.tint({provider:calButton.modelData.provider,
                            calendar:calButton.modelData.name}):"transparent";border.color:Theme.colors.muted;
                        PanelLabel {anchors.centerIn:parent;text:calButton.checked?"✓":"";
                            color:Theme.textOnOpaqueFill(calendarMark.color);font.pixelSize:10/* fixed mark symbol */}}
                    PanelLabel {x:26;width:parent.width-29;anchors.verticalCenter:parent.verticalCenter;
                        text:calButton.modelData.name;textFormat:Text.PlainText;elide:Text.ElideRight;
                        font.pixelSize:Theme.textRole("label")}}
            }
        }
        PanelLabel {visible:controller.calendars.length===0;width:parent.width;wrapMode:Text.WordWrap;
            text:calendar.loaded?"Add an account to see your calendars.":"Loading saved calendars…";
            font.pixelSize:Theme.textRole("label");color:Theme.colors.muted}
        PanelLabel {visible:calendar.loaded && controller.calendars.length>0 && calendar.writableCalendars.length===0;
            width:controller.sidebarWidth-24;wrapMode:Text.WordWrap;
            text:"These calendars are read-only. Connect an editable Google calendar to create events.";
            color:Theme.colors.muted;font.pixelSize:Theme.textRole("metadata")}
        CalendarTool {width:controller.sidebarWidth-24;label:"Accounts…";
            onClicked:controller.shell.openSettings("Internet Accounts")}
        CalendarTool {width:controller.sidebarWidth-24;label:calendar.refreshing?"Updating…":"Refresh Calendars";
            enabled:!calendar.busy && !calendar.refreshing;onClicked:calendar.send({action:"sync"})}
        PanelLabel {visible:!!calendar.syncError || !!calendar.error || !!calendar.backgroundError;width:parent.width;
            wrapMode:Text.WordWrap;font.pixelSize:Theme.textRole("metadata");color:Theme.colors.muted;
            text:calendar.error || calendar.syncError || calendar.backgroundError;textFormat:Text.PlainText}
    }
}
}
