import QtQuick
import "MenuVisibilityPolicy.js" as MenuVisibilityPolicy
import "ConfigValues.js" as ConfigValues
import Quickshell
import Quickshell.Io
Item {
    id:root
    property bool active:false
    property bool available:false
    property bool busy:worker.running || pending.length>0
    readonly property bool applying:pending.length>0 || (worker.running && worker.command[1]!=="--settings")
    property var pending:[]
    property string error:""
    property string warning:""
    property var deployment:({state:"idle"})
    readonly property string deploymentMessage:deployment.state==="building"?
        "Saved. Updating the system in the background…":deployment.state==="authorizing"?
        "Saved. Waiting for permission to finish the system update…":deployment.state==="pending"?
        "Saved. System update queued.":deployment.state==="reboot-required"?
        "Saved. The system update is ready for your next restart.":deployment.state==="syncing"?
        (deployment.rebootRequired?"Saved for your next restart. Syncing to GitHub…":
            "Saved and applied. Syncing to GitHub…"):deployment.state==="sync-pending"?
        (deployment.rebootRequired?"Saved for your next restart. GitHub sync will retry.":
            "Saved and applied. GitHub sync will retry."):deployment.state==="failed"?
        "Saved locally. The system update couldn’t finish.":""
    function refreshDeployment(){if(!deploymentReader.running)deploymentReader.running=true;}
    function retryDeployment(){if(!deploymentRetry.running)deploymentRetry.running=true;}
    Process {id:deploymentReader;command:["lumen-nix-settings","deployment-status"];
        stdout:StdioCollector {onStreamFinished:{try{const result=JSON.parse(text);
                if(typeof result.state==="string")root.deployment=result;}catch(e){}}}}
    Process {id:deploymentRetry;command:["lumen-nix-settings","retry-deployment"];onExited:root.refreshDeployment()}
    Timer {interval:2000;running:root.active;repeat:true;triggeredOnStart:true;onTriggered:root.refreshDeployment()}
    property var menuBarPreferences:Theme.menuBarPreferences
    property var preferences:Theme.preferences
    property var desktopPreferences:Theme.desktopPreferences
    property var windowsPreferences:Theme.windowsPreferences
    property var notificationsPreferences:Theme.notificationsPreferences
    property var searchPreferences:Theme.searchPreferences
    property var appearance:({})
    property var system:({})
    function refresh() {if(!worker.running){worker.command=["lumen-appearance","--settings"];worker.running=true;}}
    function setMenuBarPreference(key,value){queue("menuBar",key,value);}
    function setDesktopPreference(key,value){queue("desktop",key,value);}
    function setWindowPreference(key,value){queue("windows",key,value);}
    function setNotificationPreference(key,value){queue("notifications",key,value);}
    function setSearchPreference(key,value){queue("search",key,value);}
    function setPreference(key,value){queue("appearance",key,value);}
    function queue(section,key,value) {
        // Coalesce only pending edits to the same key; never discard a busy edit.
        let edits=pending.filter(edit=>edit.key!==key || edit.section!==section);
        edits.push({section:section,key:key,value:value});pending=edits;
        drain();
    }
    function settingFlag(section) {
        switch(section) {
        case "menuBar": return "--set-menu-bar";
        case "search": return "--set-search";
        case "notifications": return "--set-notifications";
        case "windows": return "--set-windows";
        case "desktop": return "--set-desktop";
        default: return "--set";
        }
    }
    function drain() {
        if(worker.running || pending.length===0)return;
        const edit=pending[0];pending=pending.slice(1);
        error="";
        warning="";
        worker.command=["lumen-appearance",settingFlag(edit.section),edit.key,JSON.stringify(edit.value)];
        worker.running=true;
    }
    onActiveChanged:if(active)refresh()
    Process {
        id:worker
        property bool received:false
        onRunningChanged:if(running)received=false
        stdout:StdioCollector {onStreamFinished:{
            try{
                const data=JSON.parse(text);worker.received=true;
                if(data.error){root.error=data.error;return;}
                const snapshots={
                    menuBarPreferences:MenuVisibilityPolicy.normalize(data.menuBarPreferences ||
                            Theme.menuBarPreferences),
                    preferences:data.preferences,
                    searchPreferences:data.searchPreferences || ({disabledProviders:[]}),
                    notificationsPreferences:data.notificationsPreferences || ({preview:"when_unlocked"}),
                    windowsPreferences:data.windowsPreferences || Theme.windowsPreferences,
                    desktopPreferences:data.desktopPreferences || ({showFiles:false,fileSort:"name",
                            fileDescending:false}),
                    appearance:data.appearance,
                    system:data.system
                };
                for(const key of Object.keys(snapshots))
                    if(!ConfigValues.equivalent(root[key],snapshots[key]))root[key]=snapshots[key];
                root.available=true;root.error="";root.warning=data.warning || "";
            }catch(e){root.error="Unable to read desktop preferences";}
        }}
        onExited:(code,status)=>{if(code!==0 && !root.error)root.error=worker.command[1]==="--settings"?
                "Could not read preferences":"Could not save preferences";
            if(!received)root.error="Settings service did not respond";Qt.callLater(root.drain);}
    }
    Timer {interval:10000;running:root.active;repeat:true;onTriggered:root.refresh()}
}
