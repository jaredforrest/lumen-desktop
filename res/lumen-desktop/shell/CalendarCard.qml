import QtQuick
import QtQuick.Controls
import Quickshell
import Quickshell.Io
import "CalendarLogic.js" as CalendarLogic
import "ClockFormat.js" as ClockFormat
PanelSurface {
    id: root
    required property date today
    property date month: new Date(today.getFullYear(),today.getMonth(),1)
    property date selected: new Date(today.getFullYear(),today.getMonth(),today.getDate())
    property var events:[]
    property var monthEvents:[]
    property bool detailsOnly:false
    property bool compact:false
    property bool agendaOnly:false
    property bool reduceTransparency:false
    readonly property bool opaqueMaterial:Theme.black || reduceTransparency || !!Theme.preferences.reduceTransparency ||
        Theme.increaseContrast
    property bool monochrome:false
    function textSize(base){return Theme.textSize(base);}
    readonly property int dayDiameter:Math.max(26,textSize(12)+12)
    property bool followingToday:true
    property int firstDayOfWeek:Qt.locale().firstDayOfWeek
    property string calendarTimeZone:"Europe/London"
    signal eventRequested(var event, date day)
    signal accountsRequested()
    property string observedToday:""
    property bool dayHeld:false
    onTodayChanged:syncToday()
    function syncToday(){
        if(dayHeld)return;
        const key=iso(today);if(key===observedToday)return;observedToday=key;
        if(followingToday){
            const changed=month.getFullYear()!==today.getFullYear() || month.getMonth()!==today.getMonth();
            selected=new Date(today.getFullYear(),today.getMonth(),today.getDate());
            month=new Date(today.getFullYear(),today.getMonth(),1);detail=null;
            if(changed)clearMonth();else updateSelection();
            refresh();
        }
    }
    function goToday(){selectDate(new Date(today));}
    function moveDate(key) {
        let d = new Date(selected);
        switch (key) {
        case Qt.Key_Left: d.setDate(d.getDate() - 1); break;
        case Qt.Key_Right: d.setDate(d.getDate() + 1); break;
        case Qt.Key_Up: d.setDate(d.getDate() - 7); break;
        case Qt.Key_Down: d.setDate(d.getDate() + 7); break;
        case Qt.Key_PageUp: d = CalendarLogic.monthShift(d, -1); break;
        case Qt.Key_PageDown: d = CalendarLogic.monthShift(d, 1); break;
        case Qt.Key_Home: goToday(); return true;
        default: return false;
        }
        selectDate(d);
        return true;
    }
    function dayColors(day){return Array.from(new Set(dayEvents(day).map(event=>tint(event)))).slice(0,3);}
    function tint(event){return monochrome?Theme.colors.muted:CalendarLogic.tint(event,Theme.dark);}
    function timeLabel(event){
        if(event.allDay)return "All day";
        const parts=/^(\d{2}):(\d{2})$/.exec(event.startTime || "");
        if(!parts || Number(parts[1])>23 || Number(parts[2])>59)return event.startTime;
        // Provider values are calendar-zone wall times, not host-zone instants.
        // A neutral date avoids normalising an event through a host DST gap.
        const d=new Date(2000,0,15,Number(parts[1]),Number(parts[2]));
        return Qt.formatTime(d,ClockFormat.timePattern(Qt.locale(),Object.assign({},Theme.menuBarPreferences,{showSeconds:false})));
    }
    property bool optionsOpen:false
    property bool active:visible
    signal openCalendar(date day)
    readonly property bool refreshing:background.running
    property string backgroundError:""
    property var markedDays:[]
    property int total:0
    property string error:""
    property bool loaded:false
    property var detail:null
    property bool configured:false
    property var providers:[]
    property bool editing:false
    property var editEvent:null
    property bool deletePending:false
    property string operationId:""
    property string editGeneration:""
    property string mutationWarning:""
    readonly property var writableCalendars: {
        const google=providers.find(provider=>provider.id==="google");
        return google && google.calendars?google.calendars.filter(calendar=>calendar.accessRole==="owner" || calendar.accessRole==="writer"):[];
    }
    function startEdit(event) {
        editEvent=event;editGeneration=(event?event.accountGeneration:(providers.find(provider=>provider.id==="google") || {}).generation) || "";deletePending=false;error="";mutationWarning="";
        operationId=Array.from({length:32},()=>Math.floor(Math.random()*16).toString(16)).join("");
        editTitle.text=event?event.title:"";editLocation.text=event?event.location:"";editNotes.text=event?event.notes:"";
        allDay.checked=event?event.allDay:false;
        editStart.text=event?event.editStart:iso(selected)+"T09:00";
        editEnd.text=event?event.editEnd:iso(selected)+"T10:00";
        calendarChoice.currentIndex=event?Math.max(0,writableCalendars.findIndex(calendar=>calendar.id===event.calendarId)):0;
        editing=true;Qt.callLater(()=>editTitle.forceActiveFocus());
    }
    function setStartHour(hour){editStart.text=iso(selected)+"T"+String(hour).padStart(2,"0")+":00";editEnd.text=iso(selected)+"T"+String(Math.min(23,hour+1)).padStart(2,"0")+":00";}
    function saveEvent() {
        const calendar=writableCalendars[calendarChoice.currentIndex];
        if(!calendar){error="Choose a writable Google calendar.";return;}
        send({action:editEvent?"update":"create",calendarId:editEvent?editEvent.calendarId:calendar.id,
              accountGeneration:editGeneration,eventId:editEvent?editEvent.eventId:"",recurrenceId:editEvent?editEvent.recurrenceId:"",etag:editEvent?editEvent.etag:"",operationId:operationId,
              fields:{title:editTitle.text,location:editLocation.text,notes:editNotes.text,allDay:allDay.checked,start:editStart.text,end:editEnd.text}});
    }
    property string lastSuccess:""
    property string syncError:""
    property string warning:""
    property var request:({})
    property bool refreshPending:false
    property int mutationEpoch:0
    readonly property bool busy:worker.running
    readonly property int weekCount: Math.ceil((CalendarLogic.offset(month,firstDayOfWeek)+new Date(month.getFullYear(),month.getMonth()+1,0).getDate())/7)
    color:compact && Theme.compositorEffects && !root.opaqueMaterial?Qt.alpha(Theme.colors.background,.91):Theme.colors.background;radius:22
    implicitHeight:(editing?editor.height:content.height)+36+(compact?relatedLink.height+4:0)
    function iso(d) {return d.getFullYear()+"-"+String(d.getMonth()+1).padStart(2,"0")+"-"+String(d.getDate()).padStart(2,"0");}
    function send(data) {
        if(worker.running){if(data.action==="list")refreshPending=true;return;}
        if(["create","update","delete"].includes(data.action))++mutationEpoch;
        request=Object.assign({selectedDate:iso(selected),month:iso(month)},data);
        error="";worker.running=true;
    }
    function refresh() {send({action:"list"});}
    function refreshBackground() {if(!background.running && !busy && !editing){background.epoch=mutationEpoch;background.requestMonth=iso(month);background.requestDate=iso(selected);background.running=true;}}
    function dayEvents(d) {const key=iso(d);return monthEvents.filter(e=>e.date<=key && e.endDate>=key);}
    function updateSelection() {events=dayEvents(selected).slice(0,100);total=dayEvents(selected).length;}
    function apply(data) {
        monthEvents=data.monthEvents || data.events || [];events=data.events || [];markedDays=data.days || [];total=data.total || 0;
        if(detail)detail=monthEvents.find(e=>e.id===detail.id) || null;
        CalendarHealth.report(data.syncError || "");
        loaded=true;configured=data.configured;providers=data.providers || [];calendarTimeZone=data.timezone || calendarTimeZone;lastSuccess=data.lastSuccess || "";syncError=data.syncError || "";warning=data.warning || "";
    }
    function clearMonth(){monthEvents=[];events=[];markedDays=[];total=0;loaded=false;}
    function selectDate(d) {followingToday=iso(d)===iso(today);const changed=month.getFullYear()!==d.getFullYear() || month.getMonth()!==d.getMonth();month=new Date(d.getFullYear(),d.getMonth(),1);selected=d;detail=null;if(changed)clearMonth();if(changed || !loaded){send({action:"list"});}else updateSelection();}
    function changeMonth(delta) {selectDate(CalendarLogic.monthShift(selected,delta));}
    onActiveChanged:if(active && !loaded && !busy)refresh()
    // Read the saved calendar at session startup, even while the panel is hidden.
    Component.onCompleted:refresh()
    CalendarCardContent {id:content;card:root}
    // Compact content stays read-only; navigation hands off to the Calendar app.
    ControlRow {id:relatedLink;objectName:"calendar-open-related";visible:root.compact;width:parent.width-36;x:18;y:content.y+content.height+4;property var activationDate:null;text:root.events.length>3?"Show all "+root.total+" events in Calendar":"Open Calendar";onPressed:activationDate=new Date(root.selected);onCanceled:activationDate=null;onClicked:{const day=activationDate || new Date(root.selected);activationDate=null;root.openCalendar(day);}}
    component CalendarField: DesktopTextField {
        height:Math.max(30,root.textSize(12)+16);font.family:Theme.font;font.pixelSize:root.textSize(12);color:Theme.colors.text;placeholderTextColor:Theme.colors.muted
        selectionColor:(root.monochrome?Theme.colors.muted:Theme.colors.accent);selectedTextColor:Theme.colors.selectedText
        background:Rectangle {radius:6;color:Theme.colors.field;border.color:parent.activeFocus?(root.monochrome?Theme.colors.muted:Theme.colors.accent):Theme.hairline}
    }
    Column {
        id:editor;visible:root.editing;x:18;y:18;width:parent.width-36;spacing:8
        PanelLabel {text:root.editEvent?(root.editEvent.recurring?"Edit this occurrence":"Edit event"):"New event";font.weight:Font.DemiBold}
        PanelLabel {text:"Calendar";color:Theme.colors.muted;font.pixelSize:root.textSize(11)}
        DesktopComboBox {id:calendarChoice;width:parent.width;model:root.writableCalendars;textRole:"name";enabled:!root.busy && !root.editEvent;Accessible.name:"Event calendar"}
        CalendarField {id:editTitle;width:parent.width;placeholderText:"Event title";enabled:!root.busy;Accessible.name:"Event title";selectByMouse:true}
        CalendarField {id:editLocation;width:parent.width;placeholderText:"Location";enabled:!root.busy;Accessible.name:"Event location";selectByMouse:true}
        SettingsToggle {id:allDay;width:parent.width;height:36;text:"All day";enabled:!root.busy;onClicked:{if(checked){editStart.text=editStart.text.slice(0,10);editEnd.text=editEnd.text.slice(0,10);}else{editStart.text=editStart.text.slice(0,10)+"T09:00";editEnd.text=editEnd.text.slice(0,10)+"T10:00";}}}
        PanelLabel {width:parent.width;wrapMode:Text.WordWrap;text:allDay.checked?"All-day dates include the final day.":"Times in "+root.calendarTimeZone;color:Theme.colors.muted;font.pixelSize:root.textSize(11)}
        DateTimeField {id:editStart;width:parent.width;label:"Starts";allDay:allDay.checked;enabled:!root.busy}
        DateTimeField {id:editEnd;width:parent.width;label:"Ends";allDay:allDay.checked;enabled:!root.busy}
        ScrollView {width:parent.width;height:90;clip:true;TextArea {id:editNotes;font.family:Theme.font;font.pixelSize:root.textSize(12);color:Theme.colors.text;placeholderTextColor:Theme.colors.muted;selectionColor:(root.monochrome?Theme.colors.muted:Theme.colors.accent);selectedTextColor:Theme.colors.selectedText;background:Rectangle {radius:6;color:Theme.colors.field;border.color:parent.activeFocus?(root.monochrome?Theme.colors.muted:Theme.colors.accent):Theme.hairline} placeholderText:"Notes";enabled:!root.busy;wrapMode:TextEdit.Wrap;Accessible.name:"Event notes";selectByMouse:true}}
        PanelLabel {visible:!!root.error;width:parent.width;wrapMode:Text.WordWrap;text:root.error;textFormat:Text.PlainText;color:Theme.colors.muted;font.pixelSize:root.textSize(11)}
        Row {width:parent.width;spacing:8
            DialogButton {width:(parent.width-8)/2;text:"Cancel";enabled:!root.busy;onClicked:{root.editing=false;root.error="";}}
            DialogButton {width:(parent.width-8)/2;text:root.busy?"Saving…":"Save";primary:true;enabled:!root.busy;onClicked:root.saveEvent()}
        }
    }
    Process {
        id:worker;stdinEnabled:true
        property bool received:false
        property bool success:false
        command:["lumen-calendar"]
        onStarted:{received=false;success=false;write(JSON.stringify(root.request)+"\n");}
        stdout:StdioCollector {onStreamFinished:{
            try {
                const data=JSON.parse(text);worker.received=true;
                if(data.error){root.error=data.error;return;}
                if(data.mutationSuccess){root.editing=false;root.deletePending=false;root.mutationWarning=data.mutationWarning || "";}if(data.month===undefined || data.month===root.iso(root.month)){root.apply(data);root.updateSelection();}worker.success=true;
            }catch(e){root.error="Unable to read the calendar";}
        }}
        onExited:(code,status)=>{
            if(!received || code!==0){if(!root.error)root.error="Calendar did not respond";}
            if(root.error)CalendarHealth.report(root.error);
            if(root.refreshPending){root.refreshPending=false;Qt.callLater(root.refresh);}else if(success && root.request.action==="list" && root.active)Qt.callLater(root.refreshBackground);
        }
    }
    Process {
        id:background;stdinEnabled:true;command:["lumen-calendar"]
        property int epoch
        property string requestMonth;property string requestDate
        onStarted:write(JSON.stringify({action:"load",selectedDate:requestDate,month:requestMonth})+"\n")
        stdout:StdioCollector {onStreamFinished:{
            try {const data=JSON.parse(text);if(data.error){root.backgroundError=data.error;CalendarHealth.report(data.error);return;}
                if(background.epoch===root.mutationEpoch && background.requestMonth===root.iso(root.month) && !root.editing && !root.busy){root.apply(data);root.updateSelection();root.backgroundError="";}
            }catch(e){root.backgroundError="Calendar refresh is unavailable. Saved events are still displayed.";CalendarHealth.report(root.backgroundError);}
        }}
        onExited:(code,status)=>{if(code!==0){root.backgroundError="Calendar refresh failed. Saved events are still displayed.";CalendarHealth.report(root.backgroundError);}if(requestMonth!==root.iso(root.month) && root.active)Qt.callLater(root.refreshBackground)}
    }
    Timer {interval:60000;repeat:true;running:!root.editing;onTriggered:root.refresh()}
}
