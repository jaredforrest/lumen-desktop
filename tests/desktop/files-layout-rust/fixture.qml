import QtQuick
import Quickshell
import Quickshell.Io
import "assets/shell" as D
import "assets/shell/FilesTabModel.js" as Tabs
import "assets/shell/FileLayoutModel.js" as Layout
ShellRoot {
 id:fixture
 property var paths:__PATHS__
 QtObject {id:exported;property var state:({appName:"",title:"",windowId:0})}
 QtObject {id:stub;property int focusEpoch:0;property var windows:[];property var exportedMenu:exported;
     function activeFiles(window){}function focusWindow(window){}}
 D.FilesState {id:service;persistViewPreferences:false;path:fixture.paths.First;viewMode:"list";
     favorites:[{name:"First",path:fixture.paths.First},{name:"Second",path:fixture.paths.Second},
         {name:"Third",path:fixture.paths.Third}]}
 D.FilesWindow {id:files;shell:stub;service:service;visible:true}
 Component.onCompleted:{files.tabs=["First","Second","Third"].map((name,index)=>{
             const tab=Tabs.create(name.toLowerCase(),paths[name]);
             tab.history=index===0?[paths.First]:[paths.First,paths[name]];tab.historyIndex=index===0?0:1;
             tab.selectedPaths=[paths[name]+"/selected.txt"];tab.selectedPath=tab.selectedPaths[0];tab.viewMode="list";
             return tab;});service.history=files.tabs[0].history.slice();service.historyIndex=0;
     service.navigate(paths.First,0);}
 function checkWidths(errors, count, scale, available, requested) {
  const limits = Layout.previewLimits(available, scale);
  const actual = Layout.previewWidth(requested, available, scale);
  const column = Layout.columnWidth(requested, available, scale);
  if (limits.enabled) {
   if (!(actual >= limits.minimum && actual + limits.leadingMinimum + 8 <= available && actual <= 600))
    errors.push("preview:" + count);
  } else if (actual !== 0) {
   errors.push("hidden:" + count);
  }
  const minimum = Math.ceil(200 * scale);
  if (!(column >= minimum && column <= Math.max(minimum, Math.min(600, available))))
   errors.push("column:" + count);
 }

 function checkRestoration(errors) {
  if (Layout.previewWidth(500, 1000, 1) !== 500 ||
      Layout.previewWidth(500, 420, 1) >= 500 ||
      Layout.previewWidth(500, 1000, 1) !== 500 ||
      Layout.previewWidth(240, 300, 1.5) !== 0 ||
      Layout.columnWidth(500, 1000, 1.5) !== 500)
   errors.push("restoration");
  for (const width of [480, 600, 720, 900, 1280]) {
   for (const saved of [120, 190, 280, 360]) {
    if (width - Layout.sidebarWidth(saved, width) < 300)
     errors.push("sidebar:" + width + ":" + saved);
   }
  }
 }
 function find(name,item){if(item.objectName===name)return item;
     for(const child of item.children || []){const found=find(name,child);if(found)return found;}return null;}
 IpcHandler {target:"filesAudit"
  function state():string {return JSON.stringify({ready:service.ready && !service.busy && service.rows.length>0,
              tabs:files.tabs,activeId:files.activeTabId,path:service.path,history:service.history,
              historyIndex:service.historyIndex,selection:files.selectedPaths,sidebarWidth:files.sidebarWidth,
              savedWidth:service.sidebarWidth,collapsed:service.collapsedSidebarGroups,width:files.width,
              resizeFocus:fixture.find("files-sidebar-resize",files.contentItem).activeFocus,
              resizeFacts:fixture.find("files-sidebar-resize",files.contentItem).children.filter(item=>
              item.pressed!==undefined).map(item=>({pressed:item.pressed,cancelled:item.gestureCancelled})),
              focused:files.contentItem.Window.window && files.contentItem.Window.window.activeFocusItem?
              files.contentItem.Window.window.activeFocusItem.objectName:""});}
  function select():void {files.choose(0,0);files.saveTab();}
  function splitState():string {const view=fixture.find("files-column-view",files.contentItem);
      return JSON.stringify({ready:service.ready && !service.busy && service.rows.length>0,
              previewOpen:files.previewOpen,previewVisible:files.previewVisible,previewWidth:files.previewWidth,
              preferredPreview:service.previewWidth,previewMessage:files.previewMessage,
              preferredColumns:service.columnWidths,columnsLoaded:service.columns.length>1 &&
              service.columns.every(column=>column.loaded!==false),columnX:view?view.contentX:0,
              columnWidth:view?view.width:0,scale:D.Theme.textScale});}
  function layoutCases(): string {
   const errors = [];
   let count = 0;
   for (const scale of [1, 1.15, 1.3, 1.5]) {
    for (const available of [0, 180, 300, 420, 600, 1000]) {
     for (const requested of [-2, 160, 240, 600, 900, undefined]) {
      count++;
      fixture.checkWidths(errors, count, scale, available, requested);
     }
    }
   }
   fixture.checkRestoration(errors);
   return JSON.stringify({count: count, errors: errors});
  }
  function tabCases():string {const errors=[];const first=Tabs.create("first","/first"),
      second=Tabs.create("second","/second"),third=Tabs.create("third","/third");
      const history=["/one","/first"],selected=["/first/document.txt"];
      const saved=Tabs.save([first,second,third],"first",{id:"cannot-replace",path:"/first",history:history,
              historyIndex:1,selectedPaths:selected,selectedPath:selected[0],query:"document",viewMode:"list"});
      history.push("/mutated");selected.length=0;
      if(saved[0].id!=="first" || JSON.stringify(saved[0].history)!==JSON.stringify(["/one","/first"]) ||
              JSON.stringify(saved[0].selectedPaths)!==JSON.stringify(["/first/document.txt"]))errors.push("snapshot");
      const moved=Tabs.reorder(saved,"first",2);
      if(JSON.stringify(moved.map(t=>t.id))!==JSON.stringify(["second","third","first"]) ||
              JSON.stringify(moved[2])!==JSON.stringify(saved[0]) ||
              JSON.stringify(saved.map(t=>t.id))!==JSON.stringify(["first","second","third"]))errors.push("reorder");
      for(const target of [-1,3,1.5,"2"])if(Tabs.reorder(saved,"first",target)!==saved)errors.push("invalid-target");
      if(Tabs.reorder(saved,"missing",1)!==saved)errors.push("missing-target");
      const inactive=Tabs.remove(moved,"second","first");
      if(inactive.activeId!=="first" || JSON.stringify(inactive.tabs.map(t=>t.id))!==JSON.stringify(["third",
              "first"]))errors.push("close-inactive");
      if(Tabs.remove(saved,"second","second").activeId!=="third" || Tabs.remove(saved,"third",
              "third").activeId!=="second" || Tabs.remove([first],"first","first").activeId!=="" || Tabs.remove(saved,
              "missing","first").removed!==false)errors.push("close-active");return JSON.stringify({errors:errors});}
  function splitSetup(view:string,preview:bool):void {service.viewMode=view;files.previewOpen=preview;}
  function columnStart():void {const view=fixture.find("files-column-view",files.contentItem);view.contentX=0;}
  function columnOffset(value:real):void {const view=fixture.find("files-column-view",files.contentItem);
      view.contentX=view.clampOffset(value);}
  function scale(value:real):void {D.Theme.preferences={textScale:value,reduceMotion:true};}
  function geometry(name:string):string {const item=fixture.find(name,files.contentItem);if(!item)return "null";
      const at=item.mapToItem(files.contentItem,0,0);
      return JSON.stringify({x:at.x,y:at.y,width:item.width,height:item.height});}
 }
}
