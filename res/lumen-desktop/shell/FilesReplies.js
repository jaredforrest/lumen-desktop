.pragma library
.import "FilesHistoryModel.js" as HistoryModel

function preferences(root, data) {
    root.restoringPresentation = true;
    const p = data.preferences || {};
    root.viewMode = p.view || "grid";
    root.sort = p.sort || "name";
    root.descending = !!p.descending;
    root.hidden = !!p.hidden;
    root.foldersFirst = p.foldersFirst !== false;
    root.groupBy = p.groupBy || "none";
    root.favorites = p.favorites === undefined ? null : p.favorites;
    root.sidebarWidth = Number.isInteger(p.sidebarWidth) ? Math.max(120, Math.min(360, p.sidebarWidth)) : 190;
    root.previewWidth = Number.isInteger(p.previewWidth) ? Math.max(160, Math.min(600, p.previewWidth)) : 240;
    root.columnWidths = Array.isArray(p.columnWidths) && p.columnWidths.length <= 16 ? p.columnWidths.map(value => Number.isInteger(value) ? Math.max(160, Math.min(600, value)) : 240) : [];
    root.collapsedSidebarGroups = Array.isArray(p.collapsedSidebarGroups) ? p.collapsedSidebarGroups.filter(group => ["favourites", "locations"].includes(group)) : [];
    root.preferencesLoaded = true;
    root.restoringPresentation = false;
    root.refresh();
}

function column(root, data) {
    if (data.id in root.columnRequests) {
        const columns = root.columns.slice();
        const i = root.columnRequests[data.id];
        columns[i] = Object.assign({}, columns[i], {
            rows: data.rows || [],
            error: data.error || "",
            loaded: true
        });
        root.columns = columns;
    }
}

function applications(root, data) {
    if (data.id !== root.applicationRequestId) {
        if (data.capability)
            root.send("retire-actions", {
                capabilities: [data.capability]
            });
        return;
    }
    root.applicationRequestId = 0;
    if (data.error)
        root.error = data.error;
    else
        root.applicationsReady(data.applications, root.applicationRequestPath, {
            capability: data.capability,
            session: data.generation,
            choice: data.choice,
            facts: root.applicationRequestFacts.slice()
        });
}

function failure(root, data) {
    root.committedListingId = 0;
    root.error = data.error;
    if (data.action === "list") {
        const saved = (root.history[root.historyIndex] || {}).presentation;
        if (saved && root.rowsPath === root.path) {
            root.query = saved.query;
            root.historyReady(saved);
            root.selectedPath("@history");
        }
    }
}

function listing(root, data) {
    const sameFolder = root.path === data.path;
    root.path = data.path;
    root.rowsPath = data.path;
    root.parentPath = data.parent;
    root.rows = data.rows;
    root.breadcrumbs = data.breadcrumbs;
    root.writable = data.writable;
    root.loadColumns();
    root.warning = data.limited ? "Showing up to 5,000 matches. Narrow the folder filter." : data.unreadable ? "Some items could not be read." : "";
    const committed = HistoryModel.commit(root.history, root.historyIndex, data.path, root.requestedHistory, root.requestSession + "-" + data.id);
    root.history = committed.history;
    root.historyIndex = committed.index;
    const saved = (root.history[root.historyIndex] || {}).presentation;
    root.historyReady(saved || null);
    root.selectedPath(root.nextSelection || (saved ? "@history" : sameFolder ? "@preserve" : ""));
    root.nextSelection = "";
    if (root.pendingRefresh) {
        root.pendingRefresh = false;
        Qt.callLater(root.refresh);
    }
    root.committedListingComplete = !data.limited && !data.unreadable;
    root.committedListingId = data.id === root.currentId && root.rowsPath === root.path ? data.id : 0;
}

function accept(root, data, watchRefresh) {
    if (data.action === "info") {
        root.informationReady(data.info || {
            error: data.error
        });
        return;
    }
    if (["rename-preview", "rename-confirm", "rename-cancel"].includes(data.action)) {
        root.batchRenameReady(data);
        if (data.action === "rename-confirm")
            root.refresh();
        return;
    }
    if (data.action === "preferences")
        return preferences(root, data);
    if (data.action === "save-preferences")
        return;
    if (data.action === "column-list")
        return column(root, data);
    if (data.event === "changed") {
        watchRefresh.restart();
        return;
    }
    if (data.jobs) {
        root.acceptJobs(data);
        return;
    }
    if (data.action === "volumes") {
        root.volumes = data.volumes || [];
        return;
    }
    if (data.action === "applications")
        return applications(root, data);
    finishRequest(root, data);
}

function finishRequest(root, data) {
    if (data.id !== root.currentId) {
        if (data.action !== "list" && data.error)
            root.error = data.error;
        return;
    }
    root.busy = false;
    if (data.error)
        return failure(root, data);
    if (data.action === "list")
        return listing(root, data);
    root.nextSelection = data.selected || "";
    root.refresh();
}
