import QtQuick
import Quickshell
import "DockInteraction.js" as Interaction
import "AppSwitcherModel.js" as AppSwitcher

FileModelChecks {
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
        deep(AppSwitcher.recoverApplicationOrder(['b','a','c'],['b','c','a'],'b',{previous:{a:['old']
                },current:{a:['new']},changedEpoch:false,liveLocal:['a']}),['b','a','c']);
        // An app that exited before observer hydration cannot lend its rank to
        // a later process advertising the same identifier.
        deep(AppSwitcher.recoverApplicationOrder(['short','kept'],['kept','short'],'kept',{previous:{},current:{
                short:['replacement'],kept:['live']},changedEpoch:false,liveLocal:[]}),['kept','short']);
        deep(AppSwitcher.recoverApplicationOrder(['short','kept'],['kept','short'],'kept',{previous:{},current:{
                short:['replacement'],kept:['live']},changedEpoch:false,liveLocal:['short']}),['kept','short']);
        deep(AppSwitcher.recoverApplicationOrder(['short','kept'],['short','kept'],'new',{previous:{short:['old']
                },current:{short:['replacement']},changedEpoch:false,liveLocal:[]}),['new','short','kept']);
        deep(AppSwitcher.recoverApplicationOrder(['short'],[],'',{previous:{},current:{short:['replacement']
                },changedEpoch:false,liveLocal:[]}),[]);
        deep(AppSwitcher.recoverApplicationOrder(['short'],[],'',{
                previous:{},current:{},changedEpoch:false,liveLocal:['short']}),['short']);
        deep(AppSwitcher.recoverApplicationOrder(['old'],['recovered'],'new',{
                previous:{},current:{},changedEpoch:true,liveLocal:['old']}),['new','recovered']);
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
