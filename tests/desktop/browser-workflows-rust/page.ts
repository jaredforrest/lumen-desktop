function fixtureElement(id: string): HTMLElement {
    const element = document.getElementById(id);
    if (!element) throw new Error("Missing fixture control " + id);
    return element;
}

const fixtureStatus = fixtureElement("status");
fixtureElement("set-marker").addEventListener("click", () => {
    const marker = new URLSearchParams(location.search).get("marker") || "normal";
    document.cookie = "fixture_marker=" + marker + "; path=/; SameSite=Lax";
    localStorage.setItem("fixture_marker", marker);
    fixtureStatus.textContent = "Storage marker: " + marker;
});
fixtureElement("permission").addEventListener("click", async () => {
    fixtureStatus.textContent = await Notification.requestPermission();
});
fixtureElement("fullscreen").addEventListener("click", () => {
    void document.documentElement.requestFullscreen();
});
