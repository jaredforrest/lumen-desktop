    function layoutTextTree(object,seen){if(!object || seen.includes(object))return [];seen.push(object);
        let text=[];if(typeof object.text==="string" && object.visible!==false)text.push(object.text);
        for(const list of [object.children,object.data])if(list && typeof list.length==="number")for(let i=0;
            i<list.length;i++)text=text.concat(layoutTextTree(list[i],seen));
        if(object.contentItem)text=text.concat(layoutTextTree(object.contentItem,seen));return text;}
    function layoutKeycapsVisible(window){
        if(!window || !window.visible)return false;
        const item=window.findControl("shortcut-layout-observed-bindings",window.contentItem);
        const viewport=window.findControl("settings-content-scroll",window.contentItem);
        if(!item || !viewport || !item.visible)return false;
        const at=item.mapToItem(viewport.contentItem,0,0);
        return at.y>=viewport.contentY-1 && at.y+item.height<=viewport.contentY+viewport.height+1
            && at.x>=-1 && at.x+item.width<=viewport.width+1;
    }
    IpcHandler {target:"layoutAudit"
        function open():void{
            root.openSettings("Accessibility");
            const window=root.settingsWindow.item;
            if(!window)throw Error("Settings did not load");
            window.navigate("Accessibility","configured-shortcuts");
            Qt.callLater(()=>{
                const item=window.findControl("shortcut-layout-observed-bindings",window.contentItem);
                if(item){item.forceActiveFocus();window.revealFocus();}
            });
        }
        function close():void{
            const window=root.settingsWindow.item;
            if(window)window.visible=false;
        }
        function status():string{
            const window=root.settingsWindow.item;
            return JSON.stringify({
                available:ShortcutLayoutState.available,generation:ShortcutLayoutState.generation,
                mode:ShortcutLayoutState.activeMode,error:ShortcutLayoutState.error,
                rows:ShortcutLayoutState.rows("fixture.plus"),keycaps:ShortcutLayoutState.keycaps("fixture.plus"),
                switchHint:root.shortcuts.hint("shell.app_switcher"),settings:!!window && window.visible,
                keycapsVisible:root.layoutKeycapsVisible(window),painted:root.layoutTextTree(window,[]),
                picker:JSON.parse(applicationSwitcher.status()),active:root.active?root.active.title:""
            });
        }
    }
