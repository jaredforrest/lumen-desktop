import QtQuick
QtObject {
    required property var bar
    required property var actions
    readonly property var shell: bar.shell
    function rows() {
        if(bar.menu==="Overflow")return bar.overflowItems;
        if(bar.filesFocused){const rows=shell.filesItems(bar.menu);if(rows)return rows;}
        if (bar.menu.startsWith("Unassigned: ")) return [{
                label:bar.menu.substring(12) + " is unassigned"},
            {label:"Open Applications…",action:"apps"}];
        if (bar.menu === "File") return [{label:"Open Application…",action:"apps"},
            {label:"New Terminal",action:"terminal"}].concat(bar.menuWindow ?
                [{label:"Close Window",action:"close"}] : []);
        // These commands remain disabled until app-exported menus are integrated.
        if (bar.menu === "Edit") return [{label:"Undo"},{label:"Redo"},{label:"Cut"},{label:"Copy"},
            {label:"Paste"},{label:"Select All"}];
        if (bar.menu === "View") return bar.menuWindow ?
            [{label:bar.menuWindow.fullscreen ? "Exit Full Screen" : "Enter Full Screen",
                action:"fullscreen"}] : [{label:"Enter Full Screen"}];
        if (bar.menu === "Go") return [{label:"Applications…",action:"apps"},
            {label:"Terminal",action:"terminal"}];
        if (bar.menu === "Window") return windowRows();
        if (bar.menu === "Application") return applicationRows();
        return systemRows();
    }
    function windowRows() {
        return (bar.menuWindow ? [{label:"Minimize",action:"minimize"},{label:"Fill / Restore",action:"fill"
                },{label:bar.menuWindow.fullscreen?"Exit Full Screen":"Enter Full Screen",action:"fullscreen"
                },{label:"",separator:true}] : []).concat(shell.windows.map(w=>({label:w.title || w.appId,win:w})));
    }
    function applicationRows() {
        return bar.menuWindow ? [{label:"Bring to Front",action:"focus"},{label:"Close Window",action:"close"
            },{label:"Close All Windows",action:"close-all",enabled:actions.windowGroup(bar.menuWindow).windows.length>0
            }] : [{label:"Show Applications",action:"apps"}];
    }
    function systemRows() {
        if (bar.menu === "Sound") return [{label:shell.volume || "Audio unavailable"},
            {label:"Mute / Unmute",action:"mute"},{label:"Volume Up",action:"up"},
            {label:"Volume Down",action:"down"},{label:"Sound Settings…",action:"sound"}];
        if (bar.menu === "Date") return [{label:Qt.formatDateTime(bar.clockDate,"dddd, d MMMM yyyy")},
            {label:Qt.formatDateTime(bar.clockDate,"h:mm AP")}];
        if (bar.menu === "Help") return [{label:"Search Desktop Help…",action:"help"},
            {label:"Reference Board…",action:"reference"}];
        return [{label:"About This Computer",action:"about"},{label:"System Settings…",action:"settings"
            },{label:"",separator:true},{label:"Applications…",action:"apps"
            },...(shell.nativeShowDesktop?[{label:"Show Desktop",action:"show-desktop"
                }]:[]),{label:"",separator:true},{label:"Sleep…",action:"session:suspend"
            },{label:"Restart…",action:"session:reboot"},{label:"Shut Down…",action:"session:poweroff"
            },{label:"",separator:true},{label:"Lock Screen",action:"lock"},{label:"Log Out…",action:"session:logout"}];
    }
}
