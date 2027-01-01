  function textTree(object,seen){if(!object || seen.includes(object))return [];seen.push(object);
      let text=[];if(typeof object.text==="string" && object.visible!==false)text.push(object.text);
      for(const list of [object.children,object.data]){if(list && typeof list.length==="number")for(let i=0;
          i<list.length;i++)text=text.concat(textTree(list[i],seen));
      }if(object.contentItem)text=text.concat(textTree(object.contentItem,seen));return text;}
  IpcHandler {target:"shortcutAudit"
    function open():void{const bar=root.bars["HEADLESS-1"];bar.selectedWindow=root.active;bar.toggle("Window",16);}
    function status():string{const bar=root.bars["HEADLESS-1"];
        return JSON.stringify({ready:!!bar,available:root.shortcuts.available,
            hint:root.shortcuts.hint("window.fullscreen.toggle"),bindings:root.shortcuts.bindings,layout:{
            enabled:ShortcutLayoutState.enabled,available:ShortcutLayoutState.available,
            generation:ShortcutLayoutState.generation,error:ShortcutLayoutState.error,seats:ShortcutLayoutState.seats
            },menu:bar?bar.menu:"",painted:bar?root.textTree(bar,[]):[],active:root.active?root.active.title:""});}
  }
