import QtQuick
import Quickshell

Scope {
    required property var desktop
    required property var modelData
    DeferredWindow {
        id: desktopFiles
        readonly property bool shouldShow: Theme.desktopPreferences.showFiles === true &&
            Quickshell.screens.length > 0 && modelData.name === Quickshell.screens[0].name
        source: Qt.resolvedUrl("DesktopFilesSurface.qml")
        requested: shouldShow
        initialProperties: ({
                screen: Qt.binding(() => modelData),
                outputName: Qt.binding(() => modelData.name),
                shell: desktop,
                showFiles: Qt.binding(() => desktopFiles.shouldShow)
            })
        onFailed: message => desktop.reportApplicationError(message)
    }
    DeferredWindow {
        source: Qt.resolvedUrl("DesktopWidgets.qml")
        requested: desktop.widgets.preferences.desktopVisible
        initialProperties: ({
                screen: Qt.binding(() => modelData),
                outputName: Qt.binding(() => modelData.name),
                shell: desktop
            })
        onFailed: message => desktop.reportApplicationError(message)
    }
    MenuBar {
        id: menuBar
        screen: modelData
        shell: desktop
        clockDate: desktop.currentDate
    }
    Connections {
        target: desktop.statusStarted ? null : menuBar.contentItem.Window.window
        function onFrameSwapped() {
            desktop.startStatus();
        }
    }
    Dock {
        screen: modelData
        shell: desktop
    }
    WindowGroupSelector {
        screen: modelData
        outputName: modelData.name
        shell: desktop
        service: desktop.windowGroupState
    }
    NotificationBanners {
        screen: modelData
        outputName: modelData.name
        outputWidth: modelData.width
        outputHeight: modelData.height
        shell: desktop
    }
    VolumeHud {
        screen: modelData
        outputName: modelData.name
        shell: desktop
    }
}
