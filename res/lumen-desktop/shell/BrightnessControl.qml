import QtQuick
import QtQuick.Controls
import Quickshell
import Quickshell.Io
import "ConfigValues.js" as ConfigValues
Column {
    id: root
    property var displays:[]
    property string selectedBus:""
    property var display:displays.find(d=>d.bus===selectedBus) || (displays.length===1?displays[0]:null)
    property real level: display ? display.level : 0
    property real pending: -1
    property string error: ""
    property bool editing: false
    property int revision: 0
    property string writingBus: ""
    onSelectedBusChanged:{revision++;pending=-1;editing=false;debounce.stop();error="";const selected=displays.find(d=>
        d.bus===selectedBus) || (displays.length===1?displays[0]:null);level=selected?selected.level:0;}
    readonly property string helper: "lumen-system-controls"
    spacing:6
    function flush() {
        if(writer.running || !display || pending<0)return;
        writer.command=[helper,"brightness",display.bus,String(Math.round(pending*display.maximum))];
        writingBus=display.bus;pending=-1;writer.running=true;
    }
    DesktopComboBox {visible:root.displays.length>1;width:parent.width;model:root.displays;textRole:"name";
        currentIndex:root.displays.findIndex(d=>d.bus===root.selectedBus);displayText:currentIndex<0?"Choose display":
        currentText;onActivated:index=>{root.selectedBus=root.displays[index].bus;root.level=root.display.level;
        } Accessible.name:"Brightness display"}
    PanelLabel {text:root.display?"Display":"Display · Unavailable";font.pixelSize:Theme.textSize(12);
        font.weight:Font.DemiBold}
    SystemSlider {
        id: slider;hoverEnabled:true;width:parent.width;height:18;from:0;to:1;value:root.level;enabled:!!root.display
        leftPadding:24;rightPadding:26
        Accessible.name:"Display brightness"
        leadingGlyph:"sun";trailingGlyph:"sun"
        onPressedChanged:{root.editing=pressed;if(!pressed)root.flush();}
        onMoved:{root.level=value;root.pending=value;root.revision++;root.error="";debounce.restart();}
        Accessible.description:root.error || (root.display ? root.display.name :
            "Brightness control is not available for this display")
        OwnedToolTip {
            id:brightnessTip;target:slider
            text:root.error || (root.display ? root.display.name :
                "Brightness control is not available for this display")
        }
    }
    Timer {id:debounce;interval:100;onTriggered:root.flush()}
    Process {id:writer;onExited:(code,status)=>{if(root.display && root.display.bus===root.writingBus &&
        code!==0)root.error="The display rejected the brightness change";if(root.pending>=0)root.flush();
        else refresh.restart();}}
    Process {
        id:reader;property int requestRevision:0
        command:[root.helper,"displays"]
        stdout:StdioCollector {onStreamFinished:{try{const s=JSON.parse(text);
            if(reader.requestRevision!==root.revision || root.editing || writer.running || root.pending>=0)return;
            const displays=s.displays || [];if(!ConfigValues.equivalent(root.displays,displays))root.displays=displays;
            if(root.display)root.level=root.display.level;}catch(e){root.displays=[];}}}
    }
    // Hidden panels do not poll hardware. Detection/read caches are shared by all controls.
    Timer {id:refresh;interval:30000;running:root.visible;repeat:true;triggeredOnStart:true;
        onTriggered:{if(!reader.running && !writer.running && !root.editing && root.pending<0){reader.requestRevision=
        root.revision;reader.running=true;}}}
}
