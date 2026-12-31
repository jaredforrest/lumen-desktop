import QtQuick
import QtQuick.Controls

Column {
    id: timeView
    required property var controller
    readonly property var calendar: controller.calendarState
    required property real metricHeight
    visible:controller.view==="Day" || controller.view==="Week";y:controller.viewStart;width:parent.width;
    height:parent.height-y;spacing:0
    readonly property int count:controller.view==="Week"?7:1
    Row {x:controller.timeGutterWidth;height:36;Repeater {model:timeView.count;
        CalendarTool {required property int index;width:(timeView.width-controller.timeGutterWidth)/timeView.count
        readonly property date day:controller.view==="Week"?new Date(controller.weekStart.getFullYear(),
            controller.weekStart.getMonth(),controller.weekStart.getDate()+index):controller.selected
        label:Qt.formatDateTime(day,"ddd d");onClicked:controller.choose(day)
    }}}
    Row {id:allDayBand;objectName:"calendar-all-day-band";x:controller.timeGutterWidth;height:Math.max(64,
        ...Array.from(children).map(item=>Number(item.implicitHeight) || 0))
        Repeater {model:timeView.count
            Column {id:allDays;required property int index;
                width:(timeView.width-controller.timeGutterWidth)/timeView.count;spacing:2
                readonly property date day:controller.view==="Week"?new Date(controller.weekStart.getFullYear(),
                    controller.weekStart.getMonth(),controller.weekStart.getDate()+index):controller.selected
                Repeater {model:controller.events(allDays.day).filter(e=>e.allDay).slice(0,3)
                    CalendarTool {required property var modelData;width:allDays.width-3;height:Math.max(19,
                        implicitHeight);label:modelData.title;background:Rectangle {radius:3;
                        color:Qt.alpha(controller.tint(parent.modelData),.22)}onClicked:controller.eventDetails(
                        modelData,allDays.day)}
                }
            }
        }
    }
    ScrollView {id:timeScroll;objectName:"calendar-time-scroll";width:parent.width;height:Math.max(0,
        parent.height-36-allDayBand.height);clip:true
        Flickable {id:timeline;contentWidth:timeView.width;contentHeight:24*controller.timeHourHeight;
            contentY:7*controller.timeHourHeight;boundsBehavior:Flickable.StopAtBounds
            Repeater {model:24
                Item {required property int index;y:index*controller.timeHourHeight;width:timeline.width;
                    height:controller.timeHourHeight
                    PanelLabel {objectName:"calendar-hour-label";width:controller.timeGutterWidth-7;
                        text:controller.hourLabels[index];font.pixelSize:Theme.textRole("caption");
                        color:Theme.colors.muted;horizontalAlignment:Text.AlignRight}
                    Rectangle {x:controller.timeGutterWidth;width:parent.width-controller.timeGutterWidth;height:1;
                        color:Theme.hairline}
                }
            }
            Row {x:controller.timeGutterWidth;width:timeline.width-controller.timeGutterWidth;
                height:timeline.contentHeight
                Repeater {model:timeView.count
                    Item {id:dayColumn;required property int index;
                        width:(timeline.width-controller.timeGutterWidth)/timeView.count;height:timeline.contentHeight
                        readonly property date day:controller.view==="Week"?new Date(controller.weekStart.getFullYear(),
                            controller.weekStart.getMonth(),controller.weekStart.getDate()+index):controller.selected
                        readonly property var appointments:controller.layout(controller.events(day).filter(e=>
                            !e.allDay),day)
                        Rectangle {width:.5;height:parent.height;color:Theme.hairline}
                        MouseArea {anchors.fill:parent;
                            onDoubleClicked:mouse=>{if(calendar.writableCalendars.length)controller.create(
                            dayColumn.day,Math.min(23,Math.floor(mouse.y/controller.timeHourHeight)));}}
                        Repeater {model:dayColumn.appointments
                            AbstractButton {id:appointment;required property var modelData
                                x:modelData.column*dayColumn.width/modelData.columns+2;
                                y:modelData.lo/60*controller.timeHourHeight
                                width:dayColumn.width/modelData.columns-4;height:Math.max(Math.ceil(metricHeight)+2,
                                    (modelData.hi-modelData.lo)/60*controller.timeHourHeight-1)
                                Accessible.name:modelData.event.title;Accessible.description:modelData.event.startTime+
                                    "–"+modelData.event.endTime
                                background:Rectangle {radius:4;
                                    color:Qt.alpha(controller.tint(appointment.modelData.event),Theme.dark?.3:.16);
                                    Rectangle {width:3;height:parent.height;radius:2;
                                    color:controller.tint(appointment.modelData.event)}}
                                contentItem:PanelLabel {padding:Math.max(1,Math.min(5,(appointment.height-
                                    metricHeight)/2));maximumLineCount:Math.max(1,Math.floor((appointment.height-
                                    2*padding)/metricHeight));elide:Text.ElideRight;
                                    text:appointment.modelData.event.title+"\n"+calendar.timeLabel(
                                    appointment.modelData.event);textFormat:Text.PlainText;wrapMode:Text.WordWrap;
                                    clip:true;font.pixelSize:Theme.textRole("metadata");color:Theme.colors.text}
                                onClicked:controller.eventDetails(modelData.event,dayColumn.day)
                            }
                        }
                        Rectangle {visible:calendar.iso(dayColumn.day)===calendar.iso(calendar.today);
                            y:(calendar.today.getHours()+calendar.today.getMinutes()/60)*controller.timeHourHeight;
                            width:parent.width;height:1;color:controller.red}
                    }
                }
            }
        }
    }
}
