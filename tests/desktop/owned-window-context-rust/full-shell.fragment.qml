
 property var context:root.ownedContext
 property var first:root.primaryFiles.item?.window
 property var firstService:root.primaryFiles.item?.state
 property var second:filesInstances.length?filesInstances[0].window:null
 property var preview:root.quickLookWindow
 property var stub:root
 FloatingWindow {id:other;title:"Unrelated fixture";visible:false;implicitWidth:240;
     implicitHeight:160;Rectangle{id:otherBody;anchors.fill:parent;color:"#405060"}}
 Component.onCompleted:root.openFiles(@FOLDER@);
 function ownershipAuditKey(): string {
     if (context.keyWindow === first) return "first"
     if ((second && context.keyWindow === second)) return "second"
     if (preview && context.keyWindow === preview) return "preview"
     if (context.keyWindow === first.informationWindow) return "info"
     if ((second && context.keyWindow === second.informationWindow)) return "secondInfo"
     return ""
 }
 IpcHandler {target:"ownershipAudit"
  function state():string {
      if (!first || !firstService) return JSON.stringify({ready:false})
      return JSON.stringify({
          filesGroupTitles:root.windowsFor(DesktopEntries.byId("lumen-files")).map(w=>w.title),
          group:root.active && root.entryFor(root.active)?root.entryFor(root.active).id:"",
          ready:firstService.ready && !firstService.busy && firstService.rows.length>0,
          main:context.mainWindow===first?"first":(second && context.mainWindow===second)?"second":"",
          key:ownershipAuditKey(),
          role:context.keyRole,
          app:context.applicationId,
          menuTarget:stub.filesWindow===first?"first":"second",
          firstActive:first.selectionActive,
          previewActive:!!preview && preview.keyActive,
          infoActive:first.informationWindow.keyActive,
          otherActive:otherBody.Window.window?otherBody.Window.window.active:false,
          firstTabs:first.tabs.length,
          secondTabs:second?second.tabs.length:1
      })
  }
  function firstFocus():void{first.focusContents();}
  function previewFocus():void{root.openQuickLook(@DOCUMENT@,first);}
  function infoFocus():void{first.informationWindow.show({name:"Synthetic document",path:@DOCUMENT@});}
  function secondInfoFocus():void{second.informationWindow.show({name:"Second synthetic document"});}
  function otherFocus():void{other.visible=true;Qt.callLater(()=>otherBody.Window.window.requestActivate());}
  function secondFocus():void{root.newFilesWindow(@FOLDER@);}
  function commandNewTab():void{root.filesAction("new-tab");}
  function closeFirst():void{first.visible=false;}
  function closePreview():void{preview.returnTo=null;preview.visible=false;}
 }
