import QtQuick
import QtQuick.Controls
import Quickshell
import Quickshell.Bluetooth
import "NetworkState.js" as NetworkState
Item {
    id: root
    required property string kind
    required property var shell
    required property date today
    property real notificationHeight:420
    property string editingFocus: ""
    readonly property var internet:NetworkState.internet(root.shell.systemState && root.shell.systemState.internet)
    readonly property var focusState:root.shell.notifications.focusState || ({profiles:[],active:"",name:"",until:0,
            scheduled:false})
    function dateStatus(){return datePanel.get()?.status() || null;}
    property bool complete:false
    function ensureKind(){
        const panel=({Controls:controlsPanel,Date:datePanel,"Wi-Fi":connectivityPanel,Bluetooth:connectivityPanel,
                VPN:vpnPanel,Calendar:calendarPanel})[kind];
        if(panel)panel.get();
    }
    onKindChanged:if(complete)ensureKind()
    Component.onCompleted:{complete=true;ensureKind();}
    signal settingsRequested()
    signal panelRequested(string name)
    property real maximumWidth:344
    width: ["Date","Wi-Fi"].includes(kind) ? Math.min(344,maximumWidth) : Math.min(300,maximumWidth)
    readonly property bool enclosingMaterial:["Controls","Date","Now Playing","VPN"].includes(kind)
    implicitHeight:panelContents.height+(enclosingMaterial?24:0)
    height:implicitHeight
    // Notification cards and widgets own their individual materials.
    PanelSurface {anchors.fill:parent;visible:root.enclosingMaterial && root.kind!=="Date"}
    DeferredWindow {id:controlsPanel;source:Qt.resolvedUrl("ControlCentre.qml");visualParent:controlsSlot
        initialProperties:({shell:root.shell,width:Qt.binding(()=>panelContents.width),
                visible:Qt.binding(()=>root.kind==="Controls")})}
    Connections {target:controlsPanel.item;function onSettingsRequested(){root.settingsRequested();}
        function onPanelRequested(name){root.panelRequested(name);}}
    DeferredWindow {id:datePanel;source:Qt.resolvedUrl("NotificationPanel.qml");visualParent:panelContents
        initialProperties:({shell:root.shell,today:Qt.binding(()=>root.today),width:Qt.binding(()=>panelContents.width),
                visible:Qt.binding(()=>root.kind==="Date")})}
    DeferredWindow {id:connectivityPanel;source:Qt.resolvedUrl("ConnectivityPanel.qml");visualParent:panelContents
        initialProperties:({controls:root.shell.systemState,kind:Qt.binding(()=>root.kind),
                width:Qt.binding(()=>panelContents.width),
                visible:Qt.binding(()=>["Wi-Fi","Bluetooth"].includes(root.kind))})}
    Connections {target:connectivityPanel.item;function onBackRequested(){root.panelRequested("Controls");}}
    DeferredWindow {id:vpnPanel;source:Qt.resolvedUrl("VpnPanel.qml");visualParent:panelContents
        initialProperties:({service:root.shell.vpn,compact:true,width:Qt.binding(()=>panelContents.width),
                visible:Qt.binding(()=>root.kind==="VPN")})}
    Connections {target:vpnPanel.item;function onBackRequested(){root.panelRequested("Controls");}
        function onSettingsRequested(){root.shell.openSettings("VPN");}}
    DeferredWindow {id:calendarPanel;source:Qt.resolvedUrl("CalendarCard.qml");visualParent:panelContents
        initialProperties:({today:Qt.binding(()=>root.today),compact:true,width:Qt.binding(()=>panelContents.width),
                visible:Qt.binding(()=>root.kind==="Calendar")})}
    Connections {target:calendarPanel.item;function onOpenCalendar(day){root.shell.openCalendarAt(day,null);}
        function onEventRequested(event,day){root.shell.openCalendarAt(day,event);}}
    Column {id:panelContents;x:root.enclosingMaterial?12:0;y:x;width:parent.width-x*2;spacing:12
    Item {id:controlsSlot;width:parent.width;height:controlsPanel.item?controlsPanel.item.height:0;
        visible:root.kind==="Controls"}

    PanelSurface {visible:root.kind==="Internet";width:parent.width;height:internetBody.height+28
      Column {id:internetBody;x:14;y:14;width:parent.width-28;spacing:8
        ControlRow {width:parent.width;text:"‹  Control Centre";onClicked:root.panelRequested("Controls")}
        PanelLabel {text:"Internet";font.weight:Font.DemiBold;font.pixelSize:15}
        PanelLabel {width:parent.width;wrapMode:Text.WordWrap;elide:Text.ElideNone;
          color:root.internet.status==="online"?Theme.colors.text:root.internet.status==="offline"?Theme.errorText:
              Theme.warningText;
          text:root.internet.message || "Checking internet connection…"}
        PanelLabel {width:parent.width;wrapMode:Text.WordWrap;elide:Text.ElideNone;color:Theme.colors.muted;
          text:{const s=root.internet,r=s.routes || ({}),v4=r["4"] || ({}),v6=r["6"] || ({});
            return "IPv4: "+(v4.available?(v4.interface || "route found"):"no route")+" · IPv6: "+
                (v6.available?(v6.interface || "route found"):"no route");}}
        PanelLabel {width:parent.width;wrapMode:Text.WordWrap;elide:Text.ElideNone;color:Theme.colors.muted;
          text:{const s=root.internet,d=s.dns || ({}),v=s.vpn || ({});
            return "DNS: "+(d.status || "not checked")+" · Mullvad: "+(v.state || "unavailable")+
                (v.selected_route?" (selected route)":"")+(v.locked_down?" (lockdown on)":"");}}
        PanelLabel {width:parent.width;wrapMode:Text.WordWrap;elide:Text.ElideNone;color:Theme.colors.muted;
          text:{const s=root.internet,c=s.checks || [],ok=c.filter(x=>x.ok).length;
            return c.length?"Secure reachability: "+ok+" of "+c.length+" checks passed":
                "Secure reachability: no route to test";}}
        ControlRow {width:parent.width;text:"Check again";
            enabled:!!root.shell.systemState && typeof root.shell.systemState.refreshInternet==="function";
            onClicked:root.shell.systemState.refreshInternet(true)}
        ControlRow {width:parent.width;text:"Network settings…";onClicked:root.shell.openSettings("Network")}
        ControlRow {width:parent.width;text:"VPN controls…";onClicked:root.panelRequested("VPN")}
      }
    }
    PanelSurface {visible:root.kind==="Focus" && root.editingFocus==="";width:parent.width;height:focusBody.height+32
      Column {id:focusBody;x:16;y:16;width:parent.width-32;spacing:8
        ControlRow {width:parent.width;text:"‹  Control Centre";onClicked:root.panelRequested("Controls")}
        PanelLabel {text:"Focus";font.weight:Font.DemiBold}
        PanelLabel {width:parent.width;wrapMode:Text.WordWrap;
            text:root.focusState.active?(root.focusState.name+(root.focusState.until?" · until "+
                    Qt.formatTime(new Date(root.focusState.until*1000),"HH:mm"):root.focusState.scheduled?
                    " · scheduled":" · until turned off")):"Off";color:Theme.colors.muted}
        ControlRow {width:parent.width;text:"Off";
            onClicked:root.shell.notifications.command({action:"focus",profile:""})}
        Repeater {model:root.focusState.profiles
            delegate:Column {required property var modelData;width:parent.width;spacing:2
                ControlRow {width:parent.width;text:(root.focusState.active===modelData.id?"✓  ":"")+modelData.name;
                    onClicked:root.shell.notifications.command({action:"focus",profile:modelData.id})}
                ControlRow {width:parent.width;text:"For one hour";
                    onClicked:root.shell.notifications.command({action:"focus",profile:modelData.id,seconds:3600})}
                ControlRow {width:parent.width;text:"Configure…";onClicked:root.editingFocus=modelData.id}
            }
        }
        ControlRow {width:parent.width;text:"Use schedules";
            onClicked:root.shell.notifications.command({action:"focus",profile:null})}
        PanelLabel {width:parent.width;wrapMode:Text.WordWrap;color:Theme.colors.muted;
            text:"Focus silences banners except allowed apps. Notifications remain in Notification Centre."}
    }
      }
    PanelSurface {visible:root.kind==="Focus" && root.editingFocus!=="";width:parent.width;
        height:focusEditorBody.height+32
      Column {id:focusEditorBody;x:16;y:16;width:parent.width-32;spacing:8
        ControlRow {width:parent.width;text:"‹  Focus";onClicked:root.editingFocus=""}
        FocusProfileEditor {width:parent.width;service:root.shell.notifications;profileId:root.editingFocus}
    }
      }
    PanelLabel {visible:root.kind==="Controls" && text!=="";width:parent.width;wrapMode:Text.WordWrap;
        text:root.shell.systemState.error;color:Theme.colors.muted}
    PanelSurface {
        visible:root.kind==="Sound"
        width:parent.width; height:body.height+32
        Column {
            id:body;x:16;y:16;width:parent.width-32;spacing:12
            SoundControl { shell:root.shell;width:parent.width }
            Rectangle { width:parent.width;height:1;color:Theme.hairline }
            PanelLabel { text:"Output";font.weight:Font.DemiBold }
            Repeater {
                model: root.shell.audioState.outputs
                delegate: ControlRow {
                    required property var modelData
                    width: body.width; height: 36
                    text: (root.shell.audioState.sink === modelData ? "✓  " : "    ") +
                        (modelData.nickname || modelData.description || modelData.name)
                    Accessible.name: "Use " + (modelData.description || modelData.name)
                    onClicked:root.shell.audioState.selectOutput(modelData)
                }
            }
            PanelLabel {visible:root.shell.audioState.outputs.length===0;text:"No output devices";
                color:Theme.colors.muted}
            ControlRow { width:parent.width;text:root.shell.audioState.muted?"Unmute":"Mute";
                enabled:root.shell.audioState.available;onClicked:root.shell.audioState.toggleMute() }

            ControlRow {width:parent.width;height:25;text:"Sound Settings…";onClicked:root.settingsRequested()}
        }
    }
    CaptureReport {visible:root.kind==="Capture";width:parent.width;state:root.shell.capture || null}




    Column {visible:root.kind==="Now Playing";width:parent.width;spacing:8
        ControlRow {width:parent.width;text:"‹  Control Centre";onClicked:root.panelRequested("Controls")}
        MediaControl {width:parent.width;height:Math.max(245,implicitHeight);expanded:true}
    }
    }
}
