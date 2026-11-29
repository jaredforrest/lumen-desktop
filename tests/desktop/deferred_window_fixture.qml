import QtQuick
import Quickshell
import "LUMEN_ASSETS" as Lumen
ShellRoot {
    Lumen.DeferredWindow { id: first; source: "TEST_WINDOW"; initialProperties: ({token:42}) }
    Lumen.DeferredWindow { id: second; source: "TEST_WINDOW"; initialProperties: ({token:7}) }
    Timer { interval:50; running:true; onTriggered: {
        try {
            function check(value,message){if(!value)throw Error(message);}
            check(first.item===null && second.item===null,"Hidden windows constructed at startup");
            const a=first.get();check(!!a && a.token===42 && !a.visible,"First load lost required properties");
            a.touch();check(first.get()===a && first.item.uses===1,"Repeated access lost the same window state");
            check(second.item===null,"Opening one window loaded another");
            const b=second.get();check(!!b && b!==a && b.token===7,"Independent window state shared or missing");
            a.visible=true;check(a.visible && !b.visible,"First window failed to open independently");
            a.visible=false;check(first.get()===a && a.uses===1,"Closing discarded retained state");
            console.log("DEFERRED_WINDOW_PASS");Qt.quit();
        } catch(error) {console.error("DEFERRED_WINDOW_FAIL "+error);Qt.quit();}
    }}
}
