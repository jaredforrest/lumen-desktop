import QtQuick
import Quickshell
import "BatteryModel.js" as Battery
import "DesktopDragModel.js" as Drag
import "DesktopOrderModel.js" as Order
import "FileDropModel.js" as Drop
import "ScrollGeometry.js" as Scroll
import "StatusStripModel.js" as Status
import "MenuVisibilityPolicy.js" as Menu
import "FilesTabModel.js" as Tabs
import "FileLayoutModel.js" as FileLayout
import "ShortcutHints.js" as Hints
import "WidgetModel.js" as Widget
import "DesktopLayoutModel.js" as DesktopLayout
import "FilesHistoryModel.js" as History
import "FilesSelectionModel.js" as Selection
import "DockInteraction.js" as Interaction
import "AppSwitcherModel.js" as AppSwitcher

DesktopModelChecks {
    function filesHistory() {
        const h=History;
        const row=(path,inode)=>({path,identity:{device:1,inode},renameFollow:true});
        let first=h.commit([],-1,'/first',-1,'one');
        const state={view:'list',query:'needle',selection:[row('/first/a',10)],current:row('/first/a',10),
            anchor:row('/first/a',10),scroll:{list:{offset:240,anchor:row('/first/a',10),delta:4}}};
        let history=h.save(first.history,0,state);state.selection.length=0;state.scroll.list.offset=999;
        equal(history[0].presentation.scroll.list.offset,240);equal(history[0].presentation.selection.length,1);
        const second=h.commit(history,0,'/second',-1,'two');equal(second.index,1);
        equal(h.commit(second.history,1,'/first',0,'ignored').index,0);
        const branch=h.commit(second.history,0,'/branch',-1,'three');deep(branch.history.map(e=>e.id),['one','three']);
        deep(second.history.map(e=>e.id),['one','two']);
        deep(h.reconcile(history[0].presentation,[row('/first/a',11)]).paths,[],'same path replaced inode rejected');
        deep(h.reconcile(history[0].presentation,[row('/first/renamed',10)]).paths,['/first/renamed']);
        deep(h.reconcile(history[0].presentation,[row('/first/b',10),row('/first/c',10)]).paths,[],
            'ambiguous hardlinks not guessed');
        deep(h.reconcile(history[0].presentation,[{path:'/first/a'}]).paths,[],'known identity cannot degrade to path');
        const bounded=h.presentation({view:'unknown',query:'x'.repeat(5000),selection:Array(600).fill(row('/a',1)),scroll:{list:{offset:Infinity,delta:-2},grid:{offset:1e20},columns:{x:NaN,columns:Array(8).fill({path:'/a',offset:-1})}}});
        equal(bounded.view,'grid');equal(bounded.query.length,4096);equal(bounded.selection.length,0);equal(bounded.selectionOverflow,true);equal(bounded.current,null);equal(bounded.scroll.list.offset,0);equal(bounded.scroll.grid.offset,1e7);equal(bounded.scroll.columns.columns.length,3);
        let many=[];for(let i=0;i<150;i++)many=h.commit(many,many.length-1,'/'+i,-1,String(i)).history;
        equal(many.length,128);
        const tabs=Tabs;const saved=tabs.save([tabs.create('a','/first'),tabs.create('b','/second')],'a',{history,historyIndex:0});history[0].presentation.query='changed';equal(saved[0].history[0].presentation.query,'needle');deep(saved[1].history,[]);
        const high={device:'1152921504606846977',inode:'1152921504606846979'};
        const large=JSON.parse(JSON.stringify({path:'/large/selected',identity:high,renameFollow:true}));
        deep(h.ref(large).identity,high);
        const largeState=h.presentation({selection:[large],current:large,anchor:large,scroll:{list:{anchor:large}}});
        deep(h.reconcile(largeState,[{path:'/large/renamed',identity:high,renameFollow:true}]).paths,
            ['/large/renamed']);
        deep(h.reconcile(largeState,[{path:large.path,identity:Object.assign({},high,{inode:'1152921504606846980'})}])
                .paths,[]);
        deep(h.reconcile(largeState,[{path:'/large/a',identity:high,renameFollow:true},
                    {path:'/large/b',identity:high,renameFollow:true}]).paths,[]);
        deep(h.reconcile(largeState,[large,{path:'/large/link',identity:high}]).paths,[large.path]);
        deep(h.ref(row('/safe',10)).identity,{device:'1',inode:'10'});
        const unsafe={path:'/unsafe',identity:{device:1,inode:Math.pow(2,60)}};
        deep(h.reconcile(h.presentation({selection:[unsafe],current:unsafe}),[{path:'/unsafe'}]).paths,[],
            'unsafe identity must not degrade to path-only');
        for(const malformed of [0,false,"",NaN,[],{}, {device:1,inode:2,extra:3}]){
         const invalid={path:'/malformed',identity:malformed};
         deep(h.reconcile(h.presentation({selection:[invalid],current:invalid}),[{path:invalid.path}]).paths,[],
             'present malformed identity cannot become path-only');
         equal(h.locate([{path:invalid.path}],invalid),-1);
         equal(h.locate([invalid],{path:invalid.path}),-1);
        }
        for(const absent of [undefined,null])deep(h.reconcile(h.presentation({
                    selection:[{path:'/legacy',identity:absent}]}),[{path:'/legacy'}]).paths,['/legacy']);
        const independent=h.presentation({selection:[row('/selected',101)],current:row('/focused',102),
                anchor:row('/focused',102)});
        deep(h.reconcile(independent,[row('/selected',101),row('/focused',999)]),{paths:['/selected'],selected:-1,anchor:-1},'Replacing focused unselected row cannot focus another selected object');
        deep(h.reconcile(h.presentation({selection:[row('/selected',101)]}),[row('/selected',101)]),{paths:['/selected'],selected:-1,anchor:-1},'No focused object remains distinct from a nonempty selected set');

        const linked=Object.assign({},row("/linked-one",123),{renameFollow:false});
        deep(h.reconcile(h.presentation({selection:[linked],current:linked}),[Object.assign({},row("/linked-two",123),{renameFollow:true})]).paths,[],"Unlinked hardlink must not retarget remaining name");
        deep(h.reconcile(h.presentation({selection:[{path:"/unknown",identity:{device:1,inode:123}}]}),
                [row("/renamed",123)]).paths,[],"Missing provenance cannot follow another name");
        deep(h.reconcile(h.presentation({selection:[linked]}),[linked]).paths,["/linked-one"],
            "Same-path hardlink remains a valid selected entry");
    }
    function filesSelection() {
        const s=Selection;
        const row=(path,inode)=>({path,identity:{device:'1152921504606846977',inode:String(inode)},renameFollow:true});
        const rows=[row('/one','1152921504606846978'),row('/two','1152921504606846979'),
            row('/three','1152921504606846980')];
        const initial=s.capture(rows,['/one'],1,2);
        deep(s.reconcile(rows,initial),{paths:['/one'],current:1,anchor:2},'Unselected focused object stays focused');
        deep(s.reconcile([rows[2],rows[0],rows[1]],initial),{paths:['/one'],current:2,anchor:0},
            'Resort preserves exact independent roles');
        deep(s.reconcile([rows[0],row('/two',99),rows[2]],initial),{paths:['/one'],current:-1,anchor:2},
            'Replacement cannot inherit focused object');
        const transaction=s.begin(rows,['/one'],{current:1,anchor:2,context:'folder:grid:output1',mode:'replace'});
        deep(s.finish(transaction,rows,'folder:grid:output1',[rows[2]]),{paths:['/three'],current:1,anchor:2});
        deep(initial.selection,[s.ref(rows[0])],'Band preview must not mutate the original set');
        deep(s.combine(initial,[rows[0],rows[1]],'toggle').selection,[s.ref(rows[1])]);
        deep(s.combine(initial,[rows[0],rows[1]],'add').selection,[s.ref(rows[0]),s.ref(rows[1])]);
        equal(s.finish(transaction,rows,'other:grid:output1',[rows[2]]),null,
            'Different folder/output/view cannot receive release');
        equal(s.finish(transaction,[rows[1],rows[0],rows[2]],transaction.context,[rows[2]]),null,
            'Resort cancels a captured geometry transaction');
        equal(s.finish(transaction,[rows[0],row('/two',99),rows[2]],transaction.context,[rows[2]]),null,
            'Replacement cancels band');
        equal(s.begin([{path:'/unknown'}],[],{current:0,anchor:0,context:'folder',mode:'replace'}),null,
            'Missing identity fails closed');
        equal(s.ref({path:'/unsafe',identity:{device:1,inode:Math.pow(2,60)}}),null,
            'Already rounded identity fails closed');
        const rect=s.rectangle({x:40,y:50},{x:10,y:5});deep(rect,{x:10,y:5,width:30,height:45});
        const boxes=[{row:rows[0],x:0,y:0,width:15,height:15},{row:rows[1],x:20,y:20,width:20,height:20},
            {row:rows[2],x:40,y:0,width:20,height:30}];
        deep(s.hits(rect,boxes),[s.ref(rows[0]),s.ref(rows[1])],'Only positive intersection selects rows');
        deep(s.hits(s.rectangle({x:10,y:10},{x:10,y:10}),boxes),[],'Click is not a selection rectangle');
        equal(s.rectangle({x:Infinity,y:0},{x:1,y:1}),null);
        equal(s.rectangle({x:0,y:0},{x:NaN,y:1}),null);
        const renamed=[row('/renamed',rows[0].identity.inode),rows[1],rows[2]];
        deep(s.reconcile(renamed,initial).paths,['/renamed']);
        deep(s.reconcile([row('/a',rows[0].identity.inode),row('/b',rows[0].identity.inode)],initial).paths,[],'Ambiguous hard links are never guessed');

        const linked=Object.assign({},rows[0],{renameFollow:false});
        deep(s.reconcile([row("/remaining",linked.identity.inode)],{selection:[linked]}).paths,[]);
        deep(s.reconcile([rows[0]],{selection:[{path:"/missing",identity:rows[0].identity}]}).paths,[]);
        deep(s.reconcile([linked],{selection:[linked]}).paths,[linked.path]);
        deep(s.combine(initial,[rows[0],rows[0]],"toggle").selection,[],"Duplicate hit boxes toggle once only");

        equal(s.contains(boxes[0],{x:14.9,y:14.9}),true);
        equal(s.contains(boxes[0],{x:15,y:5}),false,"Actual delegate edge leaves explicit blank gutter");
        equal(s.contains(boxes[0],{x:Infinity,y:5}),false);
    }
    function dockInteraction() {
        const a={key:'a'},b={key:'b'},replacement={key:'c'};
        equal(Interaction.releaseTarget([a,b],'a',0),a);
        equal(Interaction.releaseTarget([a,b],'a',1),null);
        equal(Interaction.releaseTarget([replacement,b],'a',0),null);
        equal(Interaction.releaseTarget([b,a],'a',0),null);
        equal(Interaction.releaseTarget([a,b],'a',-1),null);
        equal(Interaction.releaseTarget([a,b],'',0),null);
        const a1={},a2={},b1={},destroyed={};
        equal(Interaction.activationWindow([a1,a2],a1,[a2,a1]),a1);
        equal(Interaction.activationWindow([a1,a2],b1,[destroyed,a2,a1]),a2);
        equal(Interaction.activationWindow([],b1,[a1]),null);
        equal(Interaction.activationWindow([a1],b1,[]),a1);
    }
    function appSwitcher() {
        deep(AppSwitcher.recoverApplicationOrder(['b','a','c'],['b','c','a'],'b',{previous:{a:['old']},current:{a:['new']},changedEpoch:false,liveLocal:['a']}),['b','a','c']);
        // An app that exited before observer hydration cannot lend its rank to
        // a later process advertising the same identifier.
        deep(AppSwitcher.recoverApplicationOrder(['short','kept'],['kept','short'],'kept',{previous:{},current:{short:['replacement'],kept:['live']},changedEpoch:false,liveLocal:[]}),['kept','short']);
        deep(AppSwitcher.recoverApplicationOrder(['short','kept'],['kept','short'],'kept',{previous:{},current:{short:['replacement'],kept:['live']},changedEpoch:false,liveLocal:['short']}),['kept','short']);
        deep(AppSwitcher.recoverApplicationOrder(['short','kept'],['short','kept'],'new',{previous:{short:['old']},current:{short:['replacement']},changedEpoch:false,liveLocal:[]}),['new','short','kept']);
        deep(AppSwitcher.recoverApplicationOrder(['short'],[],'',{previous:{},current:{short:['replacement']},changedEpoch:false,liveLocal:[]}),[]);
        deep(AppSwitcher.recoverApplicationOrder(['short'],[],'',{previous:{},current:{},changedEpoch:false,liveLocal:['short']}),['short']);
        deep(AppSwitcher.recoverApplicationOrder(['old'],['recovered'],'new',{previous:{},current:{},changedEpoch:true,liveLocal:['old']}),['new','recovered']);
        const odd={app:'__proto__'};
        equal(AppSwitcher.snapshot([odd],[],window=>window.app).length,1);
        const a1={app:'a'},a2={app:'a'},b1={app:'b'},c1={app:'c'},gone={app:'gone'};
        const identity=window=>window.app;
        const items=AppSwitcher.snapshot([a1,a2,b1,c1],[a2,b1,gone,a1],identity);
        deep(items.map(item=>item.key),['a','b','c']);
        equal(items[0].window,a2);
        equal(AppSwitcher.step(0,3,1),1);equal(AppSwitcher.step(0,3,-1),2);equal(AppSwitcher.step(2,3,1),0);
        equal(AppSwitcher.step(0,0,1),-1);
        equal(AppSwitcher.validSelection(items,1,[a1,c1],identity),null);
        const b2={app:'b'};
        equal(AppSwitcher.validSelection(items,1,[a1,b2],identity),items[1]);
        equal(AppSwitcher.validSelection(items,9,[a1,b1],identity),null);
        deep(items.map(item=>item.key),['a','b','c']);
        const background={key:'zero',window:null},visible={key:'visible',window:a1};
        const appOrder=AppSwitcher.applicationOrder([visible,background],['gone','zero','visible']);
        equal(appOrder[0],background);equal(appOrder[1],visible);
        const creation=AppSwitcher.creationOrder([a1,b1],[b1,a1,a2]);
        equal(creation[0],a1);equal(creation[1],b1);equal(creation[2],a2);
        equal(AppSwitcher.cycleWindow(creation,[a1,a2,b1],a1,identity,1),a2);
        equal(AppSwitcher.cycleWindow(creation,[a1,a2,b1],a1,identity,-1),a2);
        equal(AppSwitcher.cycleWindow(creation,[a1,a2,b1],b1,identity,1),b1);
    }
    Timer {
        interval: 0
        running: true
        onTriggered: {
            try {
                battery();
                desktopDrag();
                desktopOrder();
                fileDrop();
                scrollGeometry();
                statusStrip();
                menuVisibility();
                filesTab();
                shortcutHints();
                widgetModel();
                desktopLayout();
                filesSelection();
                dockInteraction();
                appSwitcher();
                filesHistory();
                console.log('PASS QML JavaScript model tests');
            } catch (error) {
                console.error('FAIL QML JavaScript model tests: ' + error);
            }
            Qt.quit();
        }
    }
}
