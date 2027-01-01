use super::*;

pub(super) fn install(shell: &Path) -> Result<()> {
    replace_once(
        &shell.join("MenuBar.qml"),
        "id: bar",
        "id: bar\n function fixtureMenuText(){let rows=[];function walk(item){if(item.text && item.font \
                    && item.visible)rows.push({text:item.text,size:item.font.pixelSize,width:item.width,\
                    naturalWidth:item.implicitWidth,truncated:!!item.truncated});\
                    for(const child of item.children || [])walk(child);}walk(popupContents);\
                    return {scale:Theme.textScale,rows:rows};}",
    )?;
    replace_once(
        &shell.join("MenuCard.qml"),
        "hover:r.pointerInside",
        "hover:r.pointerInside,text:r.children.filter(c=>c.text && c.font).map(c=>({text:c.text,\
                    size:c.font.pixelSize,width:c.width,naturalWidth:c.implicitWidth,truncated:!!c.truncated}))",
    )?;
    Ok(())
}
