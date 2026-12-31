import QtQuick
import QtQuick.Controls

import "CalendarLogic.js" as CalendarLogic

Column {
    id: monthView
    required property var controller
    readonly property var calendar: controller.calendarState
    readonly property alias dayCells: monthDays
    visible:controller.view==="Month";y:controller.viewStart;width:parent.width;height:parent.height-y;spacing:0
    Row {width:parent.width;height:25;Repeater {model:CalendarLogic.weekdayNames(Qt.locale(),Qt.locale().firstDayOfWeek,
        Locale.ShortFormat);PanelLabel {required property string modelData;width:monthView.width/7;height:25;
        text:modelData;horizontalAlignment:Text.AlignRight;rightPadding:9;font.pixelSize:Theme.textRole("metadata");
        color:Theme.colors.muted}}}
    Grid {width:parent.width;height:parent.height-25;columns:7
        Repeater {id:monthDays;model:7*calendar.weekCount
            delegate:Rectangle {id:cell;required property int index;width:monthView.width/7;
                height:(parent.height)/calendar.weekCount
                readonly property date day:new Date(controller.month.getFullYear(),controller.month.getMonth(),
                    index-CalendarLogic.offset(controller.month,Qt.locale().firstDayOfWeek)+1)
                readonly property bool current:calendar.iso(day)===calendar.iso(calendar.today)
                readonly property bool inMonth:day.getMonth()===controller.month.getMonth()
                readonly property var items:inMonth?controller.events(day):[]
                activeFocusOnTab:true;Accessible.role:Accessible.Button;Accessible.name:Qt.formatDateTime(day,
                    "dddd d MMMM yyyy");Accessible.selected:calendar.iso(day)===calendar.iso(controller.selected)
                Keys.onPressed: event => monthView.moveDay(event, day)
                color:calendar.iso(day)===calendar.iso(controller.selected)?(Theme.dark?"#323235":"#f5f5f7"):(index%7>4?
                    (Theme.dark?"#242426":"#fafafa"):controller.canvasColor)
                border.width:activeFocus?2:0.5;border.color:activeFocus?Theme.colors.accent:Theme.hairline
                MouseArea {anchors.fill:parent;onClicked:controller.choose(cell.day);
                    onDoubleClicked:if(calendar.writableCalendars.length)controller.create(cell.day)}
                Rectangle {anchors.right:parent.right;anchors.rightMargin:5;y:4;width:controller.dayMarkerSize;
                    height:controller.dayMarkerSize;radius:width/2;color:cell.current?controller.red:"transparent";
                    PanelLabel {anchors.centerIn:parent;text:cell.day.getDate();font.pixelSize:Theme.textRole("body");
                    color:cell.current?Theme.calendarTodayText:cell.inMonth?Theme.colors.text:Theme.colors.muted}}
                Column {x:3;y:controller.dayMarkerSize+8;width:parent.width-6;spacing:2
                    Repeater {model:cell.items.slice(0,Math.max(0,Math.floor((cell.height-controller.dayMarkerSize-27)/(
                        controller.eventRowHeight+1))))
                        delegate:AbstractButton {id:eventButton;required property var modelData;width:parent.width;
                            height:controller.eventRowHeight;Accessible.name:modelData.title
                            background:Rectangle {radius:3;color:eventButton.modelData.allDay?Qt.alpha(controller.tint(
                                eventButton.modelData),Theme.dark?.35:.18):"transparent"}
                            contentItem:PanelLabel {text:(eventButton.modelData.allDay?"":calendar.timeLabel(
                                eventButton.modelData)+" ")+eventButton.modelData.title;textFormat:Text.PlainText;
                                elide:Text.ElideRight;verticalAlignment:Text.AlignVCenter;
                                font.pixelSize:Theme.textRole("metadata");
                                color:eventButton.modelData.allDay?Theme.colors.text:controller.tint(
                                eventButton.modelData);leftPadding:5;rightPadding:5}
                            onClicked:controller.eventDetails(modelData,cell.day)
                        }
                    }
                    PanelLabel {visible:cell.items.length>Math.max(0,Math.floor((cell.height-controller.dayMarkerSize-
                        27)/(controller.eventRowHeight+1)));text:"+"+(cell.items.length-Math.max(0,
                        Math.floor((cell.height-controller.dayMarkerSize-27)/(controller.eventRowHeight+1))))+" more";
                        font.pixelSize:Theme.textRole("caption");color:Theme.colors.muted}
                }
            }
        }
    }
    function moveDay(event, day) {
        let offset = 0;
        switch (event.key) {
        case Qt.Key_Left: offset = -1; break;
        case Qt.Key_Right: offset = 1; break;
        case Qt.Key_Up: offset = -7; break;
        case Qt.Key_Down: offset = 7; break;
        case Qt.Key_Return:
        case Qt.Key_Space:
            controller.chooseAndFocusDay(day);
            event.accepted = true;
            return;
        default: event.accepted = false; return;
        }
        const next = new Date(day);
        next.setDate(next.getDate() + offset);
        controller.chooseAndFocusDay(next);
        event.accepted = true;
    }
}
