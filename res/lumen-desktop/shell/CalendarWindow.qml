import QtQuick
import QtQuick.Controls
import QtQuick.Window
import QtQuick.Effects
import Quickshell
import "CalendarLogic.js" as CalendarLogic
import "ClockFormat.js" as ClockFormat
import "ScrollGeometry.js" as ScrollGeometry

FloatingWindow {
    id: root
    required property var shell
    title:"Calendar";visible:false;implicitWidth:1060;implicitHeight:720
    minimumSize:Qt.size(480,320);color:"transparent";surfaceFormat.opaque:false
    readonly property color canvasColor:Theme.black?"#000000":Theme.dark?"#202022":"#ffffff"
    property alias calendarState:calendar
    property string view:"Month"
    property bool sidebar:true
    property bool minimized:false
    property bool inspector:false
    property var hiddenCalendars:[]
    readonly property int sidebarWidth:sidebar?Math.min(205+(Theme.textRole("label")-12)*8,Math.floor(width*.4)):0
    readonly property bool compactToolbar:width<850*Theme.textScale
    readonly property int toolbarHeight:compactToolbar?92:52
    readonly property int eventRowHeight:18+(Theme.textRole("metadata")-11)
    readonly property int dayMarkerSize:25+(Theme.textRole("body")-13)
    FontMetrics {id:displayTextMetrics;font.family:Theme.font;font.pixelSize:Theme.textRole("display")}
    readonly property bool stackedNavigation:Theme.textScale>1 || main.width<420
    readonly property int navigationY:stackedNavigation?Math.max(45,Math.ceil(displayTextMetrics.height)+8):3
    readonly property int viewStart:stackedNavigation?navigationY+Math.max(28,Theme.textRole("label")+10)+15:54
    FontMetrics {id:timeTextMetrics;font.family:Theme.font;font.pixelSize:Theme.textRole("metadata")}
    readonly property int timeHourHeight:Math.max(52,Math.ceil(timeTextMetrics.height)*3+14)
    readonly property var hourLabels:Array.from({length:24},(_,hour)=>Qt.formatTime(new Date(2026,0,1,hour),
            ClockFormat.timePattern(Qt.locale(),Object.assign({},Theme.menuBarPreferences,{showSeconds:false}))))
    Item {id:hourLabelMeasures;visible:false
        Repeater {model:root.hourLabels;PanelLabel {required property string modelData;text:modelData;
                font.pixelSize:Theme.textRole("caption")}}
    }
    readonly property int timeGutterWidth:Math.max(46,
        Math.ceil(Math.max(...Array.from(hourLabelMeasures.children).map(item=>Number(item.implicitWidth)||0)))+7)
    FontMetrics {id:yearDayMetrics;font.family:Theme.font;font.pixelSize:Theme.textRole("caption")}
    FontMetrics {id:yearTitleMetrics;font.family:Theme.font;font.pixelSize:Theme.textRole("subheading")}
    readonly property int yearDayHeight:Math.ceil(yearDayMetrics.height)+4
    readonly property int yearTitleHeight:Math.ceil(yearTitleMetrics.height)+8
    readonly property color red:Theme.calendarTodayFill
    readonly property date selected:calendar.selected
    readonly property date month:calendar.month
    readonly property date weekStart:new Date(selected.getFullYear(),selected.getMonth(),
        selected.getDate()-((selected.getDay()-Qt.locale().firstDayOfWeek%7+7)%7))
    readonly property var calendars: {
        let found=[];
        for(const provider of calendar.providers)for(const item of provider.calendars || [])found.push({
                key:provider.name+" / "+item.name,name:item.name,provider:provider.name});
        for(const event of calendar.monthEvents)if(!found.some(c=>c.key===key(event)))found.push({
                key:key(event),name:event.calendar,provider:event.provider});
        return found;
    }
    function key(event){return event.provider+" / "+event.calendar;}
    function tint(event){return CalendarLogic.tint(event,Theme.dark);}

    function events(d){const source=d.getMonth()===root.month.getMonth()?calendar:d<root.month?previousMonth:nextMonth;return source.dayEvents(d).filter(e=>!hiddenCalendars.includes(key(e)) && (!search.text || (e.title+" "+e.location+" "+e.notes).toLowerCase().includes(search.text.toLowerCase())));}
    function layout(events,day) {
        const key=calendar.iso(day), minutes=t=>Number(t.slice(0,2))*60+Number(t.slice(3,5));
        let rows=events.map(e=>({event:e,lo:e.date<key?0:minutes(e.startTime),hi:e.endDate>key?1440:minutes(e.endTime),
                    column:0,columns:1}));
        rows.sort((a,b)=>a.lo-b.lo || b.hi-a.hi);
        let group=[],ends=[],end=-1;
        const finish=()=>{for(const row of group)row.columns=ends.length;group=[];ends=[];end=-1;};
        for(const row of rows){row.hi=Math.max(row.lo+15,row.hi);if(row.lo>=end)finish();let slot=ends.findIndex(v=>v<=row.lo);if(slot<0)slot=ends.length;ends[slot]=row.hi;row.column=slot;group.push(row);end=Math.max(end,row.hi);}
        finish();return rows;
    }
    property int dayFocusRequest:0
    onViewChanged:dayFocusRequest++
    onVisibleChanged:dayFocusRequest++
    function chooseAndFocusDay(value){
        const day=new Date(value),key=calendar.iso(day),owner=content.Window.window,origin=owner?owner.activeFocusItem:null,originWasCell=!!(origin && origin.day!==undefined && origin.inMonth!==undefined),request=++dayFocusRequest;
        choose(day);
        Qt.callLater(() => {
            if (request !== dayFocusRequest || !visible || view !== "Month") return;
            if (!owner || owner !== content.Window.window || !owner.active || calendar.iso(selected) !== key) return;
            if (originWasCell) focusDay(owner, origin, key);
        });
    }
    function focusDay(owner, origin, key) {
        const cells = [];
        for (let i = 0; i < monthView.dayCells.count; i++) cells.push(monthView.dayCells.itemAt(i));
        const active = owner.activeFocusItem;
        if (active !== origin && (cells.includes(origin) || ![calendarViewport, content, owner.contentItem,
                    null].includes(active))) return;
        const cell = cells.find(item => item && calendar.iso(item.day) === key);
        if (cell) cell.forceActiveFocus();
    }
    function choose(d){calendar.selectDate(d);}
    function step(delta){choose(view==="Year"?new Date(selected.getFullYear()+delta,selected.getMonth(),selected.getDate()):view==="Month"?new Date(month.getFullYear(),month.getMonth()+delta,1):new Date(selected.getFullYear(),selected.getMonth(),selected.getDate()+delta*(view==="Week"?7:1)));}
    WindowGeometry {id:windowGeometry;ownerWindow:root;persistenceKey:"calendar.main"}
    function fitScreen() {
        if(!visible || !screen || !Quickshell.env("SWAYSOCK"))return;
        windowGeometry.fitWorkspace(32,100);
    }

    onScreenChanged:Qt.callLater(root.fitScreen)
    Connections {target:root.screen;function onWidthChanged(){Qt.callLater(root.fitScreen);}
        function onHeightChanged(){Qt.callLater(root.fitScreen);}}
    function openAt(day,event){open();calendar.selectDate(day);if(event){calendar.detail=event;calendar.editing=false;
            inspector=true;}}
    function open(){shell.claimPopup("");if(minimized && Quickshell.env("SWAYSOCK")){Quickshell.execDetached(["swaymsg",'[app_id="org.quickshell" title="^Calendar$"] move workspace current, focus']);minimized=false;}visible=true;if(!calendar.loaded && !calendar.busy)calendar.refresh();Qt.callLater(root.fitScreen);Qt.callLater(()=>{content.forceActiveFocus();if(content.Window.window)content.Window.window.requestActivate();});shell.focusOwnedWindow("Calendar");}
    function eventDetails(event,day){if(day)choose(day);calendar.editing=false;calendar.detail=event;inspector=true;}
    function create(d,hour){choose(d);calendar.startEdit(null);if(hour!==undefined){calendar.setStartHour(hour);}
        inspector=true;}

    Rectangle {id:windowMask;width:root.width;height:root.height;radius:Theme.nativeWindowFrame?0:12;
        layer.enabled:!Theme.nativeWindowFrame && GraphicsInfo.api !== GraphicsInfo.Software;visible:false}
    CalendarCard {id:previousMonth;followingToday:false;visible:false;today:root.shell.currentDate;month:new Date(root.month.getFullYear(),root.month.getMonth()-1,1);selected:month;active:root.visible && root.view==="Week" && root.weekStart<root.month;onMonthChanged:if(active)Qt.callLater(refresh)}
    CalendarCard {id:nextMonth;followingToday:false;visible:false;today:root.shell.currentDate;month:new Date(root.month.getFullYear(),root.month.getMonth()+1,1);selected:month;active:root.visible && root.view==="Week" && new Date(root.weekStart.getFullYear(),root.weekStart.getMonth(),root.weekStart.getDate()+6)>=month;onMonthChanged:if(active)Qt.callLater(refresh)}
    Item {
        id:content;anchors.fill:parent;focus:true
        layer.enabled:!Theme.nativeWindowFrame && GraphicsInfo.api !== GraphicsInfo.Software;
        layer.effect:MultiEffect {maskEnabled:true;maskSource:windowMask}
        Rectangle {anchors.fill:parent;color:root.canvasColor}
        Keys.onPressed:event=>{
            if(InputOwnership.textOwns(event,content.Window.window)){event.accepted=false;return;}
            if(event.key===Qt.Key_Escape){root.inspector=false;calendar.editing=false;event.accepted=true;return;}
            if (!(event.modifiers & Qt.ControlModifier)) return;
            switch (event.key) {
            case Qt.Key_T: root.choose(new Date()); break;
            case Qt.Key_1:
            case Qt.Key_2:
            case Qt.Key_3:
            case Qt.Key_4: root.view = ["Day", "Week", "Month", "Year"][event.key - Qt.Key_1]; break;
            case Qt.Key_N: root.create(root.selected); break;
            case Qt.Key_R: calendar.send({action:"sync"}); break;
            case Qt.Key_F: search.forceActiveFocus(); break;
            case Qt.Key_W: root.visible = false; break;
            default: return;
            }
            event.accepted = true;
        }
        Rectangle {width:root.sidebarWidth;height:parent.height;
            color:Theme.black?"#08080a":Theme.dark?"#2b2b2e":"#f0f0f2"}
        Rectangle {x:root.sidebarWidth;width:parent.width-x;height:root.toolbarHeight;
            color:Theme.black?"#000000":Theme.dark?"#29292c":"#f7f7f8"}
        MouseArea {x:0;y:0;width:parent.width;height:root.toolbarHeight;
            onPressed:if(content.Window.window)content.Window.window.startSystemMove()}
        WindowControls {windowName:"Calendar";windowActive:content.Window.window?content.Window.window.active:false;onTriggered:action=>{const w=content.Window.window;if(action===0){root.visible=false;return;}if(!w)return;if(action===1){if(Quickshell.env("SWAYSOCK")){root.minimized=true;Quickshell.execDetached(["swaymsg",'[app_id="org.quickshell" title="^Calendar$"] move scratchpad']);}else w.showMinimized();}else {if(w.visibility===Window.FullScreen)w.showNormal();else w.showFullScreen();}}}
        CalendarTool {x:94;y:12;label:"☷";Accessible.name:"Show or hide calendars";onClicked:root.sidebar=!root.sidebar}
        CalendarTool {x:134;y:12;label:"+";Accessible.name:"New event";Accessible.description:calendar.busy?"Loading calendars":calendar.writableCalendars.length?"Create an event":"Connect an editable Google calendar to create events";enabled:calendar.writableCalendars.length>0 && !calendar.busy;onClicked:root.create(root.selected)}
        Row {
            id:viewTabs;x:root.compactToolbar?(parent.width-width)/2:root.sidebarWidth+
                (parent.width-root.sidebarWidth-width)/2;y:root.compactToolbar?52:12;spacing:1
            Repeater {model:["Day","Week","Month","Year"]
                delegate:CalendarTool {required property string modelData;label:modelData;width:Math.max(60,implicitWidth);background:Rectangle {radius:6;color:root.view===parent.modelData?(Theme.dark?"#555559":"#dedee1"):parent.hovered?Theme.colors.hover:"transparent"}onClicked:root.view=modelData}
            }
        }
        DesktopTextField {id:search;width:root.width<900?100+(Theme.textRole("label")-12)*5:155;height:Math.max(28,Theme.textRole("label")+14);anchors.right:parent.right;anchors.rightMargin:16;y:12;placeholderText:"Search";font.family:Theme.font;font.pixelSize:Theme.textRole("label");color:Theme.colors.text;placeholderTextColor:Theme.colors.muted;selectByMouse:true;Accessible.name:"Search this month's events";background:Rectangle {radius:6;color:Theme.colors.field;border.color:parent.activeFocus?Theme.colors.accent:Theme.hairline}}
        CalendarSidebar { controller: root; statusHeight: geometryStatus.height }
        ScrollView {
            id:calendarViewport;objectName:"calendar-content-viewport";x:root.sidebarWidth+20;y:root.toolbarHeight+12;
            width:Math.max(1,parent.width-x-20);height:Math.max(1,parent.height-y-16-geometryStatus.height);clip:true
            contentWidth:main.width;contentHeight:main.height
            ScrollBar.horizontal:DesktopScrollBar {}
            ScrollBar.vertical:DesktopScrollBar {}
            function revealFocus(){
                if(!content.Window.window)return;
                const item=content.Window.window.activeFocusItem;if(!item)return;
                let ancestor=item;while(ancestor && ancestor!==main)ancestor=ancestor.parent;if(!ancestor)return;
                const at=item.mapToItem(main,0,0),flick=calendarViewport.contentItem;
                flick.contentX=ScrollGeometry.reveal(flick.contentX,availableWidth,main.width,
                    {start:at.x,length:item.width,margin:0});
                flick.contentY=ScrollGeometry.reveal(flick.contentY,availableHeight,main.height,
                    {start:at.y,length:item.height,margin:0});
            }
            Connections {target:content.Window.window;function onActiveFocusItemChanged(){Qt.callLater(calendarViewport.revealFocus);}}
            Connections {target:content.Window.window?content.Window.window.activeFocusItem:null;ignoreUnknownSignals:true
                function onXChanged(){Qt.callLater(calendarViewport.revealFocus);}
                function onYChanged(){Qt.callLater(calendarViewport.revealFocus);}
                function onWidthChanged(){Qt.callLater(calendarViewport.revealFocus);}
                function onHeightChanged(){Qt.callLater(calendarViewport.revealFocus);}
            }
            onWidthChanged:Qt.callLater(revealFocus)
            onHeightChanged:Qt.callLater(revealFocus)
            onContentWidthChanged:Qt.callLater(revealFocus)
            onContentHeightChanged:Qt.callLater(revealFocus)
            Item {
            id:main;width:Math.max(calendarViewport.availableWidth,(root.view==="Day"?160:420)*Theme.textScale);height:Math.max(calendarViewport.availableHeight,root.view==="Year"?root.viewStart+4*(root.yearTitleHeight+6*root.yearDayHeight)+36:400*Theme.textScale)
            PanelLabel {width:parent.width;text:root.view==="Year"?root.selected.getFullYear():Qt.formatDateTime(root.month,"MMMM yyyy");font.pixelSize:Theme.textRole("display");font.weight:Font.Light}
            Row {anchors.right:parent.right;y:root.navigationY;spacing:3;CalendarTool {label:"‹";Accessible.name:"Previous "+root.view.toLowerCase();onClicked:root.step(-1)}CalendarTool {label:"Today";onClicked:root.choose(new Date())}CalendarTool {label:"›";Accessible.name:"Next "+root.view.toLowerCase();onClicked:root.step(1)}}
            CalendarMonthView { id: monthView; controller: root }
            CalendarYearView { controller: root; viewport: calendarViewport }
            CalendarTimeView { controller: root; metricHeight: timeTextMetrics.height }
        }
        }
        Rectangle {visible:root.inspector;anchors.fill:parent;color:"#30000000";MouseArea {anchors.fill:parent;onClicked:{root.inspector=false;calendar.editing=false;}}}
        ScrollView {id:inspectorScroll;visible:root.inspector;anchors.right:parent.right;anchors.rightMargin:18;y:root.toolbarHeight+6;width:Math.min(350*Theme.textScale,parent.width-36);height:Math.min(parent.height-y-18-geometryStatus.height,calendar.implicitHeight);clip:true
            FocusFlickable {objectName:"calendar-inspector-content";width:inspectorScroll.availableWidth;height:inspectorScroll.availableHeight;contentWidth:width;contentHeight:calendar.implicitHeight
            CalendarCard {id:calendar;width:inspectorScroll.availableWidth;today:root.shell.currentDate;detailsOnly:true;active:root.visible;onOpenCalendar:root.inspector=false;onAccountsRequested:root.shell.openSettings("Internet Accounts")}
            }
        }
        WindowGeometryStatus {id:geometryStatus;text:windowGeometry.persistenceStatus}
    }
}
