.pragma library

function handle(event, root, content) {
    return tabs(event, root) || selection(event, root, content) || fields(event, root, content) || editing(event, root) || views(event, root) || navigation(event, root) || actions(event, root) || movement(event, root, content);
}
function tabs(event, root) {
    const ctrl = event.modifiers & Qt.ControlModifier;
    const shift = event.modifiers & Qt.ShiftModifier;
    if (ctrl && event.key === Qt.Key_W) {
        root.closeTab();
        return true;
    }
    if (ctrl && event.key === Qt.Key_T)
        root.newTab();
    else if (ctrl && !shift && event.key === Qt.Key_N)
        root.shell.newFilesWindow(root.service.path);
    else if (ctrl && event.key === Qt.Key_Tab)
        root.switchTab((root.activeTab + (shift ? -1 : 1) + root.tabs.length) % root.tabs.length);
    else if (ctrl && event.key === Qt.Key_A)
        root.selectAll();
    else
        return false;
    return true;
}
function selection(event, root, content) {
    const ctrl = event.modifiers & Qt.ControlModifier;
    const shift = event.modifiers & Qt.ShiftModifier;
    if ((event.key === Qt.Key_Menu || (shift && event.key === Qt.Key_F10)) && root.current) {
        root.openSelectionActions();
    } else if (ctrl && event.key === Qt.Key_Z)
        root.service.undo();
    else if (ctrl && event.key === Qt.Key_I && root.current)
        root.service.send("info", {
            path: root.current.path
        });
    else if (ctrl && event.key === Qt.Key_K)
        content.networkPopupItem.open();
    else
        return false;
    return true;
}
function fields(event, root, content) {
    const ctrl = event.modifiers & Qt.ControlModifier;
    const shift = event.modifiers & Qt.ShiftModifier;
    if (ctrl && event.key === Qt.Key_L)
        root.dialogFor("goto");
    else if (ctrl && event.key === Qt.Key_F)
        content.filterItem.forceActiveFocus();
    else if (ctrl && shift && event.key === Qt.Key_N)
        root.dialogFor("mkdir");
    else if (ctrl && shift && (event.key === Qt.Key_Period || event.key === Qt.Key_Greater)) {
        root.service.hidden = !root.service.hidden;
        root.service.refresh();
    } else
        return false;
    return true;
}
function editing(event, root) {
    const ctrl = event.modifiers & Qt.ControlModifier;
    if (ctrl && event.key === Qt.Key_C) {
        root.stage("copy");
        return true;
    }
    if (ctrl && event.key === Qt.Key_X)
        root.stage("move");
    else if (ctrl && event.key === Qt.Key_V)
        root.service.paste();
    else if (ctrl && event.key === Qt.Key_1)
        root.service.viewMode = "grid";
    else if (ctrl && event.key === Qt.Key_D)
        root.duplicateSelected();
    else
        return false;
    return true;
}
function views(event, root) {
    const ctrl = event.modifiers & Qt.ControlModifier;
    if (ctrl && event.key === Qt.Key_2)
        root.service.viewMode = "list";
    else if (ctrl && event.key === Qt.Key_3)
        root.service.viewMode = "columns";
    else if (ctrl && event.key === Qt.Key_4)
        root.service.viewMode = "gallery";
    else
        return false;
    return true;
}
function navigation(event, root) {
    const alt = event.modifiers & Qt.AltModifier;
    if (alt && event.key === Qt.Key_Left) {
        root.service.back(-1);
        return true;
    }
    if (alt && event.key === Qt.Key_Right)
        root.service.back(1);
    else if (alt && event.key === Qt.Key_Up)
        root.navigate(root.service.parentPath);
    else if (event.key === Qt.Key_F5)
        root.service.refresh();
    else if (event.key === Qt.Key_F2)
        root.dialogFor("rename");
    else
        return false;
    return true;
}
function actions(event, root) {
    if (event.key === Qt.Key_Delete) {
        root.dialogFor("trash");
        return true;
    }
    if (event.key === Qt.Key_Return || event.key === Qt.Key_Enter)
        root.openCurrent();
    else if (event.key === Qt.Key_Space && root.current)
        root.shell.openQuickLook(root.current.path, root);
    else if (event.key === Qt.Key_Escape) {
        if (root.previewOpen)
            root.previewOpen = false;
        else {
            root.selected = -1;
            root.selectedPaths = [];
        }
    } else
        return false;
    return true;
}
function movement(event, root, content) {
    const shift = event.modifiers & Qt.ShiftModifier;
    if (event.key === Qt.Key_Down)
        root.step((root.listMode || root.galleryMode || root.columnsMode) ? 1 : Math.max(1, Math.floor(content.views.gridItem.width / content.views.gridItem.cellWidth)), shift);
    else if (event.key === Qt.Key_Up)
        root.step((root.listMode || root.galleryMode || root.columnsMode) ? -1 : -Math.max(1, Math.floor(content.views.gridItem.width / content.views.gridItem.cellWidth)), shift);
    else if (event.key === Qt.Key_Right)
        root.step(1, shift);
    else if (event.key === Qt.Key_Left)
        root.step(-1, shift);
    else
        return false;
    return true;
}
