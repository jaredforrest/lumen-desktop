import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell

Column {
    required property var controller
    SearchHistoryState {id:settingsHistory;active:controller.visible && controller.page==="Search"}
    ClipboardState {id:settingsClipboard;active:controller.visible && controller.page==="Search";listWhenActive:false}
    visible:controller.page==="Search";width:parent.width;spacing:12
    PanelLabel {width:parent.width;wrapMode:Text.WordWrap;text:"Search applications, personal folders and ~/data.";
        font.pixelSize:Theme.textSize(14)}
    PanelLabel {width:parent.width;wrapMode:Text.WordWrap;text:
            "Desktop, Documents, Downloads, Pictures, Music, Videos and data. Filters: kind:folder, kind:file, " +
                "ext:pdf, in:Documents, since:2026-01-01, before:2027-01-01. Dates filter the last modification " +
                "time.";
        color:Theme.colors.muted}
    SettingsToggle {objectName:"settings-control-save-recent-search-queries";
        width:parent.width;text:"Save recent search queries";detail:
            "Keep up to 20 queries on this device. Queries can contain sensitive text. Clipboard searches are " +
                "excluded.";
        checked:controller.service.searchPreferences.queryHistory===true;
        enabled:controller.service.available && !controller.interactionBusy;
        onClicked:controller.service.setSearchPreference("queryHistory",checked)}
    ControlRow {objectName:"settings-control-clear-search-history";width:parent.width;text:"Clear Search History";
        enabled:!settingsHistory.busy;onClicked:settingsHistory.clear()}
    PanelLabel {visible:!!settingsHistory.error;width:parent.width;wrapMode:Text.WordWrap;text:settingsHistory.error;
        color:Theme.colors.muted}
    PanelLabel {text:"Include in Search";font.weight:Font.DemiBold}
    Repeater {model:[{id:"applications",label:"Applications"},{id:"files",label:"Files and folders"},
            {id:"actions",label:"Desktop and application actions"},{id:"clipboard",label:"Clipboard history"}]
        SettingsToggle {required property var modelData;width:parent.width;text:modelData.label
            checked:!(controller.service.searchPreferences.disabledProviders || []).includes(modelData.id)
            enabled:controller.service.available && !controller.interactionBusy
            onClicked:{let disabled=(controller.service.searchPreferences.disabledProviders || []).filter(id=>
                        id!==modelData.id);if(!checked)disabled.push(modelData.id);
                controller.service.setSearchPreference("disabledProviders",disabled);}
        }
    }
    ControlRow {objectName:"settings-control-disable-clipboard-history";width:parent.width;
        text:"Disable Clipboard History";detail:settingsClipboard.enabled?"Stop collection and remove saved entries":
            "History collection is disabled";enabled:settingsClipboard.enabled && !settingsClipboard.busy;
        onClicked:settingsClipboard.disable()}
    ControlRow {objectName:"settings-control-clear-clipboard-history";width:parent.width;text:"Clear Clipboard History";
        enabled:settingsClipboard.enabled && !settingsClipboard.busy;onClicked:settingsClipboard.clear()}
    PanelLabel {visible:!!settingsClipboard.error;width:parent.width;wrapMode:Text.WordWrap;
        text:settingsClipboard.error;color:Theme.colors.muted}
    PanelLabel {width:parent.width;wrapMode:Text.WordWrap;text:
            "Disabled providers are excluded from results. Disabling Clipboard here does not revoke collection " +
                "consent; use Disable Clipboard History above to stop collection. Query history is saved only when " +
                "enabled above.";
        color:Theme.colors.muted;font.pixelSize:Theme.textSize(11)}
    ControlRow {objectName:"settings-control-open-search";width:parent.width;text:"Open Search";detail:"Super+P";
        onClicked:{controller.visible=false;controller.shell.launchApps();}}
    ControlRow {objectName:"settings-control-refresh-file-index";width:parent.width;text:"Refresh file index";
        enabled:controller.shell.search.available && !controller.shell.search.scanning;
        onClicked:controller.shell.search.refresh()}
    PanelLabel {width:parent.width;wrapMode:Text.WordWrap;
        text:!controller.shell.search.available?"The index starts when Search opens.":controller.shell.search.scanning?
            "Updating the index…":controller.shell.search.indexed+" files and folders indexed";color:Theme.colors.muted}
}
