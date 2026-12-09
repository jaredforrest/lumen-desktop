import QtQuick
import QtQuick.Controls
import QtQuick.Effects
import QtQuick.Window
import Quickshell

Item {
    id: view
    focus: true
    property string displayName: Quickshell.env("LUMEN_AUTH_NAME") || Quickshell.env("USER") || "User"
    property string errorMessage: ""
    property string prompt: "Enter Password"
    property bool busy: false
    property bool observePromptFrames: false
    readonly property bool promptInteractive: observePromptFrames && visible && !busy
        && password.enabled && password.activeFocus && !!view.Window.window && view.Window.window.active
    property bool promptFrameReported: false
    onPromptInteractiveChanged: promptFrameReported = false
    signal focusedFrame()
    Connections {
        target: view.Window.window
        enabled: view.observePromptFrames
        function onFrameSwapped() {
            if (!view.promptInteractive || view.promptFrameReported) return;
            view.promptFrameReported = true;
            view.focusedFrame();
        }
    }
    onBusyChanged: {if(busy && password){password.clear();passwordVisible=false;}else Qt.callLater(() => password.forceActiveFocus());}
    property alias passwordVisible: visibilityToggle.checked
    property bool echoResponse: false
    onEchoResponseChanged:if(password){password.clear();passwordVisible=false;}
    onPromptChanged:if(password){password.clear();passwordVisible=false;}
    onVisibleChanged:if(!visible && password){password.clear();passwordVisible=false;}
    property date now: new Date()
    readonly property real unit: Math.max(0.65, Math.min(1.6, height / 900))
    signal submitted(string response)
    signal powerRequested(string action)
    Timer { interval: 1000; running: true; repeat: true; onTriggered: view.now = new Date() }
    function openPowerMenu() { powerPopup.open(); }
    component PowerIcon: Canvas {
        antialiasing: true
        onPaint: {
            const c = getContext("2d");
            c.reset(); c.scale(width / 24, height / 24);
            c.strokeStyle = "#eeeeee"; c.lineWidth = 1.8; c.lineCap = "round";
            c.beginPath(); c.arc(12, 13, 7.5, -Math.PI / 3, Math.PI * 4 / 3); c.stroke();
            c.beginPath(); c.moveTo(12, 3); c.lineTo(12, 12); c.stroke();
        }
    }
    function clear() { password.clear();passwordVisible=false;password.forceActiveFocus(); }
    function clearResponse() { password.clear();passwordVisible=false; }
    component AuthAction: Button {
        focusPolicy: Qt.StrongFocus
        background: Rectangle {
            radius: height / 2
            color: parent.down ? "#60ffffff" : parent.hovered ? "#45ffffff" : "#25ffffff"
            border.width: parent.activeFocus ? 2 : 0
            border.color: "white"
        }
    }
    function submit() {
        if (view.busy || !password.text.length) return;
        const response = password.text;
        password.clear();
        passwordVisible=false;
        view.submitted(response);
    }
    Image { anchors.fill: parent; source: Qt.resolvedUrl("wallpaper.png"); fillMode: Image.PreserveAspectCrop; asynchronous: false }
    // Keep foreground contrast consistent on both the greeter and lock surfaces.
    Rectangle { anchors.fill: parent; color: "#08000000" }
    Column {
        width: parent.width
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.round(view.height * 0.092)
        spacing: -6 * view.unit
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            width: Math.max(1, view.width - 48 * view.unit)
            horizontalAlignment: Text.AlignHCenter
            elide: Text.ElideRight
            textFormat: Text.PlainText
            text: Qt.formatDate(view.now, Qt.locale().dateFormat(Locale.LongFormat).replace("dddd", "ddd"))
            font.family: "Interlude Variable"; font.pixelSize: 24 * view.unit; font.weight: Font.DemiBold
            color: "#d8e7ee"
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            width: Math.max(1, view.width - 48 * view.unit)
            horizontalAlignment: Text.AlignHCenter
            fontSizeMode: Text.Fit
            minimumPixelSize: Math.round(54 * view.unit)
            textFormat: Text.PlainText
            objectName: "clock"
            text: Qt.formatTime(view.now, Qt.locale().timeFormat(Locale.ShortFormat))
            font.family: "Interlude Variable"; font.pixelSize: Math.round(122 * view.unit); font.weight: Font.Medium
            color: "#c7e1e9"
            renderType: Text.CurveRendering
        }
    }
    Row {
        anchors.right: parent.right; anchors.top: parent.top
        anchors.margins: 16 * view.unit
        spacing: 18 * view.unit
        Text {
            anchors.verticalCenter: parent.verticalCenter
            text: Quickshell.env("LUMEN_AUTH_LAYOUT") || "UK"; color: "#eeeeee"
            font.family: "Interlude Variable"; font.pixelSize: 13 * view.unit
        }
        AuthAction {
            width: 28 * view.unit; height: width
            contentItem: PowerIcon {}
            Accessible.name: "Power options"
            onClicked: powerPopup.open()
        }
    }
    Column {
        id: profile
        width: 300 * view.unit
        anchors.horizontalCenter: parent.horizontalCenter
        y: Math.min(view.height * 0.735, view.height - height - 35 * view.unit)
        spacing: 12 * view.unit
        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 58 * view.unit; height: width; radius: width / 2
            color: "#89b3c7"; border.color: "#70ffffff"; border.width: 1
            Image {id:portrait;anchors.fill:parent;source:Quickshell.env("LUMEN_AUTH_PORTRAIT") || "";fillMode:Image.PreserveAspectCrop;visible:false}
            Rectangle {id:portraitMask;anchors.fill:parent;radius:width/2;color:"white";layer.enabled:true;visible:false}
            MultiEffect {anchors.fill:parent;source:portrait;maskEnabled:true;maskSource:portraitMask;visible:portrait.status===Image.Ready}
            Text {visible:portrait.status!==Image.Ready; anchors.centerIn: parent; text: view.displayName.charAt(0); color: "white"; font.family: "Interlude Variable"; font.pixelSize: 29 * view.unit; font.weight: Font.Medium }
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            objectName: "displayName"
            width: parent.width; horizontalAlignment: Text.AlignHCenter; elide: Text.ElideRight
            textFormat: Text.PlainText
            text: view.displayName; color: "white"
            Accessible.name: view.displayName
            font.family: "Interlude Variable"; font.pixelSize: 18 * view.unit; font.weight: Font.DemiBold
        }
        Rectangle {
            anchors.horizontalCenter: parent.horizontalCenter
            width: 230 * view.unit; height: 36 * view.unit; radius: height / 2
            color: "#35ffffff"; border.color: password.activeFocus ? "#b0ffffff" : "#65ffffff"; border.width: 1
            TextField {
                id: password
                focus: true
                objectName: "password"
                anchors.fill: parent; anchors.rightMargin: 35 * view.unit
                leftPadding: 13 * view.unit; rightPadding: 2 * view.unit
                font.family: "Interlude Variable"; font.pixelSize: 14 * view.unit
                color: "white"; placeholderTextColor: "#e5e5e5"
                placeholderText: view.busy ? "Please wait…" : view.prompt
                echoMode: view.echoResponse || view.passwordVisible ? TextInput.Normal : TextInput.Password
                passwordCharacter: "●"; selectByMouse: true
                enabled: !view.busy; background: Item {}
                onAccepted: view.submit()
                Accessible.name: view.echoResponse ? view.prompt : "Password"
                Keys.onEscapePressed: view.clearResponse()
                Component.onCompleted: forceActiveFocus()
            }
            AuthAction {
                anchors.right: parent.right; anchors.verticalCenter: parent.verticalCenter
                anchors.rightMargin: 5 * view.unit
                width: 26 * view.unit; height: width
                enabled: !view.busy && password.text.length > 0
                text: "→"; font.pixelSize: 19 * view.unit
                contentItem: Text { text: parent.text; color: "white"; horizontalAlignment: Text.AlignHCenter; verticalAlignment: Text.AlignVCenter; font: parent.font }
                onClicked: view.submit()
                Accessible.name: "Continue"
            }
        }
        CheckBox {
            id: visibilityToggle
            objectName: "passwordVisibility"
            anchors.horizontalCenter: parent.horizontalCenter
            visible: !view.echoResponse
            enabled: !view.busy
            checked: false
            focusPolicy: Qt.StrongFocus
            text: "Show password"
            indicator: Rectangle {
                implicitWidth: 15 * view.unit; implicitHeight: implicitWidth
                x: visibilityToggle.leftPadding; y: (visibilityToggle.height - height) / 2
                radius: 4 * view.unit
                color: visibilityToggle.checked ? "#eeeeee" : "#25ffffff"
                border.color: visibilityToggle.activeFocus ? "white" : "#90ffffff"
                border.width: visibilityToggle.activeFocus ? 2 : 1
                Text {
                    anchors.centerIn: parent; text: visibilityToggle.checked ? "✓" : ""
                    color: "#263949"; font.pixelSize: 12 * view.unit
                }
            }
            contentItem: Text { text: visibilityToggle.text; color: "white"; font: visibilityToggle.font; verticalAlignment: Text.AlignVCenter; leftPadding: visibilityToggle.indicator.width + visibilityToggle.spacing }
            font.family: "Interlude Variable"; font.pixelSize: 12 * view.unit
            Accessible.name: "Show password"
        }
        Text {
            anchors.horizontalCenter: parent.horizontalCenter
            width: parent.width; horizontalAlignment: Text.AlignHCenter; wrapMode: Text.WordWrap
            objectName: "authenticationError"
            textFormat: Text.PlainText
            text: view.errorMessage; color: "#fff1e9"
            font.family: "Interlude Variable"; font.pixelSize: 13 * view.unit
        }
    }
    Popup {
        id: powerPopup
        x: view.width - width - 12 * view.unit
        y: 48 * view.unit
        width: 210 * view.unit; padding: 6 * view.unit
        modal: false; focus: true
        closePolicy: Popup.CloseOnEscape | Popup.CloseOnPressOutside
        background: Rectangle {
            radius: 12 * view.unit; color: "#ed28313b"
            border.color: "#45ffffff"; border.width: 1
        }
        contentItem: Column {
            spacing: 2 * view.unit
            Repeater {
                model: [{name: "Sleep", action: "suspend"}, {name: "Restart", action: "reboot"}, {name: "Shut Down", action: "poweroff"}]
                Button {
                    required property var modelData
                    width: parent.width; height: 34 * view.unit
                    text: modelData.name
                    Accessible.name: text
                    contentItem: Text {
                        text: parent.text; color: "#f5f7fa"
                        font.family: "Interlude Variable"; font.pixelSize: Math.round(14 * view.unit)
                        verticalAlignment: Text.AlignVCenter; leftPadding: 10 * view.unit
                    }
                    background: Rectangle {
                        radius: 7 * view.unit
                        color: parent.hovered || parent.activeFocus ? "#467eabce" : "transparent"
                    }
                    onClicked: { view.clearResponse(); powerPopup.close(); view.powerRequested(modelData.action); }
                }
            }
        }
        onClosed: password.forceActiveFocus()
    }
}
