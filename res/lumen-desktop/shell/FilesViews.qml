import QtQuick
import QtQuick.Controls
import QtQuick.Window
import Quickshell
import "FileLinks.js" as FileLinks
Item {
    required property var hostWindow
    required property var notices
    required property var dropTarget
    required property var ghost
    readonly property alias listItem: list
    readonly property alias gridItem: grid
    readonly property alias galleryStripItem: galleryStrip
    readonly property alias columnViewItem: columnView
        id:files;x:files.hostWindow.sidebarWidth+10;y:files.notices.visible?files.notices.y+files.notices.height+8:105+
            files.hostWindow.tabHeight
        width:parent.width-x-(files.hostWindow.previewVisible?22+files.hostWindow.previewWidth:10)
        height:parent.height-y-64-(files.hostWindow.footerHeight-20)-(Theme.textRole("body")-13)-
            (files.hostWindow.service.currentJob?40:0)
        enabled:!files.hostWindow.service.busy
        Row {
            id:headings;visible:files.hostWindow.listMode;
            width:Math.max(0,parent.width-files.hostWindow.selectionGutter-(listScrollBar.visible?listScrollBar.width:
                0));height:Math.max(26,Theme.textRole("body")+12)
            Repeater {
                model:files.hostWindow.compactMetadata?[{key:"name",label:"Name",fraction:1}]:[{key:"name",label:"Name",
                    fraction:0.55},{key:"modified",label:"Modified",fraction:0.27},{key:"size",label:"Size",
                    fraction:0.18}]
                ControlRow {required property var modelData;width:headings.width*modelData.fraction;height:Math.max(26,
                    implicitHeight);topPadding:3;bottomPadding:3;
                    text:modelData.label+(files.hostWindow.service.sort===modelData.key?
                    (files.hostWindow.service.descending?" ↓":" ↑"):"");contentItem:PanelLabel {text:parent.text;
                    elide:Text.ElideRight;verticalAlignment:Text.AlignVCenter}onClicked:files.hostWindow.sortBy(
                    modelData.key)}
            }
        }
        ListView {
            section.property:files.hostWindow.service.groupBy==="kind"?"modelData.group":""
            section.delegate:PanelLabel {required property string section;width:list.width;height:30;text:section;
                font.weight:Font.DemiBold;topPadding:8;leftPadding:8}
            id:list;objectName:"files-list-view";visible:files.hostWindow.listMode;anchors.top:headings.bottom;
            anchors.bottom:parent.bottom;width:parent.width;clip:true;model:files.hostWindow.service.rows
            ScrollBar.vertical:DesktopScrollBar {id:listScrollBar}
            delegate:Rectangle {
                required property var modelData;required property int index
                width:Math.max(0,list.width-files.hostWindow.selectionGutter-(listScrollBar.visible?listScrollBar.width:
                    0));height:files.hostWindow.labelRowHeight;radius:5;color:files.hostWindow.isSelected(index)?
                    files.hostWindow.selectionFill:index%2?Theme.colors.background:"transparent"
                Rectangle {visible:files.hostWindow.isSelected(index) && files.hostWindow.isSelected(index-1);
                    width:parent.width;height:6;color:files.hostWindow.selectionFill}
                Rectangle {visible:files.hostWindow.isSelected(index) && files.hostWindow.isSelected(index+1);
                    y:parent.height-height;width:parent.width;height:6;color:files.hostWindow.selectionFill}
                FileIcon {x:8;anchors.verticalCenter:parent.verticalCenter;entry:modelData;width:18;height:18}
                PanelLabel {x:34;anchors.verticalCenter:parent.verticalCenter;
                    width:parent.width*(files.hostWindow.compactMetadata?1:.55)-40;
                    text:FileLinks.markedLabel(modelData);textFormat:Text.PlainText;
                    color:files.hostWindow.isSelected(index)?files.hostWindow.selectionText:Theme.colors.text;
                    font.pixelSize:Theme.textRole("label")}
                PanelLabel {visible:!files.hostWindow.compactMetadata;x:parent.width*.55+8;
                    anchors.verticalCenter:parent.verticalCenter;width:parent.width*.27-10;
                    text:Qt.formatDateTime(new Date(modelData.mtime*1000),"dd MMM yyyy");
                    font.pixelSize:Theme.textRole("metadata");color:files.hostWindow.isSelected(index)?
                    files.hostWindow.selectionText:Theme.colors.muted}
                PanelLabel {visible:!files.hostWindow.compactMetadata;x:parent.width*.82+8;
                    anchors.verticalCenter:parent.verticalCenter;width:parent.width*.18-12;
                    text:files.hostWindow.sizeText(modelData);font.pixelSize:Theme.textRole("metadata");
                    color:files.hostWindow.isSelected(index)?files.hostWindow.selectionText:Theme.colors.muted}
                FolderDropTarget {anchors.fill:parent;enabled:modelData.directory &&
                    files.hostWindow.service.path!=="trash:";folder:modelData.path;coordinator:files.dropTarget}
                MouseArea {anchors.fill:parent;acceptedButtons:Qt.LeftButton|Qt.RightButton;drag.target:files.ghost
                    onPressed:event=>{if(event.button===Qt.LeftButton && !event.modifiers &&
                        !files.hostWindow.isSelected(index))files.hostWindow.choose(index,event.modifiers);}
                    onPositionChanged:if(drag.active && !files.hostWindow.dragging){files.hostWindow.dragUris=
                        files.hostWindow.selectedUris();Qt.callLater(files.hostWindow.beginDrag);}
                    onClicked:event=>{if(event.button!==Qt.RightButton || !files.hostWindow.isSelected(
                        index))files.hostWindow.choose(index,event.modifiers);
                        if(event.button===Qt.RightButton){const point=mapToItem(files.parent,event.x,event.y);
                        files.hostWindow.openActionsAt(point.x,point.y);}} onDoubleClicked:files.hostWindow.openCurrent(
                        )}
                Accessible.name:FileLinks.accessible(modelData);Accessible.role:Accessible.ListItem;
                Accessible.selected:files.hostWindow.isSelected(index);Accessible.onPressAction:files.hostWindow.choose(
                    index,0)
            }
        }
        GridView {
            id:grid;objectName:"files-grid-view";visible:files.hostWindow.service.viewMode==="grid";anchors.fill:parent;
            cellWidth:108+(Theme.textRole("label")-12)*4;cellHeight:108+(Theme.textRole("label")-12)*3;clip:true;
            model:files.hostWindow.service.rows
            ScrollBar.vertical:DesktopScrollBar {id:gridScrollBar}
            delegate:Item {
                required property var modelData;required property int index
                width:Math.max(1,grid.cellWidth-files.hostWindow.selectionGutter-(gridScrollBar.visible?
                    gridScrollBar.width:0));height:grid.cellHeight
                Accessible.name:FileLinks.accessible(modelData);Accessible.role:Accessible.ListItem;
                Accessible.selected:files.hostWindow.isSelected(index);Accessible.onPressAction:files.hostWindow.choose(
                    index,0)
                Rectangle {x:(parent.width-gridArtwork.visualWidth)/2-5;y:gridArtwork.y+(gridArtwork.height-
                    gridArtwork.visualHeight)/2-4;width:gridArtwork.visualWidth+10;height:gridArtwork.visualHeight+8;
                    radius:8;color:files.hostWindow.isSelected(index)?Theme.selection:"transparent"}
                FileIcon {id:gridArtwork;entry:modelData;x:(parent.width-width)/2;y:8;width:60;height:54}
                PanelLabel {visible:modelData.link;x:22;y:45;text:FileLinks.badge(modelData);font.pixelSize:16}
                Rectangle {x:3;y:70;width:parent.width-6;height:30+(Theme.textRole("label")-12)*3;radius:4;
                    color:files.hostWindow.isSelected(index)?files.hostWindow.selectionFill:"transparent"}
                PanelLabel {x:5;y:70;width:parent.width-10;height:30+(Theme.textRole("label")-12)*3;
                    text:FileLinks.label(modelData);textFormat:Text.PlainText;horizontalAlignment:Text.AlignHCenter;
                    verticalAlignment:Text.AlignVCenter;wrapMode:Text.Wrap;maximumLineCount:2;
                    font.pixelSize:Theme.textRole("label");color:files.hostWindow.isSelected(index)?
                    files.hostWindow.selectionText:Theme.colors.text}
                FolderDropTarget {anchors.fill:parent;enabled:modelData.directory &&
                    files.hostWindow.service.path!=="trash:";folder:modelData.path;coordinator:files.dropTarget}
                MouseArea {anchors.fill:parent;acceptedButtons:Qt.LeftButton|Qt.RightButton;drag.target:files.ghost
                    onPressed:event=>{if(event.button===Qt.LeftButton && !event.modifiers &&
                        !files.hostWindow.isSelected(index))files.hostWindow.choose(index,event.modifiers);}
                    onPositionChanged:if(drag.active && !files.hostWindow.dragging){files.hostWindow.dragUris=
                        files.hostWindow.selectedUris();Qt.callLater(files.hostWindow.beginDrag);}
                    onClicked:event=>{if(event.button!==Qt.RightButton || !files.hostWindow.isSelected(
                        index))files.hostWindow.choose(index,event.modifiers);
                        if(event.button===Qt.RightButton){const point=mapToItem(files.parent,event.x,event.y);
                        files.hostWindow.openActionsAt(point.x,point.y);}} onDoubleClicked:files.hostWindow.openCurrent(
                        )}
            }
        }
        FilesBandSelection {objectName:"files-list-band-selection";parent:list;anchors.fill:parent;view:list;
            rows:files.hostWindow.service.rows;selectedPaths:files.hostWindow.selectedPaths;
            currentIndex:files.hostWindow.selected;anchorIndex:files.hostWindow.selectionAnchor;
            contextKey:files.hostWindow.bandContext;permitted:files.hostWindow.bandPermitted && list.visible;
            rightInset:listScrollBar.visible?listScrollBar.width:0;onBegan:files.hostWindow.cancelPendingPresentation();
            onPreviewed:paths=>files.hostWindow.bandPreviewPaths=paths;onCommitted:value=>files.hostWindow.commitBand(
            value);onCanceled:reason=>files.hostWindow.cancelBand(reason)}
        FilesBandSelection {objectName:"files-grid-band-selection";parent:grid;anchors.fill:parent;view:grid;
            rows:files.hostWindow.service.rows;selectedPaths:files.hostWindow.selectedPaths;
            currentIndex:files.hostWindow.selected;anchorIndex:files.hostWindow.selectionAnchor;
            contextKey:files.hostWindow.bandContext;permitted:files.hostWindow.bandPermitted && grid.visible;
            rightInset:gridScrollBar.visible?gridScrollBar.width:0;onBegan:files.hostWindow.cancelPendingPresentation();
            onPreviewed:paths=>files.hostWindow.bandPreviewPaths=paths;onCommitted:value=>files.hostWindow.commitBand(
            value);onCanceled:reason=>files.hostWindow.cancelBand(reason)}
        ColumnView {id:columnView;onDragRequested:row=>files.hostWindow.dragRow(row);objectName:"files-column-view";
            preferredWidths:files.hostWindow.service.columnWidths || [];onWidthCommitted:(index,value)=>{const widths=
            (files.hostWindow.service.columnWidths || []).slice();while(widths.length<=index)widths.push(240);
            widths[index]=value;files.hostWindow.service.columnWidths=widths;};
            selectedPaths:files.hostWindow.bandPreviewPaths===null?files.hostWindow.selectedPaths:
            files.hostWindow.bandPreviewPaths;bandBasePaths:files.hostWindow.selectedPaths;
            bandRows:files.hostWindow.service.rows;bandPermitted:files.hostWindow.bandPermitted;
            bandContext:files.hostWindow.bandContext;bandCurrent:files.hostWindow.selected;
            bandAnchor:files.hostWindow.selectionAnchor;selectionFolder:files.hostWindow.service.path;
            onBandBegan:files.hostWindow.cancelPendingPresentation();
            onBandPreviewed:paths=>files.hostWindow.bandPreviewPaths=paths;
            onBandCommitted:value=>files.hostWindow.commitBand(value);
            onBandCanceled:reason=>files.hostWindow.cancelBand(reason);
            onSnapshotRestored:{if(files.hostWindow.restoringPresentationState){
            files.hostWindow.restoringPresentationState=false;files.hostWindow.saveTab();
            }}selectionActive:files.hostWindow.selectionActive;dropCoordinator:files.dropTarget;
            visible:files.hostWindow.columnsMode;anchors.fill:parent;columns:files.hostWindow.service.columns;
            currentPath:files.hostWindow.current?files.hostWindow.current.path:"";
            onChosen:(path,directory)=>{if(directory)files.hostWindow.navigate(path);
            else {const index=files.hostWindow.service.rows.findIndex(r=>r.path===path);
            if(index>=0)files.hostWindow.choose(index,0);else {files.hostWindow.service.nextSelection=path;
            files.hostWindow.navigate(path.slice(0,path.lastIndexOf("/")) || "/");}}}}
        Item {visible:files.hostWindow.galleryMode;anchors.fill:parent
            FilePreview {resourceRetirement:files.hostWindow.service.previewResourceRetirement;x:12;y:0;
                width:parent.width-24;height:Math.max(60,parent.height-118);
                result:files.hostWindow.current?files.hostWindow.service.preview:{text:"Select an item"};
                active:files.hostWindow.visible && files.hostWindow.galleryMode;
                loading:files.hostWindow.service.previewBusy;
                onPageRequested:number=>files.hostWindow.service.requestPreview(files.hostWindow.current.path,number)}
            ListView {id:galleryStrip;objectName:"files-gallery-view";anchors.bottom:parent.bottom;width:parent.width;
                height:104+(Theme.textRole("metadata")-11)*3;orientation:ListView.Horizontal;clip:true;spacing:5;
                model:files.hostWindow.service.rows;ScrollBar.horizontal:DesktopScrollBar {id:galleryScrollBar}
                delegate:AbstractButton {required property var modelData;required property int index;width:92;
                    height:Math.max(1,galleryStrip.height-files.hostWindow.selectionGutter-(galleryScrollBar.visible?
                    galleryScrollBar.height:0));
                    FolderDropTarget {anchors.fill:parent;enabled:modelData.directory &&
                        files.hostWindow.service.path!=="trash:";folder:modelData.path;coordinator:files.dropTarget}
                    DragHandler {target:null;acceptedButtons:Qt.LeftButton;
                        onActiveChanged:if(active)files.hostWindow.dragRow(modelData)}
Accessible.name:FileLinks.accessible(modelData);Accessible.selected:files.hostWindow.isSelected(index);
onClicked:files.hostWindow.choose(index,0);onDoubleClicked:files.hostWindow.openCurrent()
                    background:Rectangle {radius:7;color:files.hostWindow.isSelected(index)?Theme.selection:
                        parent.hovered?Theme.colors.hover:"transparent";
                        border.color:parent.activeFocus?Theme.colors.accent:"transparent"}
                    contentItem:Item {
                        FileIcon {entry:modelData;anchors.horizontalCenter:parent.horizontalCenter;y:4;width:72;
                            height:46}
                        PanelLabel {y:52;width:parent.width;height:Math.max(0,parent.height-52);
                            text:FileLinks.markedLabel(modelData);textFormat:Text.PlainText;wrapMode:Text.Wrap;
                            maximumLineCount:2;horizontalAlignment:Text.AlignHCenter;
                            font.pixelSize:Theme.textRole("metadata")}}
                }
            }
        }
        FilesBandSelection {objectName:"files-gallery-band-selection";parent:galleryStrip;anchors.fill:parent;
            view:galleryStrip;rows:files.hostWindow.service.rows;selectedPaths:files.hostWindow.selectedPaths;
            currentIndex:files.hostWindow.selected;anchorIndex:files.hostWindow.selectionAnchor;
            contextKey:files.hostWindow.bandContext;permitted:files.hostWindow.bandPermitted &&
            files.hostWindow.galleryMode;bottomInset:galleryScrollBar.visible?galleryScrollBar.height:0;
            onBegan:files.hostWindow.cancelPendingPresentation();onPreviewed:paths=>files.hostWindow.bandPreviewPaths=
            paths;onCommitted:value=>files.hostWindow.commitBand(value);onCanceled:reason=>files.hostWindow.cancelBand(
            reason)}
        PanelLabel {anchors.centerIn:parent;visible:files.hostWindow.service.rows.length===0;text:files.hostWindow.service.busy?"Loading…":files.hostWindow.service.query?"No matching items":"This folder is empty";color:Theme.colors.muted}
    }
