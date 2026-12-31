import QtQuick
import QtQuick.Controls
import QtQuick.Window
import QtQuick.Effects
import Quickshell
import "ScrollGeometry.js" as ScrollGeometry
import "SettingsSearch.js" as SettingsSearch

FloatingWindow {
    id:root
    readonly property alias body: scroller.pageBody
    readonly property alias search: navigation.field
    readonly property alias sidebarScroll: navigation.viewport
    readonly property bool selectionActive:content.Window.window?content.Window.window.active:false
    readonly property color selectionFill:selectionActive?Theme.colors.accent:Theme.selection
    readonly property color selectionText:selectionActive?Theme.colors.selectedText:Theme.colors.text
    required property var shell
    required property var service
    readonly property bool interactionBusy:service.applying===true || (!service.available && service.busy===true)
    title:"System Settings"
    visible:false
    implicitWidth:790;implicitHeight:640
    minimumSize:Qt.size(480,320)
    color:"transparent"
    surfaceFormat.opaque:false

    property bool minimized:false
    property bool deploymentDetails:false
    property string page:"Appearance"
    property string controlId:""
    property var history:[{page:"Appearance",control:""}]
    readonly property var searchResults:SettingsSearch.results(search.text,pages)
    property int searchIndex:0
    property var revealedControl:null
    property int navigationGeneration:0
    property int historyIndex:0
    readonly property int sidebarWidth:width<680?182:214
    readonly property var pages:[
        {name:"Wi-Fi",icon:"wifi",color:"#007aff",terms:"wireless network internet"},
        {name:"Bluetooth",icon:"bluetooth",color:"#007aff",terms:"devices pairing"},
        {name:"VPN",icon:"network",color:"#007aff",terms:"mullvad tailscale private network exit node"},
        {name:"General",icon:"gear",color:"#8e8e93",terms:"about system version operating"},
        {name:"Privacy & Security",icon:"gear",color:"#8e8e93",terms:"passwords bitwarden encryption secure boot"},
        {name:"Appearance",icon:"contrast",color:"#56565b",
            terms:"light dark black pitch black auto theme accent colour sunset icons"},
        {name:"Screen Saver",icon:"screen",color:"#56565b",terms:"idle decoration preview animation"},
        {name:"Wallpaper",icon:"screen",color:"#56565b",terms:"image picture background displays"},
        {name:"Input Devices",icon:"controls",color:"#56565b",
            terms:"keyboard mouse trackpad pointer tap scroll repeat"},
        {name:"Accessibility",icon:"person",color:"#007aff",terms:"reduce motion animations"},
        {name:"Desktop & Dock",icon:"screen",color:"#007aff",terms:"magnification icons"},
        {name:"Displays",icon:"sun",color:"#007aff",terms:"brightness screen monitor resolution"},
        {name:"Sound",icon:"speaker",color:"#ff3b30",terms:"volume mute output audio speaker"},
        {name:"Internet Accounts",icon:"person",color:"#007aff",terms:"calendar google icloud accounts"},
        {name:"Notifications",icon:"bell",color:"#ff3b30",terms:"focus do not disturb alerts"},
        {name:"Search",icon:"search",color:"#56565b",terms:"files applications search index"}
    ]
    WindowGeometry {id:windowGeometry;ownerWindow:root;persistenceKey:"settings.main"}
    function fitScreen() {
        if(!visible || !screen || !Quickshell.env("SWAYSOCK"))return;
        windowGeometry.fitWorkspace(32,150);
    }

    Timer {id:fitTimer;interval:100;onTriggered:root.fitScreen()}
    onScreenChanged:Qt.callLater(root.fitScreen)
    Connections {target:root.screen;function onWidthChanged(){fitTimer.restart();}
        function onHeightChanged(){fitTimer.restart();}}
    function findControl(name,item) {
        if(item.objectName===name)return item;
        for(const child of item.children || []){const found=findControl(name,child);if(found)return found;}
        return null;
    }
    function revealControl(generation) {
        if(generation!==navigationGeneration || !controlId)return;
        const entry=SettingsSearch.control(controlId);
        if(!entry || entry.page!==page)return;
        const item=findControl(entry.target,body);
        revealedControl=item;
        if(!item)return;
        const at=item.mapToItem(scroller.contentItem,0,0);
        scroller.contentY=ScrollGeometry.reveal(scroller.contentY,scroller.height,scroller.contentHeight,
            {start:at.y,length:item.height,margin:12});
        if(item.enabled)item.forceActiveFocus(Qt.OtherFocusReason);
    }
    function navigate(name,control) {
        const target=SettingsSearch.destination(name,control || "",pages);
        if(!target)return false;
        if(page!==target.page || controlId!==target.control){
            history=history.slice(0,historyIndex+1).concat([target]);historyIndex=history.length-1;
        }
        page=target.page;controlId=target.control;revealedControl=null;
        const generation=++navigationGeneration;
        Qt.callLater(()=>root.revealControl(generation));return true;
    }
    function acceptSearch(result,query) {
        if(query!==undefined && query!==search.text)return;
        // Capture the record before clearing the model/query.
        if(!result || !navigate(result.page,result.control))return;
        search.text="";
    }
    function openPage(name) {
        if(name)navigate(name);
        if(minimized && Quickshell.env("SWAYSOCK")){
            Quickshell.execDetached(["swaymsg",
                    '[app_id="org.quickshell" title="^System Settings$"] move workspace current, focus']);
            minimized=false;
        }
        const wasVisible=visible;
        visible=true;service.refresh();if(!wasVisible)fitTimer.restart();
        Qt.callLater(()=>{if(content.Window.window){if(content.Window.window.visibility===Window.Minimized)content.Window.window.showNormal();content.Window.window.requestActivate();}if(root.controlId)root.revealControl(root.navigationGeneration);else content.forceActiveFocus();});
    }
    function back(delta) {
        const next=historyIndex+delta;if(next<0 || next>=history.length)return;
        historyIndex=next;page=history[next].page;controlId=history[next].control;revealedControl=null;
        const generation=++navigationGeneration;Qt.callLater(()=>root.revealControl(generation));
    }
    function revealFocus(){
        if(!content.Window.window)return;
        const item=content.Window.window.activeFocusItem;
        if(!item)return;
        for(const viewport of [scroller,sidebarScroll.contentItem]){
            if(!viewport || viewport.contentY===undefined)continue;
            let ancestor=item;
            while(ancestor && ancestor!==viewport.contentItem)ancestor=ancestor.parent;
            if(!ancestor)continue;
            const at=item.mapToItem(viewport.contentItem,0,0);
            viewport.contentY=ScrollGeometry.reveal(viewport.contentY,viewport.height,viewport.contentHeight,
                {start:at.y,length:item.height,margin:8});
        }
    }
    Connections {target:content.Window.window;function onActiveFocusItemChanged(){Qt.callLater(root.revealFocus);}}
    Connections {target:Theme;function onTextScaleChanged(){Qt.callLater(root.revealFocus);}}
    onWidthChanged:Qt.callLater(root.revealFocus)
    onHeightChanged:Qt.callLater(root.revealFocus)
    onPageChanged:{scroller.contentY=0;revealedControl=null;}
    Connections {target:body;function onChildrenChanged(){const generation=root.navigationGeneration;
            Qt.callLater(()=>root.revealControl(generation));}}
    Rectangle {id:windowMask;width:root.width;height:root.height;radius:Theme.nativeWindowFrame?0:12;layer.enabled:!Theme.nativeWindowFrame && GraphicsInfo.api !== GraphicsInfo.Software;visible:false}
    Item {
        layer.enabled:!Theme.nativeWindowFrame && GraphicsInfo.api !== GraphicsInfo.Software
        layer.effect:MultiEffect {maskEnabled:true;maskSource:windowMask}
        id:content;anchors.fill:parent;focus:true
        Keys.onEscapePressed:event=>{if(InputOwnership.textOwns(event,content.Window.window))event.accepted=false;else root.visible=false;}
        Keys.onPressed:event=>{
            if(InputOwnership.textOwns(event,content.Window.window)){event.accepted=false;return;}
            if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_F) {
                search.forceActiveFocus();
                event.accepted = true;
                return;
            }
            if ((event.modifiers & Qt.ControlModifier) && event.key === Qt.Key_W) {
                root.visible = false;
                event.accepted = true;
                return;
            }
            if (!(event.modifiers & Qt.AltModifier)) return;
            if (event.key !== Qt.Key_Left && event.key !== Qt.Key_Right) return;
            root.back(event.key === Qt.Key_Left ? -1 : 1);
            event.accepted = true;
        }
        Rectangle {x:root.sidebarWidth;width:parent.width-x;height:parent.height;color:Theme.colors.background}
        Rectangle {width:root.sidebarWidth;height:parent.height;color:Theme.sidebarMaterial}
        // Use the native Wayland move request so dragging keeps compositor rules.
        MouseArea {x:0;y:0;width:parent.width;height:48;onPressed:if(content.Window.window)content.Window.window.startSystemMove()}
        WindowControls {
            windowName:"System Settings"
            windowActive:content.Window.window ? content.Window.window.active : false
            onTriggered: index => {
                const win=content.Window.window;
                if (index === 0) {
                    root.visible = false;
                    return;
                }
                if (!win) return;
                if (index === 1) {
                    if(Quickshell.env("SWAYSOCK")){root.minimized=true;Quickshell.execDetached(["swaymsg",'[app_id="org.quickshell" title="^System Settings$"] move scratchpad']);}
                    else win.showMinimized();
                    return;
                }
                if (win.visibility === Window.FullScreen) win.showNormal();
                else win.showFullScreen();
            }
        }
        SettingsNavigation {
            id: navigation
            controller: root
            statusHeight: geometryStatus.height
            anchors.fill: parent
        }
        SettingsContent {
            id: scroller
            controller: root
            x: root.sidebarWidth + 24
            y: Math.max(63, navigation.headerBottom + 20)
            width: parent.width - x - 24
            height: Math.max(1, parent.height - y - 18 - geometryStatus.height)
        }
        WindowGeometryStatus {id:geometryStatus;text:windowGeometry.persistenceStatus}
    }
}
