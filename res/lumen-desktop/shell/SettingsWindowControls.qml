import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell

WindowControls {
    required property var controller
    windowName: "System Settings"
    windowActive: parent.Window.window ? parent.Window.window.active : false
    onTriggered: index => {
        const win = parent.Window.window;
        if (index === 0) {
            controller.visible = false;
            return;
        }
        if (!win)
            return;
        if (index === 1) {
            if (Quickshell.env("SWAYSOCK")) {
                controller.minimized = true;
                Quickshell.execDetached(["swaymsg",
                        '[app_id="org.quickshell" title="^System Settings$"] move scratchpad']);
            } else
                win.showMinimized();
            return;
        }
        if (win.visibility === Window.FullScreen)
            win.showNormal();
        else
            win.showFullScreen();
    }
}
