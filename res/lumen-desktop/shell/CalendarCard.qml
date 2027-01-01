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
        return Qt.formatTime(d,ClockFormat.timePattern(Qt.locale(),Object.assign({},Theme.menuBarPreferences,{
                showSeconds:false})));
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
        return google && google.calendars?google.calendars.filter(
            calendar=>calendar.accessRole==="owner" || calendar.accessRole==="writer"):[];
    }
    function startEdit(event) {
        editEvent=event;editGeneration=(event?event.accountGeneration:(providers.find(provider=>
                provider.id==="google") || {}).generation) || "";deletePending=false;error="";mutationWarning="";
        operationId=Array.from({length:32},()=>Math.floor(Math.random()*16).toString(16)).join("");
        editor.editTitleField.text=event?event.title:"";
        editor.editLocationField.text=event?event.location:"";editor.editNotesField.text=event?event.notes:"";
        editor.allDayField.checked=event?event.allDay:false;
        editor.editStartField.text=event?event.editStart:iso(selected)+"T09:00";
        editor.editEndField.text=event?event.editEnd:iso(selected)+"T10:00";
        editor.calendarChoiceField.currentIndex=event?Math.max(0,
            writableCalendars.findIndex(calendar=>calendar.id===event.calendarId)):0;
        editing=true;Qt.callLater(()=>editor.editTitleField.forceActiveFocus());
    }
    function setStartHour(hour){editor.editStartField.text=iso(selected)+"T"+String(hour).padStart(2,"0")+":00";
        editor.editEndField.text=iso(selected)+"T"+String(Math.min(23,hour+1)).padStart(2,"0")+":00";}
    function saveEvent() {
        const calendar=writableCalendars[editor.calendarChoiceField.currentIndex];
        if(!calendar){error="Choose a writable Google calendar.";return;}
        send({action:editEvent?"update":"create",calendarId:editEvent?editEvent.calendarId:calendar.id,
              accountGeneration:editGeneration,eventId:editEvent?editEvent.eventId:"",recurrenceId:
                  editEvent?editEvent.recurrenceId:"",etag:editEvent?editEvent.etag:"",operationId:operationId,
              fields:{title:editor.editTitleField.text,location:editor.editLocationField.text,
                  notes:editor.editNotesField.text,allDay:editor.allDayField.checked,
                  start:editor.editStartField.text,end:editor.editEndField.text}});
    }
    property string lastSuccess:""
    property string syncError:""
    property string warning:""
    property var request:({})
    property bool refreshPending:false
    property int mutationEpoch:0
    readonly property bool busy:worker.running
    readonly property int weekCount: Math.ceil((CalendarLogic.offset(month,
            firstDayOfWeek)+new Date(month.getFullYear(),month.getMonth()+1,0).getDate())/7)
    color:compact && Theme.compositorEffects && !root.opaqueMaterial?Qt.alpha(Theme.colors.background,
        .91):Theme.colors.background;radius:22
    implicitHeight:(editing?editor.height:content.height)+36+(compact?relatedLink.height+4:0)
    function iso(d) {return d.getFullYear()+"-"+String(d.getMonth()+1).padStart(2,
            "0")+"-"+String(d.getDate()).padStart(2,"0");}
    function send(data) {
        if(worker.running){if(data.action==="list")refreshPending=true;return;}
        if(["create","update","delete"].includes(data.action))++mutationEpoch;
        request=Object.assign({selectedDate:iso(selected),month:iso(month)},data);
        error="";worker.running=true;
    }
    function refresh() {send({action:"list"});}
    function refreshBackground() {if(!background.running && !busy && !editing){background.epoch=mutationEpoch;
            background.requestMonth=iso(month);background.requestDate=iso(selected);background.running=true;}}
    function dayEvents(d) {const key=iso(d);return monthEvents.filter(e=>e.date<=key && e.endDate>=key);}
    function updateSelection() {events=dayEvents(selected).slice(0,100);total=dayEvents(selected).length;}
    function apply(data) {
        monthEvents=data.monthEvents || data.events || [];events=data.events || [];
        markedDays=data.days || [];total=data.total || 0;
        if(detail)detail=monthEvents.find(e=>e.id===detail.id) || null;
        CalendarHealth.report(data.syncError || "");
        loaded=true;configured=data.configured;providers=data.providers || [];
        calendarTimeZone=data.timezone || calendarTimeZone;lastSuccess=data.lastSuccess || "";
        syncError=data.syncError || "";warning=data.warning || "";
    }
    function clearMonth(){monthEvents=[];events=[];markedDays=[];total=0;loaded=false;}
    function selectDate(d) {followingToday=iso(d)===iso(today);
        const changed=month.getFullYear()!==d.getFullYear() || month.getMonth()!==d.getMonth();
        month=new Date(d.getFullYear(),d.getMonth(),1);selected=d;detail=null;
        if(changed)clearMonth();if(changed || !loaded){send({action:"list"});}else updateSelection();}
    function changeMonth(delta) {selectDate(CalendarLogic.monthShift(selected,delta));}
    onActiveChanged:if(active && !loaded && !busy)refresh()
    // Read the saved calendar at session startup, even while the panel is hidden.
    Component.onCompleted:refresh()
    CalendarCardContent {id:content;card:root}
    // Compact content stays read-only; navigation hands off to the Calendar app.
    ControlRow {id:relatedLink;objectName:"calendar-open-related";visible:root.compact;
        width:parent.width-36;x:18;y:content.y+content.height+4;property var activationDate:null;
        text:root.events.length>3?"Show all "+root.total+" events in Calendar":"Open Calendar";
        onPressed:activationDate=new Date(root.selected);onCanceled:activationDate=null;
        onClicked:{const day=activationDate || new Date(root.selected);activationDate=null;
            root.openCalendar(day);}}
    CalendarEventEditor {id:editor; card:root}
    CalendarRequest {id:worker; card:root; command:["lumen-calendar"]}
    CalendarBackgroundLoad {id:background; card:root; command:["lumen-calendar"]}
    Timer {interval:60000;repeat:true;running:!root.editing;onTriggered:root.refresh()}
}
