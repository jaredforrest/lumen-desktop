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

ShellRoot {
    function equal(actual, expected, message) {
        if (actual !== expected) throw Error(message || (JSON.stringify(actual) + " !== " + JSON.stringify(expected)));
    }
    function deep(actual, expected, message) {
        function canonical(value) {
            if (Array.isArray(value)) return value.map(canonical);
            if (value !== null && typeof value === 'object') {
                const result = {};
                for (const key of Object.keys(value).sort()) result[key] = canonical(value[key]);
                return result;
            }
            return value;
        }
        if (JSON.stringify(canonical(actual)) !== JSON.stringify(canonical(expected))) throw Error(message ||
                (JSON.stringify(actual) + " !== " + JSON.stringify(expected)));
    }
    function throws(callback) {
        let rejected = false;
        try { callback(); } catch (error) { rejected = true; }
        if (!rejected) throw Error("Expected an exception");
    }
    function different(actual, expected, message) {
        if (actual === expected) throw Error(message || 'Expected different values');
    }
    function battery() {
        const base = {available:true,present:true,percentage:42,state:'discharging',low:false,secondsRemaining:5400};
        equal(Battery.description(base),'42% · On battery');
        equal(Battery.estimate(base),'About 1 hr 30 min remaining');
        equal(Battery.estimate(Object.assign({},base,{state:'charging',secondsRemaining:1})),'About 1 min until full');
        equal(Battery.description(Object.assign({},base,{state:'charging',chargingWatts:12.54})),
            '42% · Charging at 12.5 W');
        equal(Battery.description(Object.assign({},base,{chargingWatts:12.54})),'42% · On battery');
        if (!Battery.description(Object.assign({},base,{percentage:4})).includes('Low battery')) throw Error(
            'Low battery label');
        equal(Battery.normalize(Object.assign({},base,{percentage:0})).percentage,0);
        for (const bad of [null,{},false,Object.assign({},base,{available:false}),Object.assign({},base,{present:'true'}),Object.assign({},base,{percentage:true}),Object.assign({},base,{percentage:NaN}),Object.assign({},base,{percentage:101}),Object.assign({},base,{state:'unsupported'}),Object.assign({},base,{secondsRemaining:-1})]) {
            equal(Battery.normalize(bad).percentage,null);
            equal(Battery.normalize(bad).present,false);
        }
        equal(Battery.normalize(Object.assign({},base,{present:false})).percentage,null);
        equal(Battery.description(Object.assign({},base,{present:false})),'No battery');
        equal(Battery.description(Object.assign({},base,{available:false})),'Battery status unavailable');
        equal(Battery.estimate(Object.assign({},base,{state:'charged'})),'');
    }
    function desktopDrag() {
        const item=(key,path,x,y)=>({key,row:{path},x,y,width:108,height:100,stack:false,overflow:false});
        const items=[item('1:1','/one',100,100),item('1:2','/two',300,200),item('1:3','/other',500,300)];
        const snapshot=Drag.begin(items,'1:1',['/one','/two'],'none');equal(snapshot.length,2);
        const moved=Drag.translate(snapshot,-500,500,800,600);equal(moved[0].x,0);equal(moved[1].x,200);
        equal(moved[1].y,500);equal(moved[1].y-moved[0].y,100);equal(items[0].x,100);
        equal(Drag.begin(items,'1:3',['/one','/two'],'none').length,1);
        equal(Drag.begin(items,'1:1',['/one'],'kind').length,0);
        const stack={key:'stack:kind:Documents',x:200,y:100,width:108,height:100,stack:true};const child=Object.assign({},items[0],{parentStack:stack.key});equal(Drag.begin([stack,child,items[1]],stack.key,[],'kind').length,2);
        const positions=Drag.normalized(moved,800,600);equal(positions['1:1'][0],0);equal(positions['1:2'][1],1);
        equal(Drag.translate(snapshot,NaN,0,800,600).length,0);
    }
    function desktopOrder() {
        const desktops=[{logicalId:'one',outputId:'A',available:true},{logicalId:'two',outputId:'A',available:true},
            {logicalId:'other',outputId:'B',available:true},{logicalId:'three',outputId:'A',available:true}];
        const gesture=Order.begin(desktops,'one',4,'session');deep(gesture.order,['one','two','three']);
        const preview=Order.move(gesture,2);deep(preview.order,['two','three','one']);
        deep(gesture.order,['one','two','three']);equal(desktops[0].logicalId,'one');
        equal(Order.request(gesture,4,'session'),null);equal(Order.request(preview,5,'session'),null);
        equal(Order.request(preview,4,'other-session'),null);
        const request=Order.request(preview,4,'session');equal(request.action,'desktop-reorder');
        deep(request.order,['two','three','one']);equal(request.outputId,'A');
        equal(Order.begin(desktops,'missing',4,'session'),null);
        equal(Order.begin([{logicalId:'one',outputId:'A',available:false}],'one',4,'session'),null);
        equal(Order.move(gesture,-1),gesture);equal(Order.move(gesture,99),gesture);
        equal(Order.request(null,4,'session'),null);
    }
    function fileDrop() {
        deep(Drop.paths(['file:///tmp/one%20two','file:///tmp/%23literal','file:///tmp/one%20two']),
            ['/tmp/one two','/tmp/#literal']);
        equal(Drop.uris([{row:{path:'/tmp/a #b'}}]),'file:///tmp/a%20%23b\r\n');
        for(const url of ['https://example.test/','file://remote/tmp/a','file:///tmp/%00x','file:///tmp/a?query',
                'file:///tmp/%wrong','file:///tmp/%0anewline']) throws(()=>Drop.paths([url]));
        throws(()=>Drop.paths(Array(1001).fill('file:///tmp/a')));throws(()=>Drop.uris([{row:{path:'relative'}}]));
    }
    function scrollGeometry() {
        equal(Scroll.reveal(0,200,600,{start:250,length:40}),98);
        equal(Scroll.reveal(100,200,600,{start:20,length:40}),12);
        equal(Scroll.reveal(100,200,600,{start:140,length:30}),100);
        equal(Scroll.reveal(0,200,600,{start:250,length:300}),242);
        equal(Scroll.reveal(0,200,100,{start:50,length:30}),0);
        equal(Scroll.reveal(500,200,600,{start:590,length:30}),400);
    }
    function statusStrip() {
        deep(Status.normalize(['search','search','bogus']),['search','battery','sound','focus','controls']);
        deep(Status.move(Status.ids,'search',0),['search','battery','sound','focus','controls']);
        deep(Status.layout(Status.move(Status.ids,'search',0),{sound:true,controls:true},76),
            {visible:['sound','controls'],overflow:[]});
        deep(Status.layout(Status.move(Status.ids,'search',0),{search:true,sound:true,controls:true},38),
            {visible:['controls'],overflow:['search','sound']});
        deep(Status.move(Status.move(Status.ids,'search',0),'search',3),['battery','sound','focus','search',
                'controls']);
    }
    function menuVisibility() {
        deep(Menu.normalize({fullscreenVisibility:'automatic',locale:'fr_FR'}),{visibility:'desktop',locale:'fr_FR'});
        deep(Menu.normalize({fullscreenVisibility:'always'}),{visibility:'always'});
        for(const mode of ['always','desktop','fullscreen','auto_hide']) {
            equal(Menu.automatic({visibility:mode},false),['fullscreen','auto_hide'].includes(mode));
            equal(Menu.automatic({visibility:mode},true),['desktop','auto_hide'].includes(mode));
        }
        equal(Menu.automatic({},false),false);equal(Menu.automatic({},true),true);
        throws(()=>Menu.normalize({visibility:'desktop',fullscreenVisibility:'automatic'}));
        for(const invalid of [true,null,'hidden']) throws(()=>Menu.normalize({fullscreenVisibility:invalid}));
        const original={fullscreenVisibility:'always'};Menu.normalize(original);
        deep(original,{fullscreenVisibility:'always'});
    }
    function filesTab() {
        const first=Tabs.create('first','/first'),second=Tabs.create('second','/second'),
            third=Tabs.create('third','/third');
        const history=['/one','/first'],selected=['/first/document.txt'];
        const saved=Tabs.save([first,second,third],'first',{id:'cannot-replace',path:'/first',history,historyIndex:1,selectedPaths:selected,selectedPath:selected[0],query:'document',viewMode:'list'});
        history.push('/mutated');selected.length=0;
        equal(saved[0].id,'first');deep(saved[0].history,['/one','/first']);deep(saved[0].selectedPaths,['/first/document.txt']);
        const moved=Tabs.reorder(saved,'first',2);
        deep(moved.map(t=>t.id),['second','third','first']);deep(moved[2],saved[0]);deep(saved.map(t=>t.id),['first','second','third']);
        for(const target of [-1,3,1.5,'2']) equal(Tabs.reorder(saved,'first',target),saved);
        equal(Tabs.reorder(saved,'missing',1),saved);
        const closeInactive=Tabs.remove(moved,'second','first');equal(closeInactive.activeId,'first');deep(closeInactive.tabs.map(t=>t.id),['third','first']);
        const closeActive=Tabs.remove(saved,'second','second');equal(closeActive.activeId,'third');
        equal(Tabs.remove(saved,'third','third').activeId,'second');equal(Tabs.remove([first],'first','first').activeId,'');
        equal(Tabs.remove(saved,'missing','first').removed,false);
        equal(FileLayout.sidebarWidth(340,480),180);equal(FileLayout.sidebarWidth(340,900),340);equal(FileLayout.sidebarWidth(500,900),360);equal(FileLayout.sidebarWidth(-2,900),120);equal(FileLayout.sidebarWidth(undefined,900),190);
        for(const width of [480,600,720,900,1280]) for(const savedWidth of [120,190,280,360]) if(width-FileLayout.sidebarWidth(savedWidth,width)<300) throw Error('Sidebar content bound');
    }
    function shortcutHints() {
        const physical={key:'x',modifiers:['Control','Mod4'],trigger:'press',device:'*',locked:false,inhibited:false};
        const binding={id:'a',action:'window.fullscreen.toggle',chord:'Mod4+Control+x',scope:'global',appId:'',mode:'default',enabled:true,owner:'consumer',physical};
        const document={version:1,valid:true,bindings:[binding],hints:[{action:binding.action,scope:'global',appId:'',bindings:[{id:'a',chord:binding.chord,physical}]}]};
        equal(Hints.hint(Hints.read(document).hints,binding.action,''),'Ctrl+Super+X');
        equal(Hints.menuAction('fullscreen'),binding.action);equal(Hints.menuAction('unknown'),'');
        for(const mutate of [d=>d.valid=false,d=>d.version=true,d=>d.bindings[0].enabled=false,d=>d.bindings[0].owner='reserved',d=>d.hints[0].bindings[0].id='missing',d=>d.hints[0].bindings[0].physical.trigger='release',d=>d.hints[0].bindings[0].chord='Ctrl+y']) {
            const copy=JSON.parse(JSON.stringify(document));mutate(copy);throws(()=>Hints.read(copy));
        }
        equal(Hints.hint([],binding.action,''),'');
        const aliases=JSON.parse(JSON.stringify(document));aliases.hints[0].bindings.push(Object.assign({},aliases.hints[0].bindings[0]));equal(Hints.hint(aliases.hints,binding.action,''),'Ctrl+Super+X');
    }
    function widgetModel() {
        const preferences={desktopStyle:'agenda',positions:{screen:{x:.2,y:.3}}};
        equal(Widget.effective(preferences)[0].id,'legacy-calendar');
        equal(Widget.effective(preferences)[0].style,'agenda');
        equal(Widget.effective(Object.assign({},preferences,{desktopItems:[]})).length,0);
        const input=[{id:'clock-one',type:'clock',size:'large',positions:{screen:{x:-4,y:9}}},{id:'calendar-one',type:'calendar'}, {id:'clock-one',type:'calendar'},{id:'unknown',type:'network-code'}, {id:'bad/id',type:'clock'}];
        const items=Widget.normalize(input);equal(items.length,2);equal(items[0].positions.screen.x,0);equal(items[0].positions.screen.y,1);
        const changed=Widget.updated(items,'clock-one',{id:'replacement',type:'calendar',size:'small',hourCycle:'24'});
        equal(changed[0].id,'clock-one');equal(changed[0].type,'clock');equal(changed[0].size,'small');equal(items[0].size,'large');
        equal(Widget.updated(items,'gone',{size:'small'}),null);
        equal(Widget.normalize([{id:'constructor',type:'clock'}]).length,1);
        equal(Object.getPrototypeOf(Widget.normalize([{id:'safe',type:'clock',positions:JSON.parse('{"__proto__":{"x":0,"y":0}}')}])[0].positions),null);
        for(const type of ['calendar','clock'])for(const size of ['small','medium','large'])for(const bounds of [[480,320],[1280,900],[10,10]]) {
            const width=bounds[0],height=bounds[1];
            const rect=Widget.placed({type,size,positions:{}},'screen',7,{width:width,height:height,barHeight:28});
            if(!(rect.x>=0 && rect.y>=0 && rect.x+rect.width<=width && rect.y+rect.height<=height))throw Error(JSON.stringify(rect));
        }
        equal(Widget.normalize(Array.from({length:50},(_,i)=>({id:'widget-'+i,type:'clock'}))).length,32);
    }
    function desktopLayout() {
        const row=(name,inode,kind)=>({name,path:'/fixture/'+name,identity:{device:1,inode},directory:false,kind:kind || 'text/plain',tags:[],mtime:1});
        const rows=[row('first',2),row('second',3),row('image',4,'image/png')];
        const value=DesktopLayout.build(rows,{grouping:'none',positions:{'1:2':[.3,.4]}},[],{width:1000,height:700,now:Date.now()});
        equal(value[0].x,.3*892);equal(value[0].y,.4*600);if(value[1].x+':'+value[1].y===value[2].x+':'+value[2].y)throw Error('Desktop slots overlap');
        const moved=DesktopLayout.build([Object.assign({},rows[0],{name:'renamed'})],{grouping:'none',positions:{'1:2':[.3,.4]}},[],{width:500,height:400,now:Date.now()});equal(moved[0].x,.3*392);
        const grouped=DesktopLayout.build(rows,{grouping:'kind',positions:{}},[],{width:1000,height:700,now:Date.now()});equal(grouped.length,2);equal(grouped[0].children.length,2);
        const expanded=DesktopLayout.build(rows,{grouping:'kind',positions:{}},[grouped[0].key],{width:1000,height:700,now:Date.now()});equal(expanded.length,4);equal(expanded[1].row.name,'first');equal(expanded[2].row.name,'second');
        const links=DesktopLayout.identities([row('one',9),row('two',9)]);if(links[0]===links[1] || !/^1:9-[a-f0-9]{16}$/.test(links[0]))throw Error('Hardlink desktop keys');
        equal(DesktopLayout.category(Object.assign({},rows[0],{tags:[{id:'red'},{id:'blue'}]}),'tags',Date.now()),'blue, red');
        equal(DesktopLayout.category(Object.assign({},rows[0],{mtime:Date.now()/1000}),'modified',Date.now()),'Today');
        deep(DesktopLayout.point(-5,999,{width:500,height:400,itemWidth:108,itemHeight:100}),[0,1]);
        const anchored=DesktopLayout.build(rows,{grouping:'kind',positions:{},stacks:{'stack:kind:Documents':[.5,.4]}},['stack:kind:Documents'],{width:1000,height:700,now:Date.now()});
        const anchor=anchored.find(item=>item.stack&&item.label==='Documents'),anchoredChild=anchored.find(item=>item.parentStack===anchor.key);equal(anchor.x,446);equal(anchor.y,240);equal(anchoredChild.x,anchor.x);equal(anchoredChild.y,anchor.y+100);
        const resized=DesktopLayout.build(rows,{grouping:'kind',positions:{},stacks:{'stack:kind:Documents':[.5,.4]}},[],{width:500,height:400,now:Date.now()});equal(resized.find(item=>item.stack&&item.label==='Documents').x,196);
        const highRows=[row('high-a','1152921504606846977'),row('high-b','1152921504606846978')];
        deep(DesktopLayout.identities(highRows),['1:1152921504606846977','1:1152921504606846978']);
        deep(DesktopLayout.identities([Object.assign({},highRows[0],{name:'renamed'})]),['1:1152921504606846977']);
        const highLinks=DesktopLayout.identities([highRows[0],Object.assign({},highRows[0],{name:'link'})]);if(highLinks[0]===highLinks[1])throw Error('High inode hardlink keys');
    }
}
