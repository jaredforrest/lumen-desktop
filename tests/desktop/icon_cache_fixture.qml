import QtQuick
import Quickshell
import "LUMEN_ASSETS" as Lumen
import "FALLBACK_ASSETS" as Fallback

ShellRoot {
    id: root
    property var jobs: JOBS
    property int index: -1
    property int stage: 0
    property bool capturing: false
    function check(value, message) { if (!value) throw Error(message); }
    function next() {
        index++;
        if (index === jobs.length) {stage=1;cached.iconSource="CALENDAR_SOURCE";
            Lumen.Theme.preferences={iconAppearance:"dark"};return;}
        raw.iconSource=jobs[index].raw;
        cached.iconSource=jobs[index].cache;
    }
    function capture() {
        capturing=true;
        check(rawSurface.grabToImage(a => {
            check(a.saveToFile("OUTPUT/raw-"+index+".png"),"raw capture");
            check(cacheSurface.grabToImage(b => {
                check(b.saveToFile("OUTPUT/cache-"+index+".png"),"cache capture");
                capturing=false;next();
            },Qt.size(192,192)),"cache grab");
        },Qt.size(192,192)),"raw grab");
    }
    FloatingWindow {
        visible:true;implicitWidth:576;implicitHeight:192;color:"transparent"
        Item {id:rawSurface;width:192;height:192;Lumen.AppIcon {id:raw;anchors.fill:parent;
                calendarDate:new Date(2026,10,17)}}
        Item {id:cacheSurface;x:192;width:192;height:192;Lumen.AppIcon {id:cached;anchors.fill:parent;
                calendarDate:new Date(2026,10,17)}}
        Fallback.AppIcon {id:fallback;x:384;width:192;height:192;
            iconSource:"FALLBACK_ASSETS/reference-icons/missing-cache.svg"}
    }
    Timer {
        interval:20;repeat:true;running:true
        onTriggered: {
            try {
                if(capturing)return;
                if(stage===0){if(raw.status===Image.Ready && cached.status===Image.Ready)capture();return;}
                if(stage===1){
                    if(cached.status!==Image.Ready || fallback.status!==Image.Ready)return;
                    check(cached.usingDarkVariant && String(cached.source).endsWith("dark/calendar.svg.png"),
                        "dark calendar cache");
                    check(cached.children.some(child=>child.visible && child.text==="17"),"calendar labels missing");
                    cached.calendarDate=new Date(2026,10,18);
                    check(cached.children.some(child=>child.visible && child.text==="18"),
                        "calendar date stopped updating");
                    check(fallback.cacheFailed && !fallback.failed && String(fallback.source).endsWith(
                            "missing-cache.svg"),"missing cache did not use SVG");
                    fallback.iconSource="FALLBACK_ASSETS/reference-icons/corrupt-cache.svg";stage=2;return;
                }
                if(stage===2){
                    if(fallback.status!==Image.Ready)return;
                    check(fallback.cacheFailed && !fallback.failed && String(fallback.source).endsWith(
                            "corrupt-cache.svg"),"corrupt cache did not use SVG");
                    fallback.iconSource="FALLBACK_ASSETS/reference-icons/valid-cache.svg";stage=3;return;
                }
                if(stage===3){
                    if(fallback.status!==Image.Ready)return;
                    check(!fallback.cacheFailed && !fallback.failed && String(fallback.source).endsWith(
                            "valid-cache.svg.png"),"new source retained failed-cache state");
                    fallback.iconSource="FALLBACK_ASSETS/reference-icons/fonted.svg";stage=4;return;
                }
                if(stage===4){
                    if(fallback.status!==Image.Ready)return;
                    check(!fallback.cacheFailed && !fallback.failed && String(fallback.source).endsWith("fonted.svg"),
                        "uncached artwork did not keep runtime rendering");
                    fallback.iconSource="FALLBACK_ASSETS/reference-icons/calendar.svg";stage=5;return;
                }
                if(stage===5){
                    if(!fallback.calendarFallback)return;
                    check(fallback.children.some(child=>child.visible && child.text!==undefined),
                        "broken calendar lost live fallback labels");
                    console.log("ICON_CACHE_PASS "+jobs.length);Qt.quit();
                }
            } catch(error) {console.error("ICON_CACHE_FAIL "+error);Qt.quit();}
        }
    }
    Component.onCompleted: {Lumen.Theme.preferences={iconAppearance:"light"};Qt.callLater(next);}
}
