import QtQuick
import Quickshell

QtObject {
    required property var desktop
    function status(): string {
        return JSON.stringify({
            loadedApplications: [desktop.remoteDesktopWindow.item ? "Remote Desktop" : "",
                desktop.helpWindow.item ? "Help" : "", desktop.quickLook.item ? "Quick Look" : "",
                desktop.textTools.item ? "Text Tools" : "", desktop.overview.item ? "Overview" : "",
                desktop.calendarWindow.item ? "Calendar" : "", desktop.settingsWindow.item ? "Settings" : "",
                desktop.primaryFiles.item ? "Files" : ""].filter(Boolean),
            screens: Quickshell.screens.map(s => ({
                        name: s.name,
                        width: s.width,
                        height: s.height
                    })),
            active: desktop.activeName,
            referenceDock: desktop.referenceDock.map(e => ({
                        key: e.key,
                        center: e.center,
                        assigned: !!e.entry || !!e.action
                    })),
            apps: desktop.dockApps.map(e => ({
                        id: e.id,
                        name: e.name,
                        icon: e.icon,
                        windows: desktop.windowsFor(e).length,
                        running: desktop.runningFor(e)
                    })),
            runningApplications: desktop.runningApplications,
            windows: desktop.windows.map(w => ({
                        appId: w.appId,
                        title: w.title,
                        active: w.activated
                    })),
            volume: desktop.volume
        });
    }
    function controlsStatus(): string {
        return JSON.stringify({
            audio: {
                available: desktop.audioState.available,
                level: desktop.audioState.level,
                muted: desktop.audioState.muted,
                outputs: desktop.audioState.outputs.map(n => n.description)
            },
            wifiAvailable: desktop.systemState.wifi.available,
            focus: {
                available: desktop.notifications.available,
                enabled: desktop.notifications.dnd
            }
        });
    }
    function desktopWidgetStatus(): string {
        return JSON.stringify({
            preferences: desktop.widgetState.preferences,
            error: desktop.widgetState.error,
            outputs: Object.values(desktop.widgetSurfaces).map(w => ({
                        name: w.outputName,
                        visible: w.visible,
                        widgetWidth: w.widgetWidth,
                        widgetHeight: w.widgetHeight,
                        monochrome: w.monochrome
                    }))
        });
    }
    function notificationStatus(): string {
        return JSON.stringify({
            available: desktop.notifications.available,
            dnd: desktop.notifications.dnd,
            count: desktop.notifications.history.length,
            banners: desktop.notifications.banners.length,
            unread: desktop.notifications.unread,
            output: desktop.notifications.bannerOutput
        });
    }
    function searchStatus(): string {
        return JSON.stringify({
            available: desktop.search.available,
            indexed: desktop.search.indexed,
            scanning: desktop.search.scanning,
            searching: desktop.search.searching,
            error: desktop.search.error,
            views: Object.values(desktop.bars).filter(b => b && b.menu === "Launcher").map(b => b.launcherStatus())
        });
    }
    function textToolsStatus(): string {
        if (!desktop.textTools.get())
            return JSON.stringify({
                error: "The window could not be opened."
            });
        return JSON.stringify({
            visible: desktop.textToolsWindow.visible,
            error: desktop.textToolsWindow.error,
            page: desktop.textToolsWindow.page,
            snippets: desktop.textToolsWindow.snippets.length
        });
    }
    function folderStackStatus(): string {
        return JSON.stringify({
            visible: desktop.downloadsStack.item?.visible ?? false,
            count: desktop.downloadsStack.item?.rows.length ?? 0,
            error: desktop.downloadsStack.item?.error ?? ""
        });
    }
    function windowGroupStatus(): string {
        return JSON.stringify({
            state: desktop.windowGroupState.state,
            surfaces: Object.values(desktop.groupSurfaces).map(s => ({
                        output: s.outputName,
                        visible: s.visible,
                        revealed: s.revealed,
                        keyboard: s.keyboardMode,
                        rows: s.rows,
                        capture: s.capture,
                        selected: s.selected,
                        commits: s.commits,
                        error: s.error
                    }))
        });
    }
    function quickLookStatus(): string {
        if (!desktop.quickLook.get())
            return JSON.stringify({
                error: "The window could not be opened."
            });
        return JSON.stringify({
            visible: desktop.quickLookWindow.visible,
            type: desktop.quickLookWindow.result.type || "",
            playing: desktop.quickLookWindow.preview.playing,
            position: desktop.quickLookWindow.preview.position,
            playbackError: desktop.quickLookWindow.preview.playbackError,
            page: desktop.quickLookWindow.result.page || 1,
            pages: desktop.quickLookWindow.result.pages || 1,
            error: desktop.quickLookWindow.result.error || ""
        });
    }
    function overviewStatus(): string {
        if (!desktop.overview.get())
            return JSON.stringify({
                error: "The window could not be opened."
            });
        return JSON.stringify({
            visible: desktop.overviewWindow.visible,
            count: desktop.overviewWindow.matches.length,
            workspaces: desktop.overviewWindow.workspaces.length,
            error: desktop.overviewWindow.error
        });
    }
    function filesStatus(): string {
        if (!desktop.ensureFilesWindow())
            return JSON.stringify({
                error: "Files could not be opened."
            });
        return JSON.stringify({
            visible: desktop.filesWindow.visible,
            path: desktop.filesState.path,
            busy: desktop.filesState.busy,
            error: desktop.filesState.error,
            count: desktop.filesState.rows.length,
            selected: desktop.filesWindow.current ? desktop.filesWindow.current.name : "",
            preview: desktop.filesState.preview.type || "",
            list: desktop.filesWindow.listMode,
            view: desktop.filesState.viewMode,
            columns: desktop.filesState.columns.length,
            selection: desktop.filesWindow.selectedPaths,
            tabs: desktop.filesWindow.tabs.length,
            jobs: desktop.filesState.jobs,
            working: desktop.filesState.working,
            dragging: desktop.filesWindow.dragging,
            contextMenu: desktop.filesWindow.contextMenuOpen,
            contextMenuRect: desktop.filesWindow.contextMenuRect,
            windowCount: 1 + desktop.filesInstances.length
        });
    }
    function settingsStatus(): string {
        const window = desktop.settingsWindow.get();
        if (!window)
            return JSON.stringify({
                error: "Settings could not be opened."
            });
        return JSON.stringify({
            visible: window.visible,
            page: window.page,
            controlId: window.controlId,
            controlFocused: !!window.revealedControl && window.revealedControl.activeFocus,
            available: desktop.settingsState.available,
            busy: desktop.settingsState.busy,
            error: desktop.settingsState.error,
            preferences: desktop.settingsState.preferences
        });
    }
}
