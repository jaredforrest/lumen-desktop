import QtQuick
import Quickshell
import Quickshell.Io
import "LUMEN_ASSETS" as Lumen
ShellRoot {
    property int entryUpdates: 0
    property bool initialEntriesChecked: false
    property int attempts: 0
    Lumen.ApplicationEntriesState { id: applications; onEntriesChanged: if(entries.length>0) entryUpdates++ }
    FileView { id: entryFile; path: "TEST_DESKTOP_ENTRY" }
    Lumen.DeferredWindow { id: first; source: "TEST_WINDOW"; initialProperties: ({token:42}) }
    Lumen.DeferredWindow { id: second; source: "TEST_WINDOW"; initialProperties: ({token:7}) }
    Item {id:host;width:240;height:120}
    Lumen.DeferredWindow {id:panel;source:"TEST_PANEL";visualParent:host;initialProperties:({token:9})}
    property bool wantSurface:false
    property int surfaceToken:11
    Lumen.DeferredWindow {id:surface;source:"TEST_PANEL";requested:wantSurface;
        initialProperties:({token:Qt.binding(()=>surfaceToken)})}
    Lumen.DeferredWindow {id:initialSurface;source:"TEST_PANEL";requested:true;initialProperties:({token:23})}
    Timer { interval:50; running:true; repeat:true; onTriggered: {
        try {
            function check(value,message){if(!value)throw Error(message);}
            check(applications.entries.length===30,"Application scan lost entries");
            if(!initialEntriesChecked) {
                check(entryUpdates===1,"Application scan published partial lists");
                initialEntriesChecked=true;
                entryFile.setText("[Desktop Entry]\nType=Application\nName=Updated\nExec=true\n");
                return;
            }
            if(applications.entries.find(entry=>entry.id==="fixture-0").name!=="Updated") {
                if(++attempts<40)return;
                throw Error("Desktop entry updates stopped propagating");
            }
            check(first.item===null && second.item===null,"Hidden windows constructed at startup");
            const a=first.get();check(!!a && a.token===42 && !a.visible,"First load lost required properties");
            a.touch();check(first.get()===a && first.item.uses===1,"Repeated access lost the same window state");
            check(second.item===null,"Opening one window loaded another");
            const b=second.get();check(!!b && b!==a && b.token===7,"Independent window state shared or missing");
            a.visible=true;check(a.visible && !b.visible,"First window failed to open independently");
            a.visible=false;check(first.get()===a && a.uses===1,"Closing discarded retained state");
            check(panel.item===null,"Hidden panel constructed at startup");
            const p=panel.get();check(p.parent===host && p.width===120 && p.token===9,
                "Panel lost visual parent, geometry or required properties");
            p.touch();host.width=300;check(p.width===150 && panel.get()===p && p.uses===1,
                "Panel lost responsive geometry or retained state");
            check(surface.item===null,"Disabled surface constructed at startup");
            check(initialSurface.item && initialSurface.item.token===23,
                "Initially requested surface lost required properties");
            wantSurface=true;
            const deferred=surface.item;check(deferred && deferred.token===11,"Enabling a surface did not load it");
            surfaceToken=19;check(deferred.token===19,"Deferred surface lost its property binding");
            deferred.touch();wantSurface=false;wantSurface=true;
            check(surface.item===deferred && deferred.uses===1,"Toggling a surface discarded retained state");
            console.log("DEFERRED_WINDOW_PASS");Qt.quit();
        } catch(error) {console.error("DEFERRED_WINDOW_FAIL "+error);Qt.quit();}
    }}
}
