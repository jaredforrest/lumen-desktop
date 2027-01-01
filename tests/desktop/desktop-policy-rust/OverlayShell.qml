import QtQuick

QtObject {
    required property var recorder
    required property var search
    required property var activateEntry
    readonly property QtObject notifications: QtObject {
        property string error: ""
        property bool available: true
        property bool dnd: false
        property var policies: ({})
        property var expandedCards: ({})
        property var history: [({
                    id: 7,
                    app: "Private application",
                    desktop: "",
                    summary: "Retained notification",
                    body: "Synthetic visible body",
                    icon: "",
                    image: "",
                    timestamp: Date.now() + 3600000,
                    actions: [
                        {
                            id: "default",
                            label: "Open"
                        }
                    ],
                    urgency: 1,
                    resident: true,
                    transient: false,
                    banner: false,
                    unread: true
                })]
        property var groups: [({
                    key: "private",
                    rows: history
                })]
        function command(value) {
            recorder.actions = recorder.actions.concat(JSON.stringify(value));
        }
        function invoke(row, key) {
            recorder.actions = recorder.actions.concat(key);
        }
    }
    readonly property QtObject exportedMenu: QtObject {
        property var state: ({
                menu: null,
                token: ""
            })
        function label(value) {
            return value;
        }
    }

    property string popupOwner: ""
    property int focusEpoch: 0
    property var activationHistory: []
    property var applicationActivationHistory: []
    property var runningApplications: []
    property var windows: [({
                appId: "fixture.first",
                title: "First document",
                id: 101,
                pid: 11
            }), ({
                appId: "fixture.second",
                title: "Second document",
                id: 102,
                pid: 12
            })]
    property var entries: [({
                id: "fixture.first",
                name: "First application",
                icon: "application-x-executable",
                noDisplay: false
            }), ({
                id: "fixture.second",
                name: "Second application",
                icon: "application-x-executable",
                noDisplay: false
            })]
    property var groupMembershipDrag: null
    property date currentDate: new Date(2026, 9, 20)

    property string volume: ""
    property var audioState: ({
            available: false,
            muted: false
        })
    property var systemState: ({
            wifi: {
                available: false,
                networks: []
            },
            power: {
                available: false,
                percentage: 0
            },
            internet: {
                available: false
            }
        })
    property var vpn: ({
            mullvad: {
                installed: false,
                state: "unavailable"
            },
            tailscale: {
                installed: false,
                state: "unavailable"
            }
        })
    signal dismissPopups(string owner)
    function claimPopup(owner) {
        popupOwner = owner;
        dismissPopups(owner);
    }
    function entryFor(window) {
        return entries.find(item => item.id === window.appId) || null;
    }
    function appLabel(entry) {
        return entry.name;
    }
    function appIcon(entry) {
        return Qt.resolvedUrl("assets/shell/icons/application.svg");
    }
    function nameForAppId(id, title) {
        return title;
    }
    function preferredOutput() {
        return "HEADLESS-1";
    }
    function runningFor(entry) {
        return true;
    }
    function applicationInstanceKey(entry) {
        return entry.id;
    }
    function activate(entry) {
        activateEntry(entry);
    }
    function focusWindow(window) {
        recorder.actions = recorder.actions.concat(window.id);
    }
    function iconPath(icon) {
        return "";
    }
    function openSettings(page) {
        recorder.actions = recorder.actions.concat("settings");
    }
}
