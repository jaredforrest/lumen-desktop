import QtQuick
import QtQuick.Controls
import "CalendarLogic.js" as CalendarLogic

Column {
    required property var card
    id:content;visible:!card.editing;x:18;y:18;width:parent.width-36;spacing:10
    Row {
        visible:!card.detailsOnly && !card.agendaOnly
        width:parent.width
        PanelLabel {text:Qt.formatDateTime(card.month,"MMMM yyyy");font.weight:Font.DemiBold;
            width:parent.width-2*Math.max(29,card.textSize(20)+8);height:Math.max(26,card.textSize(20)+6);
            verticalAlignment:Text.AlignVCenter}
        Repeater {
            model:[-1,1]
            delegate:AbstractButton {
                required property int modelData
                width:Math.max(29,card.textSize(20)+8);height:Math.max(26,card.textSize(20)+6);enabled:!card.busy
                Accessible.name:modelData<0?"Previous month":"Next month"
                contentItem:PanelLabel {text:parent.modelData<0?"‹":"›";font.pixelSize:card.textSize(20);
                    horizontalAlignment:Text.AlignHCenter;verticalAlignment:Text.AlignVCenter}
                background:Rectangle {radius:5;
                    color:parent.hovered || parent.activeFocus?Theme.colors.hover:"transparent"}
                onClicked:card.changeMonth(modelData)
            }
        }
    }
    Grid {
        visible:!card.detailsOnly && !card.agendaOnly
        id:dateGrid;objectName:"calendar-grid"
        width:parent.width;columns:7;rowSpacing:5;focus:card.compact
        activeFocusOnTab:true
        Accessible.role:Accessible.Pane
        Accessible.name:"Calendar, "+Qt.formatDateTime(card.selected,"dddd d MMMM yyyy")
        Keys.onPressed:event=>{if(card.moveDate(event.key))event.accepted=true;}
        Repeater {model:CalendarLogic.weekdayNames(Qt.locale(),card.firstDayOfWeek,Locale.ShortFormat);
            PanelLabel {required property string modelData;width:parent.width/7;height:Math.max(18,implicitHeight);
                text:modelData;horizontalAlignment:Text.AlignHCenter;color:Theme.colors.muted;
                font.pixelSize:card.textSize(11)}}
        Repeater {
            model:7*card.weekCount
            delegate:AbstractButton {
                id:cell
                objectName:valid?"calendar-day-"+card.iso(dateValue):""
                required property int index
                width:parent.width/7;height:card.dayDiameter+4
                readonly property int day:index-CalendarLogic.offset(card.month,card.firstDayOfWeek)+1
                readonly property bool valid:day>0 && day<=new Date(card.month.getFullYear(),card.month.getMonth()+1,
                    0).getDate()
                readonly property date dateValue:new Date(card.month.getFullYear(),card.month.getMonth(),day)
                readonly property bool current:valid && card.iso(dateValue)===card.iso(card.today)
                readonly property bool selected:valid && card.iso(dateValue)===card.iso(card.selected)
                readonly property color dayFill:current?(card.monochrome?Theme.colors.muted:Theme.calendarTodayFill):
                    selected?(card.monochrome?Theme.colors.muted:Theme.colors.accent):hovered?Theme.colors.hover:
                    "transparent"
                enabled:valid && !card.busy
                activeFocusOnTab:false
                Accessible.role:Accessible.Button
                Accessible.checkable:true
                Accessible.checked:selected
                Accessible.name:valid?Qt.formatDateTime(dateValue,"dddd d MMMM yyyy")+(current?", today":"")+
                    (selected?", selected":"")+(card.dayEvents(dateValue).length?", "+card.dayEvents(dateValue).length+
                        " events":""):""
                property var activationDate:null
                // A midnight refresh disables the delegate and cancels its press.
                onPressed:{
                    activationDate=new Date(dateValue);
                    card.dayHeld=true;
                }
                onPressedChanged:if(!pressed){
                    card.dayHeld=false;
                    Qt.callLater(card.syncToday);
                }
                onCanceled:activationDate=null
                onClicked:{const day=activationDate || new Date(dateValue);activationDate=null;card.selectDate(day);
                    dateGrid.forceActiveFocus();}
                background:Item {
                    Rectangle {anchors.horizontalCenter:parent.horizontalCenter;width:card.dayDiameter;
                        height:card.dayDiameter;radius:width/2;color:cell.dayFill;
                        border.width:cell.activeFocus || (dateGrid.activeFocus && cell.selected)?2:0;
                        border.color:Theme.colors.text}
                    Row {anchors.horizontalCenter:parent.horizontalCenter;y:card.dayDiameter+2;spacing:2;
                        visible:cell.valid;Repeater {model:cell.valid?card.dayColors(cell.dateValue):[];
                            Rectangle {required property string modelData;width:3;height:3;radius:2;
                                color:card.monochrome?Theme.colors.muted:modelData}}}
                }
                contentItem:PanelLabel {height:card.dayDiameter;text:cell.valid?cell.day:"";
                    color:cell.current && !card.monochrome?Theme.calendarTodayText:cell.current || cell.selected?
                        Theme.textOnOpaqueFill(cell.dayFill):Theme.colors.text;font.pixelSize:card.textSize(12);
                    horizontalAlignment:Text.AlignHCenter;verticalAlignment:Text.AlignTop;topPadding:5}
            }
        }
    }
    Row {
        width:parent.width
        PanelLabel {objectName:"calendar-selected-date";width:parent.width-58;text:Qt.formatDateTime(card.selected,Qt.locale().dateFormat(card.compact?Locale.LongFormat:Locale.ShortFormat));font.pixelSize:card.textSize(card.compact?15:13);font.weight:Font.DemiBold;wrapMode:Text.WordWrap;elide:Text.ElideNone;verticalAlignment:Text.AlignVCenter;height:Math.max(24,implicitHeight)}
        AbstractButton {width:58;height:Math.max(24,card.textSize(15)+8);enabled:!card.busy;text:"Today";
            Accessible.name:"Go to today";contentItem:PanelLabel {text:parent.text;
                color:(card.monochrome?Theme.colors.muted:Theme.colors.accent);horizontalAlignment:Text.AlignRight;
                verticalAlignment:Text.AlignVCenter} onClicked:card.goToday()}
    }
    PanelLabel {visible:card.loaded && card.events.length===0;width:parent.width;wrapMode:Text.WordWrap;
        color:Theme.colors.muted;text:!card.configured?"Connect a calendar to see your appointments here.":
            !card.lastSuccess?"Calendars are configured, but no successful sync has completed.":"No events on this day"}
    ScrollView {
        visible:card.events.length>0;width:parent.width;
        height:card.compact?eventRows.height:Math.min(220,eventRows.height);clip:true
        ScrollBar.horizontal.policy:ScrollBar.AlwaysOff
        Column {
            id:eventRows;width:content.width;spacing:4
            Repeater {
                model:card.compact?card.events.slice(0,3):card.events
                delegate:AbstractButton {
                    id:eventButton
                    objectName:"calendar-event-"+modelData.id
                    property var activationEvent:null
                    property var activationDay:null
                    required property var modelData
                    width:eventRows.width;height:eventText.implicitHeight+14;leftPadding:10;rightPadding:8;topPadding:5;
                    bottomPadding:5;enabled:!card.busy
                    Accessible.name:modelData.title+", "+(modelData.allDay?"All day":modelData.startTime+" to "+
                            modelData.endTime)+", "+modelData.provider+", "+modelData.calendar+", "+
                        card.calendarTimeZone
                    background:Rectangle {radius:6;
                        color:parent.hovered || parent.activeFocus?Theme.colors.hover:Theme.colors.surface;
                        Rectangle {width:3;anchors.top:parent.top;anchors.bottom:parent.bottom;anchors.margins:5;
                            radius:2;color:card.tint(eventButton.modelData)}}
                    contentItem:Column {id:eventText;spacing:2
                        PanelLabel {width:eventButton.width-24;text:eventButton.modelData.title;
                            textFormat:Text.PlainText;wrapMode:Text.WordWrap;maximumLineCount:2;elide:Text.ElideRight;
                            font.weight:Font.Medium}
                        PanelLabel {width:eventButton.width-24;font.pixelSize:card.textSize(11);color:Theme.colors.muted;text:card.timeLabel(eventButton.modelData)+" · "+eventButton.modelData.provider+" · "+eventButton.modelData.calendar;textFormat:Text.PlainText;elide:Text.ElideRight}
                    }
                    onPressed:{activationEvent=Object.assign({},modelData);activationDay=new Date(card.selected);}
                    onCanceled:{activationEvent=null;activationDay=null;}
                    onClicked:{const event=activationEvent || Object.assign({},modelData);const day=activationDay || new Date(card.selected);activationEvent=null;activationDay=null;if(card.compact){card.eventRequested(event,day);return;}card.deletePending=false;card.detail=card.detail && card.detail.id===event.id?null:event;}
                }
            }
        }
    }
    PanelLabel {visible:!card.compact && card.total>card.events.length;width:parent.width;wrapMode:Text.WordWrap;
        color:Theme.colors.muted;font.pixelSize:card.textSize(11);text:"Showing the first 100 events of "+card.total}
    Column {
        visible:!!card.detail;width:parent.width;spacing:4
        PanelLabel {width:parent.width;wrapMode:Text.WordWrap;text:card.detail?card.detail.title:"";
            textFormat:Text.PlainText;font.weight:Font.DemiBold}
        PanelLabel {width:parent.width;wrapMode:Text.WordWrap;text:card.detail?card.detail.provider+" · "+card.detail.calendar+(card.detail.location?" · "+card.detail.location:""):"";textFormat:Text.PlainText;color:Theme.colors.muted;font.pixelSize:card.textSize(11)}
        ScrollView {visible:!!card.detail && !!card.detail.notes;width:parent.width;
            height:Math.min(90,noteText.implicitHeight);clip:true;ScrollBar.horizontal.policy:ScrollBar.AlwaysOff
            PanelLabel {id:noteText;width:content.width;wrapMode:Text.WordWrap;text:card.detail?card.detail.notes:"";
                textFormat:Text.PlainText;font.pixelSize:card.textSize(12)}
        }
    }
    Row {
        visible:!!card.detail && card.detail.provider==="Google";width:parent.width;spacing:8
        DialogButton {width:(parent.width-8)/2;text:card.detail && card.detail.recurring?"Edit Occurrence…":"Edit…";
            enabled:!card.busy && !!card.detail && card.detail.editable;onClicked:card.startEdit(card.detail)}
        DialogButton {width:(parent.width-8)/2;text:card.deletePending?"Confirm Delete":"Delete…";enabled:!card.busy && !!card.detail && card.detail.editable;onClicked:{if(!card.deletePending){card.deletePending=true;return;}card.send({action:"delete",accountGeneration:card.detail.accountGeneration,calendarId:card.detail.calendarId,eventId:card.detail.eventId,recurrenceId:card.detail.recurrenceId,etag:card.detail.etag,confirmDelete:true});}}
    }
    PanelLabel {visible:!!card.detail && card.detail.provider==="Google" && (!card.detail.editable || card.deletePending || card.detail.recurring);width:parent.width;wrapMode:Text.WordWrap;color:Theme.colors.muted;font.pixelSize:card.textSize(11);text:card.deletePending?"Delete only this selected event/occurrence from Google?":card.detail && !card.detail.editable?"Some event details require Google Calendar; use Open Google below.":"Changes apply only to this occurrence."}
    DialogButton {visible:!card.compact && card.writableCalendars.length>0;width:parent.width;text:"New Event…";
        enabled:!card.busy;onClicked:card.startEdit(null)}
    PanelLabel {visible:!!card.mutationWarning;width:parent.width;wrapMode:Text.WordWrap;text:card.mutationWarning;
        color:Theme.colors.muted;font.pixelSize:card.textSize(11)}
    DialogButton {visible:!card.compact && card.optionsOpen && card.configured;width:parent.width;
        text:card.busy && card.request.action==="sync"?"Refreshing calendars…":"Refresh Calendars";enabled:!card.busy;
        onClicked:card.send({action:"sync"})}
    Row {visible:!card.compact && card.optionsOpen;width:parent.width;spacing:8
        DialogButton {width:(parent.width-8)/2;text:"iCloud Accounts…";enabled:!card.busy;
            onClicked:card.accountsRequested()}
        DialogButton {width:(parent.width-8)/2;text:"Google Accounts…";enabled:!card.busy;
            onClicked:card.accountsRequested()}
    }
    Repeater {
        model:!card.compact && card.optionsOpen?card.providers.filter(provider=>provider.configured):[]
        delegate:Column {
            required property var modelData
            width:content.width;spacing:3
            PanelLabel {width:parent.width;wrapMode:Text.WordWrap;text:modelData.name+(modelData.lastSuccess?(modelData.id==="google"?" · Updated ":" · Synced ")+Qt.formatDateTime(new Date(modelData.lastSuccess),"MMM d, h:mm AP"):" · Waiting for first sync");color:Theme.colors.muted;font.pixelSize:card.textSize(10)}
            DialogButton {width:parent.width;text:"Open "+modelData.name;
                onClicked:AppLaunch.run(["xdg-open",modelData.id==="icloud"?"https://www.icloud.com/calendar/":
                        "https://calendar.google.com/"])}
        }
    }
    PanelLabel {visible:!!card.syncError || !!card.warning || !!card.backgroundError;width:parent.width;
        wrapMode:Text.WordWrap;text:card.syncError || card.warning || card.backgroundError;textFormat:Text.PlainText;
        color:Theme.colors.muted;font.pixelSize:card.textSize(11)}
    PanelLabel {visible:!!card.error;width:parent.width;wrapMode:Text.WordWrap;text:card.error;
        textFormat:Text.PlainText;color:Theme.colors.muted;font.pixelSize:card.textSize(12)}
    DialogButton {visible:!card.compact && !!card.error;width:parent.width;text:"Retry";enabled:!card.busy;
        onClicked:card.refresh()}
    Row {visible:!card.compact;width:parent.width;spacing:8
        DialogButton {width:32;text:"…";Accessible.name:"Calendar accounts and refresh";
            onClicked:card.optionsOpen=!card.optionsOpen}
    }
    PanelLabel {visible:!card.compact && card.optionsOpen;width:parent.width;
        text:"Google syncs in the background · iCloud read-only · "+card.calendarTimeZone;color:Theme.colors.muted;
        font.pixelSize:card.textSize(10);wrapMode:Text.WordWrap}
}
